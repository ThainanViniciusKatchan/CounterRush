use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::clips::gsi::ClipTriggerEvent;
use crate::clips::recorder::detect_ffmpeg_path;
use crate::clips::ring_buffer::StagedSegments;
use crate::clips::weapons::weapon_short_tag;
use crate::clips::ClipError;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemuxReport {
    pub output_path: PathBuf,
    pub segment_count: usize,
    pub elapsed_ms: u128,
    pub trigger_reason: String,
}

pub fn format_concat_list(segments: &[PathBuf]) -> String {
    let mut out = String::new();
    for seg in segments {
        let normalized = seg.to_string_lossy().replace('\\', "/");
        let escaped = normalized.replace('\'', "'\\''");
        out.push_str(&format!("file '{escaped}'\n"));
    }
    out
}

pub fn build_remux_args(concat_list_path: &Path, output_path: &Path) -> Vec<String> {
    vec![
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-y".to_string(),
        "-f".to_string(),
        "concat".to_string(),
        "-safe".to_string(),
        "0".to_string(),
        "-i".to_string(),
        concat_list_path.to_string_lossy().into_owned(),
        "-c".to_string(),
        "copy".to_string(),
        "-bsf:a".to_string(),
        "aac_adtstoasc".to_string(),
        "-movflags".to_string(),
        "+faststart+write_colr".to_string(),
        output_path.to_string_lossy().into_owned(),
    ]
}

fn sanitize_filename_token(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn format_utc_timestamp(epoch_secs: u64) -> String {
    let days = (epoch_secs / 86_400) as i64;
    let secs_of_day = epoch_secs % 86_400;
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;

    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }

    format!("{year:04}{month:02}{day:02}_{hour:02}{minute:02}{second:02}")
}

pub fn build_output_filename(trigger: &ClipTriggerEvent, now_secs: u64) -> String {
    let stamp = format_utc_timestamp(now_secs);
    let map = sanitize_filename_token(
        trigger.map_name.as_deref().unwrap_or("cs2"),
        "cs2",
    );
    let reason = sanitize_filename_token(&trigger.reason_label, "kill");
    match trigger
        .weapon_name
        .as_deref()
        .map(weapon_short_tag)
        .filter(|t| !t.is_empty())
    {
        Some(weapon_tag) => format!("clip_{stamp}_{map}_{reason}_{weapon_tag}.mp4"),
        None => format!("clip_{stamp}_{map}_{reason}.mp4"),
    }
}

fn resolve_unique_output_path(output_dir: &Path, filename: &str) -> PathBuf {
    let direct = output_dir.join(filename);
    if !direct.exists() {
        return direct;
    }
    let stem = filename.strip_suffix(".mp4").unwrap_or(filename);
    for suffix in 1..=999 {
        let candidate = output_dir.join(format!("{stem}_{suffix}.mp4"));
        if !candidate.exists() {
            return candidate;
        }
    }
    direct
}

pub fn format_remux_log(report: &RemuxReport) -> String {
    format!(
        "[Clips] Remux em {}ms | gatilho: {} | segmentos: {} | clip: {}",
        report.elapsed_ms,
        report.trigger_reason,
        report.segment_count,
        report.output_path.display()
    )
}

#[derive(Debug, Clone)]
pub struct ClipRemuxer {
    ffmpeg_path: String,
    output_clips_dir: PathBuf,
}

impl ClipRemuxer {
    pub fn new(ffmpeg_path: String, output_clips_dir: PathBuf) -> Self {
        Self {
            ffmpeg_path,
            output_clips_dir,
        }
    }

    pub fn remux(
        &self,
        staged: &StagedSegments,
        trigger: &ClipTriggerEvent,
    ) -> Result<RemuxReport, ClipError> {
        std::fs::create_dir_all(&self.output_clips_dir)?;

        let concat_list_path = staged.staging_dir.path().join("concat_list.txt");
        let list_content = format_concat_list(&staged.ordered_segments);
        std::fs::write(&concat_list_path, list_content)?;

        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let filename = build_output_filename(trigger, now_secs);
        let output_path = resolve_unique_output_path(&self.output_clips_dir, &filename);
        let args = build_remux_args(&concat_list_path, &output_path);

        let started = Instant::now();
        let resolved_ffmpeg = detect_ffmpeg_path(&self.ffmpeg_path);
        let mut cmd = Command::new(&resolved_ffmpeg);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let output = cmd.output().map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                ClipError::FfmpegNotFound {
                    configured_path: resolved_ffmpeg,
                }
            } else {
                ClipError::Io(err)
            }
        })?;

        if !output.status.success() {
            if output_path.exists() {
                let _ = std::fs::remove_file(&output_path);
            }
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ClipError::RemuxFailed(format!(
                "FFmpeg concat falhou ({}): {}",
                output.status,
                stderr.trim()
            )));
        }

        Ok(RemuxReport {
            output_path,
            segment_count: staged.ordered_segments.len(),
            elapsed_ms: started.elapsed().as_millis(),
            trigger_reason: trigger.reason_label.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_concat_list_escapes_spaces_and_quotes() {
        let segments = vec![
            PathBuf::from(r"C:\Temp\My Clips\seg_000.ts"),
            PathBuf::from(r"C:\Temp\O'Brien\seg_001.ts"),
        ];
        let content = format_concat_list(&segments);
        assert_eq!(
            content,
            "file 'C:/Temp/My Clips/seg_000.ts'\nfile 'C:/Temp/O'\\''Brien/seg_001.ts'\n"
        );
    }

    #[test]
    fn test_build_remux_args_uses_stream_copy() {
        let args = build_remux_args(Path::new("list.txt"), Path::new("out.mp4"));
        assert_eq!(
            args,
            vec![
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "concat",
                "-safe",
                "0",
                "-i",
                "list.txt",
                "-c",
                "copy",
                "-bsf:a",
                "aac_adtstoasc",
                "-movflags",
                "+faststart+write_colr",
                "out.mp4",
            ]
        );
    }

    #[test]
    fn test_build_output_filename_and_timestamp() {
        let trigger = ClipTriggerEvent {
            kills: 3,
            headshots: 2,
            map_name: Some("de_mirage/test".to_string()),
            round_number: Some(7),
            weapon_name: Some("weapon_ak47".to_string()),
            is_one_tap: false,
            first_kill_time: None,
            last_kill_time: None,
            reason_label: "3k_hs".to_string(),
        };
        assert_eq!(
            build_output_filename(&trigger, 0),
            "clip_19700101_000000_de_mirage_test_3k_hs_ak47.mp4"
        );
        assert_eq!(
            build_output_filename(&trigger, 1_766_493_314),
            "clip_20251223_123514_de_mirage_test_3k_hs_ak47.mp4"
        );
    }
}
