use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::clips::weapons::weapon_from_short_tag;
use crate::clips::ClipError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipLibraryItem {
    pub path: PathBuf,
    pub file_name: String,
    pub size_bytes: u64,
    pub modified_secs: u64,
    pub map_name: String,
    pub reason_label: String,
    pub weapon_label: String,
    pub created_display: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipLibrarySummary {
    pub items: Vec<ClipLibraryItem>,
    pub total_size_bytes: u64,
}

pub fn format_bytes_human(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn format_date_from_stamp(date: &str, time: &str) -> String {
    if date.len() == 8 && time.len() == 6 {
        format!(
            "{}/{}/{} {}:{}",
            &date[6..8],
            &date[4..6],
            &date[0..4],
            &time[0..2],
            &time[2..4]
        )
    } else {
        String::new()
    }
}

fn format_epoch_short(epoch_secs: u64) -> String {
    let days = (epoch_secs / 86_400) as i64;
    let secs_of_day = epoch_secs % 86_400;
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;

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

    format!("{day:02}/{month:02}/{year:04} {hour:02}:{minute:02}")
}

fn is_reason_token(tok: &str) -> bool {
    let lower = tok.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "kill" | "headshot" | "1tap" | "ace" | "2k" | "3k" | "4k" | "5k"
    )
}

fn parse_clip_filename_meta(file_name: &str, modified_secs: u64) -> (String, String, String, String) {
    let stem = file_name
        .strip_suffix(".mp4")
        .or_else(|| file_name.strip_suffix(".MP4"))
        .unwrap_or(file_name);

    let Some(rest) = stem.strip_prefix("clip_") else {
        return (
            String::new(),
            "CLIP".to_string(),
            String::new(),
            format_epoch_short(modified_secs),
        );
    };

    let parts: Vec<&str> = rest.split('_').collect();
    if parts.len() < 3 || parts[0].len() != 8 || parts[1].len() != 6 {
        return (
            String::new(),
            "CLIP".to_string(),
            String::new(),
            format_epoch_short(modified_secs),
        );
    }

    let created = format_date_from_stamp(parts[0], parts[1]);
    let mut tail: Vec<&str> = parts[2..].to_vec();

    // Remove sufixo numérico de desambiguação (ex.: _1, _2)
    if tail.len() >= 2 && tail.last().is_some_and(|s| s.chars().all(|c| c.is_ascii_digit())) {
        tail.pop();
    }

    // Remove possível tag de arma no final
    let mut weapon_label = String::new();
    if tail.len() >= 2 {
        if let Some(last) = tail.last() {
            if let Some(info) = weapon_from_short_tag(last) {
                weapon_label = info.display_name.to_string();
                tail.pop();
            }
        }
    }

    // Extrai motivo no final (ex.: 2k_hs, ace_hs, headshot, 1tap, kill)
    let reason_label = if tail.len() >= 2
        && tail.last().is_some_and(|s| s.eq_ignore_ascii_case("hs"))
        && tail
            .get(tail.len() - 2)
            .is_some_and(|s| is_reason_token(s))
    {
        let base = tail[tail.len() - 2].to_ascii_uppercase();
        tail.truncate(tail.len() - 2);
        format!("{base} HS")
    } else if tail.last().is_some_and(|s| is_reason_token(s)) {
        let tok = tail.pop().unwrap_or("");
        match tok.to_ascii_lowercase().as_str() {
            "headshot" => "HS".to_string(),
            "1tap" => "1-TAP".to_string(),
            other => other.to_ascii_uppercase(),
        }
    } else {
        "CLIP".to_string()
    };

    let map_name = tail.join("_");
    (map_name, reason_label, weapon_label, created)
}

pub fn scan_saved_clips(output_dir: &Path) -> ClipLibrarySummary {
    if !output_dir.exists() || !output_dir.is_dir() {
        return ClipLibrarySummary::default();
    }

    let Ok(entries) = std::fs::read_dir(output_dir) else {
        return ClipLibrarySummary::default();
    };

    let mut items = Vec::new();
    let mut total_size_bytes = 0u64;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_mp4 = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"));
        if !is_mp4 {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let file_name = entry.file_name().to_string_lossy().into_owned();
        let size_bytes = meta.len();
        let modified_secs = meta
            .modified()
            .unwrap_or(SystemTime::UNIX_EPOCH)
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let (map_name, reason_label, weapon_label, created_display) =
            parse_clip_filename_meta(&file_name, modified_secs);

        total_size_bytes = total_size_bytes.saturating_add(size_bytes);
        items.push(ClipLibraryItem {
            path,
            file_name,
            size_bytes,
            modified_secs,
            map_name,
            reason_label,
            weapon_label,
            created_display,
        });
    }

    items.sort_by(|a, b| {
        b.modified_secs
            .cmp(&a.modified_secs)
            .then_with(|| b.file_name.cmp(&a.file_name))
    });

    ClipLibrarySummary {
        items,
        total_size_bytes,
    }
}

pub fn delete_saved_clip(output_dir: &Path, file_name: &str) -> Result<(), ClipError> {
    let trimmed = file_name.trim();
    if trimmed.is_empty()
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
    {
        return Err(ClipError::InvalidConfig(
            "Nome de arquivo de clip inválido para exclusão.".to_string(),
        ));
    }

    let is_mp4 = Path::new(trimmed)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"));
    if !is_mp4 {
        return Err(ClipError::InvalidConfig(
            "Apenas arquivos .mp4 podem ser excluídos pela biblioteca de clips.".to_string(),
        ));
    }

    let target = output_dir.join(trimmed);
    if !target.exists() {
        return Ok(());
    }
    std::fs::remove_file(&target)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scan_saved_clips_parses_metadata_and_orders_newest_first() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(
            temp.path().join("clip_20261220_101500_de_mirage_2k_hs_ak47.mp4"),
            vec![0u8; 2048],
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(
            temp.path().join("clip_20261223_093000_de_inferno_1tap_deagle.mp4"),
            vec![0u8; 4096],
        )
        .unwrap();
        std::fs::write(temp.path().join("ignored.txt"), b"nope").unwrap();

        let summary = scan_saved_clips(temp.path());
        assert_eq!(summary.items.len(), 2);
        assert_eq!(summary.total_size_bytes, 6144);

        let first = &summary.items[0];
        assert_eq!(first.map_name, "de_inferno");
        assert_eq!(first.reason_label, "1-TAP");
        assert_eq!(first.weapon_label, "Desert Eagle");
        assert_eq!(first.created_display, "23/12/2026 09:30");

        let second = &summary.items[1];
        assert_eq!(second.map_name, "de_mirage");
        assert_eq!(second.reason_label, "2K HS");
        assert_eq!(second.weapon_label, "AK-47");
        assert_eq!(second.created_display, "20/12/2026 10:15");
    }

    #[test]
    fn test_delete_saved_clip_rejects_traversal_and_non_mp4() {
        let temp = tempfile::tempdir().unwrap();
        let valid = temp.path().join("clip_20261223_093000_de_mirage_kill.mp4");
        let txt = temp.path().join("notes.txt");
        std::fs::write(&valid, b"video").unwrap();
        std::fs::write(&txt, b"keep").unwrap();

        assert!(delete_saved_clip(temp.path(), "../secret.mp4").is_err());
        assert!(delete_saved_clip(temp.path(), "sub/clip.mp4").is_err());
        assert!(delete_saved_clip(temp.path(), "notes.txt").is_err());
        assert!(txt.exists());

        delete_saved_clip(temp.path(), "clip_20261223_093000_de_mirage_kill.mp4").unwrap();
        assert!(!valid.exists());
    }
}
