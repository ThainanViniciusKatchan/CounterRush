use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use config::{ClipsConfig, HardwareEncoder};
use windows_api::{AudioLoopbackPipe, JobObjectGuard};

use crate::clips::ring_buffer::parse_segment_index;
use crate::clips::ClipError;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const STDERR_TAIL_LINES: usize = 20;
const STARTUP_CHECK_DELAY: Duration = Duration::from_millis(250);
const GRACEFUL_STOP_TIMEOUT: Duration = Duration::from_millis(2500);
const SUPERVISOR_POLL_INTERVAL: Duration = Duration::from_millis(250);
const RECONNECT_INITIAL_BACKOFF: Duration = Duration::from_millis(1800);
const RECONNECT_MAX_BACKOFF: Duration = Duration::from_millis(4000);
const STABLE_UPTIME_RESET: Duration = Duration::from_secs(8);
const VIDEO_FAIL_RESTART_GRACE: Duration = Duration::from_millis(600);

const FATAL_VIDEO_STDERR_PATTERNS: [&str; 5] = [
    "acquirenextframe failed",
    "dxgi_error_access_lost",
    "error during demuxing",
    "eof timestamp not reliable",
    "failed to acquire next frame",
];

pub(crate) fn is_fatal_video_stderr_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    FATAL_VIDEO_STDERR_PATTERNS
        .iter()
        .any(|pattern| lower.contains(pattern))
}

fn latest_segment_signature(dir: &Path) -> Option<(u32, u64)> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut best: Option<(u32, u64)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(idx) = parse_segment_index(&name.to_string_lossy()) else {
            continue;
        };
        let modified_ms = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        match best {
            Some((_, best_ms)) if modified_ms < best_ms => {}
            Some((best_idx, best_ms)) if modified_ms == best_ms && idx <= best_idx => {}
            _ => best = Some((idx, modified_ms)),
        }
    }
    best
}

const FULL_SRGB_COLOR_FLAGS: [&str; 8] = [
    "-color_range",
    "pc",
    "-colorspace",
    "bt709",
    "-color_primaries",
    "bt709",
    "-color_trc",
    "iec61966-2-1",
];

static PROBE_CACHE: OnceLock<Mutex<HashMap<String, (String, FfmpegCapabilities)>>> =
    OnceLock::new();

fn probe_cache() -> &'static Mutex<HashMap<String, (String, FfmpegCapabilities)>> {
    PROBE_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioInputSpec {
    pub pipe_path: String,
    pub sample_rate: u32,
    pub channels: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FfmpegCapabilities {
    pub version_line: String,
    pub has_ddagrab: bool,
    pub has_vsrc_amf: bool,
    pub has_vpp_amf: bool,
    pub has_vpp_qsv: bool,
    pub available_hw_encoders: Vec<String>,
    pub working_hw_encoders: Vec<HardwareEncoder>,
    pub recommended_encoder: Option<HardwareEncoder>,
    pub detected_gpu_name: Option<String>,
}

impl Default for FfmpegCapabilities {
    fn default() -> Self {
        Self {
            version_line: String::new(),
            has_ddagrab: true,
            has_vsrc_amf: false,
            has_vpp_amf: false,
            has_vpp_qsv: false,
            available_hw_encoders: Vec::new(),
            working_hw_encoders: Vec::new(),
            recommended_encoder: None,
            detected_gpu_name: None,
        }
    }
}

fn new_hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn is_ffmpeg_runnable(candidate: &str) -> bool {
    new_hidden_command(candidate)
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(windows)]
fn find_winget_or_common_ffmpeg() -> Option<PathBuf> {
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        let base = PathBuf::from(local_app_data)
            .join("Microsoft")
            .join("WinGet");

        let direct_link = base.join("Links").join("ffmpeg.exe");
        if direct_link.is_file() {
            return Some(direct_link);
        }

        let packages_dir = base.join("Packages");
        if let Ok(packages) = std::fs::read_dir(packages_dir) {
            for pkg in packages.flatten() {
                let pkg_name = pkg.file_name().to_string_lossy().to_ascii_lowercase();
                if !pkg_name.contains("ffmpeg") {
                    continue;
                }
                let direct_bin = pkg.path().join("bin").join("ffmpeg.exe");
                if direct_bin.is_file() {
                    return Some(direct_bin);
                }
                if let Ok(children) = std::fs::read_dir(pkg.path()) {
                    for child in children.flatten() {
                        let nested_bin = child.path().join("bin").join("ffmpeg.exe");
                        if nested_bin.is_file() {
                            return Some(nested_bin);
                        }
                    }
                }
            }
        }
    }

    for fixed in [
        r"C:\ffmpeg\bin\ffmpeg.exe",
        r"C:\Program Files\ffmpeg\bin\ffmpeg.exe",
    ] {
        let p = PathBuf::from(fixed);
        if p.is_file() {
            return Some(p);
        }
    }

    None
}

pub fn detect_ffmpeg_path(configured_path: &str) -> String {
    let trimmed = configured_path.trim();
    if trimmed.is_empty() {
        return "ffmpeg".to_string();
    }
    if is_ffmpeg_runnable(trimmed) {
        return trimmed.to_string();
    }
    #[cfg(windows)]
    {
        if trimmed.eq_ignore_ascii_case("ffmpeg") || trimmed.eq_ignore_ascii_case("ffmpeg.exe") {
            if let Some(found) = find_winget_or_common_ffmpeg() {
                return found.to_string_lossy().into_owned();
            }
        }
    }
    trimmed.to_string()
}

fn run_ffmpeg_query(ffmpeg_path: &str, args: &[&str]) -> Result<String, ClipError> {
    let output = new_hidden_command(ffmpeg_path)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                ClipError::FfmpegNotFound {
                    configured_path: ffmpeg_path.to_string(),
                }
            } else {
                ClipError::Io(err)
            }
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(ClipError::RecorderStartFailed(format!(
            "Comando ffmpeg {:?} falhou ({}): {}",
            args,
            output.status,
            stderr.trim()
        )));
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn preferred_encoder_order_for_gpu(gpu_model: Option<&str>) -> [HardwareEncoder; 3] {
    let lower = gpu_model.unwrap_or("").to_ascii_lowercase();
    if lower.contains("amd") || lower.contains("radeon") {
        [
            HardwareEncoder::Amf,
            HardwareEncoder::Nvenc,
            HardwareEncoder::Qsv,
        ]
    } else if lower.contains("intel") || lower.contains("arc") || lower.contains("uhd") || lower.contains("iris") {
        [
            HardwareEncoder::Qsv,
            HardwareEncoder::Nvenc,
            HardwareEncoder::Amf,
        ]
    } else {
        [
            HardwareEncoder::Nvenc,
            HardwareEncoder::Amf,
            HardwareEncoder::Qsv,
        ]
    }
}

fn test_hw_encoder_init(ffmpeg_path: &str, encoder: HardwareEncoder) -> bool {
    new_hidden_command(ffmpeg_path)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=256x256:d=0.1",
            "-frames:v",
            "1",
            "-c:v",
            encoder.ffmpeg_name(),
            "-f",
            "null",
            "-",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn detect_local_gpu_name() -> Option<String> {
    let core = crate::OptimizerCore::default();
    if let Ok((_, hw, _, _)) = core.get_or_detect_hardware(None) {
        let model = hw.gpu.model.trim().to_string();
        if !model.is_empty() {
            return Some(model);
        }
    }
    None
}

pub fn probe_ffmpeg(ffmpeg_path: &str) -> Result<FfmpegCapabilities, ClipError> {
    let version_out = run_ffmpeg_query(ffmpeg_path, &["-version"])?;
    let version_line = version_out.lines().next().unwrap_or("ffmpeg").trim().to_string();

    let filters_out = run_ffmpeg_query(ffmpeg_path, &["-hide_banner", "-filters"])?;
    let has_filter = |target: &str| {
        filters_out
            .lines()
            .any(|line| line.split_whitespace().nth(1) == Some(target))
    };
    let has_ddagrab = has_filter("ddagrab");
    let has_vsrc_amf = has_filter("vsrc_amf");
    let has_vpp_amf = has_filter("vpp_amf");
    let has_vpp_qsv = has_filter("vpp_qsv");

    let encoders_out = run_ffmpeg_query(ffmpeg_path, &["-hide_banner", "-encoders"])?;
    let mut available_hw_encoders = Vec::new();
    let mut listed_enums = Vec::new();
    for encoder in HardwareEncoder::ALL {
        let name = encoder.ffmpeg_name();
        let present = encoders_out
            .lines()
            .any(|line| line.split_whitespace().nth(1) == Some(name));
        if present {
            available_hw_encoders.push(name.to_string());
            listed_enums.push(encoder);
        }
    }

    let detected_gpu_name = detect_local_gpu_name();
    let priority = preferred_encoder_order_for_gpu(detected_gpu_name.as_deref());
    let mut working_hw_encoders = Vec::new();

    for enc in priority {
        if listed_enums.contains(&enc) && test_hw_encoder_init(ffmpeg_path, enc) {
            working_hw_encoders.push(enc);
        }
    }

    let recommended_encoder = working_hw_encoders.first().copied();

    Ok(FfmpegCapabilities {
        version_line,
        has_ddagrab,
        has_vsrc_amf,
        has_vpp_amf,
        has_vpp_qsv,
        available_hw_encoders,
        working_hw_encoders,
        recommended_encoder,
        detected_gpu_name,
    })
}

pub fn probe_ffmpeg_resolved(
    configured_path: &str,
) -> Result<(String, FfmpegCapabilities), ClipError> {
    let key = configured_path.trim().to_string();
    let resolved = detect_ffmpeg_path(configured_path);
    let caps = probe_ffmpeg(&resolved)?;
    if let Ok(mut cache) = probe_cache().lock() {
        cache.insert(key, (resolved.clone(), caps.clone()));
    }
    Ok((resolved, caps))
}

pub fn probe_ffmpeg_cached(
    configured_path: &str,
) -> Result<(String, FfmpegCapabilities), ClipError> {
    let key = configured_path.trim().to_string();
    if let Ok(cache) = probe_cache().lock() {
        if let Some(hit) = cache.get(&key) {
            return Ok(hit.clone());
        }
    }
    probe_ffmpeg_resolved(configured_path)
}

pub fn resolve_effective_encoder(
    config: &ClipsConfig,
    caps: &FfmpegCapabilities,
) -> HardwareEncoder {
    if config.encoder_auto {
        if let Some(rec) = caps.recommended_encoder {
            return rec;
        }
    } else if !caps.working_hw_encoders.is_empty()
        && !caps.working_hw_encoders.contains(&config.encoder)
    {
        if let Some(rec) = caps.recommended_encoder {
            return rec;
        }
    }
    config.encoder
}

pub fn validate_capture_environment(
    config: &ClipsConfig,
) -> Result<(String, HardwareEncoder, FfmpegCapabilities), ClipError> {
    config.validate().map_err(ClipError::InvalidConfig)?;

    #[cfg(not(windows))]
    {
        return Err(ClipError::UnsupportedPlatform(
            "A captura DXGI/AMF requer Windows 10/11.".to_string(),
        ));
    }

    #[cfg(windows)]
    {
        let (resolved, caps) = probe_ffmpeg_cached(&config.ffmpeg_path)?;
        let effective_encoder = resolve_effective_encoder(config, &caps);

        if !caps.has_ddagrab {
            return Err(ClipError::FilterNotSupported {
                filter: "ddagrab".to_string(),
                detail: format!(
                    "O FFmpeg ({}) não possui o filtro ddagrab compilado.",
                    caps.version_line
                ),
            });
        }

        let target_name = effective_encoder.ffmpeg_name();
        if !caps.available_hw_encoders.iter().any(|e| e == target_name) {
            return Err(ClipError::EncoderNotSupported {
                encoder: target_name.to_string(),
                available: caps.available_hw_encoders,
            });
        }

        if !caps.working_hw_encoders.is_empty()
            && !caps.working_hw_encoders.contains(&effective_encoder)
        {
            return Err(ClipError::EncoderNotSupported {
                encoder: target_name.to_string(),
                available: caps
                    .working_hw_encoders
                    .iter()
                    .map(|e| e.ffmpeg_name().to_string())
                    .collect(),
            });
        }

        Ok((resolved, effective_encoder, caps))
    }
}

pub fn build_ddagrab_spec(config: &ClipsConfig) -> String {
    format!(
        "ddagrab=output_idx={}:framerate={}:draw_mouse=0:output_fmt=bgra:allow_fallback=1:dup_frames=1",
        config.output_idx, config.fps
    )
}

fn build_sw_full_srgb_filter(config: &ClipsConfig, has_explicit_scale: bool) -> String {
    if has_explicit_scale {
        format!(
            "fps={},hwdownload,format=bgra,scale={}:{}:in_range=full:out_range=full:out_color_matrix=bt709:flags=fast_bilinear,format=nv12,setparams=range=pc:colorspace=bt709:color_primaries=bt709:color_trc=iec61966-2-1",
            config.fps, config.width, config.height
        )
    } else {
        format!(
            "fps={},hwdownload,format=bgra,scale=in_range=full:out_range=full:out_color_matrix=bt709,format=nv12,setparams=range=pc:colorspace=bt709:color_primaries=bt709:color_trc=iec61966-2-1",
            config.fps
        )
    }
}

pub fn build_capture_args(config: &ClipsConfig) -> Vec<String> {
    build_capture_args_for_caps(config, config.encoder, &FfmpegCapabilities::default())
}

pub fn build_capture_args_for_caps(
    config: &ClipsConfig,
    encoder: HardwareEncoder,
    caps: &FfmpegCapabilities,
) -> Vec<String> {
    build_capture_args_with_audio(config, encoder, caps, None)
}

pub fn build_capture_args_with_audio(
    config: &ClipsConfig,
    encoder: HardwareEncoder,
    caps: &FfmpegCapabilities,
    audio: Option<&AudioInputSpec>,
) -> Vec<String> {
    let ddagrab = build_ddagrab_spec(config);
    let bitrate = format!("{}k", config.bitrate_kbps);
    let bufsize = format!("{}k", config.bitrate_kbps.saturating_mul(2));
    let gop = config.fps.saturating_mul(config.segment_duration_secs).to_string();
    let seg_secs = config.segment_duration_secs.to_string();
    let wrap = config.effective_wrap_count().to_string();
    let force_kf = format!("expr:gte(t,n_forced*{})", config.segment_duration_secs);
    let seg_pattern = config
        .temp_buffer_dir
        .join("seg_%03d.ts")
        .to_string_lossy()
        .into_owned();
    let has_explicit_scale = config.width > 0 && config.height > 0;

    let mut args = vec![
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "warning".to_string(),
    ];
    if audio.is_some() {
        args.push("-xerror".to_string());
    }

    let append_audio_input = |args: &mut Vec<String>, a: &AudioInputSpec| {
        args.extend([
            "-f".to_string(),
            "f32le".to_string(),
            "-ar".to_string(),
            a.sample_rate.to_string(),
            "-ac".to_string(),
            a.channels.to_string(),
            "-i".to_string(),
            a.pipe_path.clone(),
        ]);
    };

    match encoder {
        HardwareEncoder::Nvenc => {
            let vf = if has_explicit_scale {
                build_sw_full_srgb_filter(config, true)
            } else {
                format!("fps={}", config.fps)
            };
            args.extend([
                "-init_hw_device".to_string(),
                "d3d11va".to_string(),
                "-f".to_string(),
                "lavfi".to_string(),
                "-i".to_string(),
                ddagrab,
            ]);
            if let Some(a) = audio {
                append_audio_input(&mut args, a);
                args.extend([
                    "-map".to_string(),
                    "0:v:0".to_string(),
                    "-map".to_string(),
                    "1:a:0".to_string(),
                ]);
            }
            args.extend([
                "-vf".to_string(),
                vf,
                "-c:v".to_string(),
                "h264_nvenc".to_string(),
                "-preset".to_string(),
                "p4".to_string(),
                "-tune".to_string(),
                "ll".to_string(),
                "-profile:v".to_string(),
                "high".to_string(),
                "-rc".to_string(),
                "cbr".to_string(),
                "-forced-idr".to_string(),
                "1".to_string(),
                "-b:v".to_string(),
                bitrate.clone(),
                "-maxrate".to_string(),
                bitrate,
                "-bufsize".to_string(),
                bufsize,
            ]);
        }
        HardwareEncoder::Qsv => {
            let filter = if caps.has_vpp_qsv {
                if has_explicit_scale {
                    format!(
                        "{ddagrab},fps={},hwmap=derive_device=qsv,format=qsv,vpp_qsv=w={}:h={}:format=nv12:out_range=full:out_color_matrix=bt709:out_color_primaries=bt709:out_color_transfer=iec61966-2-1",
                        config.fps, config.width, config.height
                    )
                } else {
                    format!(
                        "{ddagrab},fps={},hwmap=derive_device=qsv,format=qsv,vpp_qsv=format=nv12:out_range=full:out_color_matrix=bt709:out_color_primaries=bt709:out_color_transfer=iec61966-2-1",
                        config.fps
                    )
                }
            } else {
                format!("{ddagrab},fps={},hwmap=derive_device=qsv,format=qsv", config.fps)
            };
            args.extend([
                "-init_hw_device".to_string(),
                "d3d11va:,vendor_id=0x8086".to_string(),
            ]);
            if let Some(a) = audio {
                append_audio_input(&mut args, a);
                args.extend([
                    "-filter_complex".to_string(),
                    format!("{filter}[v]"),
                    "-map".to_string(),
                    "[v]".to_string(),
                    "-map".to_string(),
                    "0:a:0".to_string(),
                ]);
            } else {
                args.extend(["-filter_complex".to_string(), filter]);
            }
            args.extend([
                "-c:v".to_string(),
                "h264_qsv".to_string(),
                "-preset".to_string(),
                "veryfast".to_string(),
                "-profile:v".to_string(),
                "high".to_string(),
                "-forced_idr".to_string(),
                "1".to_string(),
                "-b:v".to_string(),
                bitrate.clone(),
                "-maxrate".to_string(),
                bitrate,
                "-bufsize".to_string(),
                bufsize,
            ]);
        }
        HardwareEncoder::Amf => {
            let vf = if caps.has_vpp_amf {
                args.extend([
                    "-init_hw_device".to_string(),
                    "d3d11va=d3d0".to_string(),
                    "-init_hw_device".to_string(),
                    "amf=amf0".to_string(),
                    "-filter_hw_device".to_string(),
                    "amf0".to_string(),
                ]);
                if has_explicit_scale {
                    format!(
                        "fps={},hwdownload,format=bgra,hwupload,vpp_amf=w={}:h={}:format=nv12:color_profile=bt709:in_color_range=full:out_color_range=full:in_primaries=bt709:out_primaries=bt709:in_trc=iec61966-2-1:out_trc=iec61966-2-1",
                        config.fps, config.width, config.height
                    )
                } else {
                    format!(
                        "fps={},hwdownload,format=bgra,hwupload,vpp_amf=format=nv12:color_profile=bt709:in_color_range=full:out_color_range=full:in_primaries=bt709:out_primaries=bt709:in_trc=iec61966-2-1:out_trc=iec61966-2-1",
                        config.fps
                    )
                }
            } else {
                args.extend(["-init_hw_device".to_string(), "d3d11va".to_string()]);
                build_sw_full_srgb_filter(config, has_explicit_scale)
            };
            args.extend(["-f".to_string(), "lavfi".to_string(), "-i".to_string(), ddagrab]);
            if let Some(a) = audio {
                append_audio_input(&mut args, a);
                args.extend([
                    "-map".to_string(),
                    "0:v:0".to_string(),
                    "-map".to_string(),
                    "1:a:0".to_string(),
                ]);
            }
            args.extend([
                "-vf".to_string(),
                vf,
                "-c:v".to_string(),
                "h264_amf".to_string(),
                "-usage".to_string(),
                "lowlatency".to_string(),
                "-profile:v".to_string(),
                "high".to_string(),
                "-quality".to_string(),
                "balanced".to_string(),
                "-rc".to_string(),
                "cbr".to_string(),
                "-forced_idr".to_string(),
                "1".to_string(),
                "-b:v".to_string(),
                bitrate.clone(),
                "-maxrate".to_string(),
                bitrate,
                "-bufsize".to_string(),
                bufsize,
            ]);
        }
    }

    args.extend(FULL_SRGB_COLOR_FLAGS.iter().map(|s| (*s).to_string()));

    if audio.is_some() {
        args.extend([
            "-c:a".to_string(),
            "aac".to_string(),
            "-b:a".to_string(),
            "192k".to_string(),
            "-ar".to_string(),
            "48000".to_string(),
            "-ac".to_string(),
            "2".to_string(),
            "-shortest".to_string(),
        ]);
    }

    args.extend([
        "-g".to_string(),
        gop,
        "-force_key_frames".to_string(),
        force_kf,
        "-f".to_string(),
        "segment".to_string(),
        "-segment_time".to_string(),
        seg_secs,
        "-segment_wrap".to_string(),
        wrap,
        "-segment_format".to_string(),
        "mpegts".to_string(),
        "-reset_timestamps".to_string(),
        "1".to_string(),
        seg_pattern,
    ]);

    args
}

fn clear_stale_segments(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            let name = entry.file_name();
            if parse_segment_index(&name.to_string_lossy()).is_some() {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

struct ChildProcessHandle {
    child: Child,
    job: Option<JobObjectGuard>,
    audio_pipe: Option<AudioLoopbackPipe>,
    stderr_tail: Arc<Mutex<VecDeque<String>>>,
    video_stream_failed: Arc<AtomicBool>,
    stderr_thread: Option<JoinHandle<()>>,
    started_at: Instant,
}

impl ChildProcessHandle {
    fn spawn_with_audio(
        ffmpeg_path: &str,
        config: &ClipsConfig,
        encoder: HardwareEncoder,
        caps: &FfmpegCapabilities,
        stderr_tail: Arc<Mutex<VecDeque<String>>>,
    ) -> Result<Self, ClipError> {
        let mut audio_pipe = match AudioLoopbackPipe::start() {
            Ok(pipe) => Some(pipe),
            Err(err) => {
                eprintln!(
                    "[Clips] Áudio WASAPI indisponível ({err}); iniciando captura apenas de vídeo."
                );
                None
            }
        };
        let audio_spec = audio_pipe.as_ref().map(|pipe| AudioInputSpec {
            pipe_path: pipe.pipe_path().to_string(),
            sample_rate: pipe.sample_rate(),
            channels: pipe.channels(),
        });
        let args = build_capture_args_with_audio(config, encoder, caps, audio_spec.as_ref());

        let job = match JobObjectGuard::new_kill_on_close() {
            Ok(j) => j,
            Err(err) => {
                if let Some(mut pipe) = audio_pipe.take() {
                    pipe.stop();
                }
                return Err(ClipError::WindowsApi(err));
            }
        };
        let mut child = match new_hidden_command(ffmpeg_path)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(err) => {
                if let Some(mut pipe) = audio_pipe.take() {
                    pipe.stop();
                }
                return Err(if err.kind() == std::io::ErrorKind::NotFound {
                    ClipError::FfmpegNotFound {
                        configured_path: ffmpeg_path.to_string(),
                    }
                } else {
                    ClipError::RecorderStartFailed(err.to_string())
                });
            }
        };

        if let Err(err) = job.assign_pid(child.id()) {
            let _ = child.kill();
            let _ = child.wait();
            if let Some(mut pipe) = audio_pipe.take() {
                pipe.stop();
            }
            return Err(ClipError::WindowsApi(err));
        }

        let video_stream_failed = Arc::new(AtomicBool::new(false));
        let stderr_thread = child.stderr.take().and_then(|stderr| {
            let tail_ref = Arc::clone(&stderr_tail);
            let video_fail_ref = Arc::clone(&video_stream_failed);
            std::thread::Builder::new()
                .name("counterrush-ffmpeg-stderr".into())
                .spawn(move || {
                    let reader = BufReader::new(stderr);
                    for line in reader.lines().map_while(Result::ok) {
                        if is_fatal_video_stderr_line(&line) {
                            video_fail_ref.store(true, Ordering::SeqCst);
                        }
                        if let Ok(mut buf) = tail_ref.lock() {
                            if buf.len() >= STDERR_TAIL_LINES {
                                buf.pop_front();
                            }
                            buf.push_back(line);
                        }
                    }
                })
                .ok()
        });

        Ok(Self {
            child,
            job: Some(job),
            audio_pipe,
            stderr_tail,
            video_stream_failed,
            stderr_thread,
            started_at: Instant::now(),
        })
    }

    fn has_video_stream_failed(&self) -> bool {
        self.video_stream_failed.load(Ordering::SeqCst)
    }

    fn recent_stderr_string(&self) -> String {
        self.stderr_tail
            .lock()
            .map(|buf| buf.iter().cloned().collect::<Vec<_>>().join(" | "))
            .unwrap_or_default()
    }

    fn stop_gracefully(mut self) {
        if let Some(mut stdin) = self.child.stdin.take() {
            let _ = stdin.write_all(b"q\n");
            let _ = stdin.flush();
            drop(stdin);
        }

        if let Some(mut pipe) = self.audio_pipe.take() {
            pipe.stop();
        }

        let deadline = Instant::now() + GRACEFUL_STOP_TIMEOUT;
        let mut exited = false;
        while Instant::now() < deadline {
            match self.child.try_wait() {
                Ok(Some(_)) => {
                    exited = true;
                    break;
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(_) => break,
            }
        }

        if !exited {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }

        drop(self.job);
        if let Some(handle) = self.stderr_thread.take() {
            let _ = handle.join();
        }
    }
}

struct RecorderRuntime {
    keep_running: Arc<AtomicBool>,
    child_alive: Arc<AtomicBool>,
    stderr_tail: Arc<Mutex<VecDeque<String>>>,
    supervisor_thread: Option<JoinHandle<()>>,
}

pub struct FfmpegRecorder {
    runtime: Mutex<Option<RecorderRuntime>>,
}

impl Default for FfmpegRecorder {
    fn default() -> Self {
        Self::new()
    }
}

impl FfmpegRecorder {
    pub fn new() -> Self {
        Self {
            runtime: Mutex::new(None),
        }
    }

    pub fn start(&self, config: &ClipsConfig) -> Result<(), ClipError> {
        let mut guard = self
            .runtime
            .lock()
            .map_err(|_| ClipError::RecorderStartFailed("Mutex de gravação corrompido.".to_string()))?;

        if let Some(existing) = guard.as_ref() {
            if existing.keep_running.load(Ordering::SeqCst) {
                return Ok(());
            }
            let _ = guard.take();
        }

        let (resolved_ffmpeg, effective_encoder, caps) = validate_capture_environment(config)?;

        std::fs::create_dir_all(&config.temp_buffer_dir)?;
        clear_stale_segments(&config.temp_buffer_dir);

        let stderr_tail = Arc::new(Mutex::new(VecDeque::with_capacity(STDERR_TAIL_LINES)));
        let mut initial_proc = ChildProcessHandle::spawn_with_audio(
            &resolved_ffmpeg,
            config,
            effective_encoder,
            &caps,
            Arc::clone(&stderr_tail),
        )?;

        std::thread::sleep(STARTUP_CHECK_DELAY);

        if let Ok(Some(status)) = initial_proc.child.try_wait() {
            if let Some(mut pipe) = initial_proc.audio_pipe.take() {
                pipe.stop();
            }
            if let Some(handle) = initial_proc.stderr_thread.take() {
                let _ = handle.join();
            }
            let detail = initial_proc.recent_stderr_string();
            return Err(ClipError::RecorderStartFailed(format!(
                "FFmpeg encerrou imediatamente ({status}). Detalhes: {detail}"
            )));
        }

        let keep_running = Arc::new(AtomicBool::new(true));
        let child_alive = Arc::new(AtomicBool::new(true));

        let keep_ref = Arc::clone(&keep_running);
        let alive_ref = Arc::clone(&child_alive);
        let stderr_ref = Arc::clone(&stderr_tail);
        let buffer_dir = config.temp_buffer_dir.clone();
        let config_clone = config.clone();
        let segment_stall_timeout = Duration::from_secs(
            u64::from(config_clone.segment_duration_secs)
                .saturating_mul(2)
                .saturating_add(6)
                .max(14),
        );

        let supervisor_thread = std::thread::Builder::new()
            .name("counterrush-ffmpeg-supervisor".into())
            .spawn(move || {
                let mut current: Option<ChildProcessHandle> = Some(initial_proc);
                let mut backoff = RECONNECT_INITIAL_BACKOFF;
                let mut last_seg_index: Option<u32> = None;
                let mut last_seg_rotation_at = Instant::now();
                let mut video_fail_seen_at: Option<Instant> = None;

                while keep_ref.load(Ordering::SeqCst) {
                    let mut force_restart_reason: Option<String> = None;
                    if let Some(proc_handle) = current.as_mut() {
                        match proc_handle.child.try_wait() {
                            Ok(None) => {
                                alive_ref.store(true, Ordering::SeqCst);
                                if proc_handle.started_at.elapsed() >= STABLE_UPTIME_RESET {
                                    backoff = RECONNECT_INITIAL_BACKOFF;
                                }
                                if proc_handle.has_video_stream_failed() {
                                    let fail_at =
                                        *video_fail_seen_at.get_or_insert_with(Instant::now);
                                    if fail_at.elapsed() >= VIDEO_FAIL_RESTART_GRACE {
                                        force_restart_reason = Some(
                                            "Erro fatal de captura de vídeo detectado no stderr; reiniciando FFmpeg..."
                                                .to_string(),
                                        );
                                    }
                                } else {
                                    video_fail_seen_at = None;
                                }

                                if force_restart_reason.is_none() {
                                    if let Some((idx, _)) = latest_segment_signature(&buffer_dir) {
                                        if last_seg_index != Some(idx) {
                                            last_seg_index = Some(idx);
                                            last_seg_rotation_at = Instant::now();
                                        }
                                    }
                                    if proc_handle.started_at.elapsed() >= segment_stall_timeout
                                        && last_seg_rotation_at.elapsed() >= segment_stall_timeout
                                    {
                                        force_restart_reason = Some(format!(
                                            "Watchdog: nenhum novo segmento .ts rotacionado em {}s (captura de vídeo travada); reiniciando FFmpeg...",
                                            segment_stall_timeout.as_secs()
                                        ));
                                    }
                                }
                            }
                            Ok(Some(status)) => {
                                alive_ref.store(false, Ordering::SeqCst);
                                last_seg_index = None;
                                video_fail_seen_at = None;
                                if let Some(mut finished) = current.take() {
                                    if let Some(mut pipe) = finished.audio_pipe.take() {
                                        pipe.stop();
                                    }
                                    if let Some(h) = finished.stderr_thread.take() {
                                        let _ = h.join();
                                    }
                                    let detail = finished.recent_stderr_string();
                                    eprintln!(
                                        "[Clips] FFmpeg encerrou inesperadamente ({status}); reconectando captura... {detail}"
                                    );
                                }
                            }
                            Err(_) => {
                                alive_ref.store(false, Ordering::SeqCst);
                                last_seg_index = None;
                                video_fail_seen_at = None;
                                if let Some(mut finished) = current.take() {
                                    if let Some(mut pipe) = finished.audio_pipe.take() {
                                        pipe.stop();
                                    }
                                }
                            }
                        }
                    }

                    if let Some(reason) = force_restart_reason {
                        eprintln!("[Clips] {reason}");
                        alive_ref.store(false, Ordering::SeqCst);
                        last_seg_index = None;
                        video_fail_seen_at = None;
                        if let Some(zombie) = current.take() {
                            zombie.stop_gracefully();
                        }
                        continue;
                    }

                    if current.is_none() && keep_ref.load(Ordering::SeqCst) {
                        let slept_step = Duration::from_millis(50);
                        let mut waited = Duration::ZERO;
                        while waited < backoff && keep_ref.load(Ordering::SeqCst) {
                            std::thread::sleep(slept_step);
                            waited += slept_step;
                        }
                        if !keep_ref.load(Ordering::SeqCst) {
                            break;
                        }

                        clear_stale_segments(&buffer_dir);
                        match ChildProcessHandle::spawn_with_audio(
                            &resolved_ffmpeg,
                            &config_clone,
                            effective_encoder,
                            &caps,
                            Arc::clone(&stderr_ref),
                        ) {
                            Ok(new_proc) => {
                                alive_ref.store(true, Ordering::SeqCst);
                                last_seg_index = None;
                                last_seg_rotation_at = Instant::now();
                                video_fail_seen_at = None;
                                current = Some(new_proc);
                                backoff = (backoff * 2).min(RECONNECT_MAX_BACKOFF);
                            }
                            Err(err) => {
                                eprintln!("[Clips] Falha ao reconectar FFmpeg: {err}");
                                backoff = (backoff * 2).min(RECONNECT_MAX_BACKOFF);
                            }
                        }
                        continue;
                    }

                    std::thread::sleep(SUPERVISOR_POLL_INTERVAL);
                }

                alive_ref.store(false, Ordering::SeqCst);
                if let Some(proc_handle) = current.take() {
                    proc_handle.stop_gracefully();
                }
            })
            .map_err(|e| ClipError::RecorderStartFailed(e.to_string()))?;

        *guard = Some(RecorderRuntime {
            keep_running,
            child_alive,
            stderr_tail,
            supervisor_thread: Some(supervisor_thread),
        });

        Ok(())
    }

    pub fn stop(&self) {
        let runtime = match self.runtime.lock() {
            Ok(mut guard) => guard.take(),
            Err(_) => return,
        };
        let Some(mut runtime) = runtime else {
            return;
        };

        runtime.keep_running.store(false, Ordering::SeqCst);
        if let Some(handle) = runtime.supervisor_thread.take() {
            let _ = handle.join();
        }
        runtime.child_alive.store(false, Ordering::SeqCst);
    }

    pub fn is_running(&self) -> bool {
        let Ok(guard) = self.runtime.lock() else {
            return false;
        };
        guard
            .as_ref()
            .is_some_and(|rt| rt.keep_running.load(Ordering::SeqCst) && rt.child_alive.load(Ordering::SeqCst))
    }

    pub fn recent_stderr(&self) -> Vec<String> {
        let Ok(guard) = self.runtime.lock() else {
            return Vec::new();
        };
        let Some(rt) = guard.as_ref() else {
            return Vec::new();
        };
        rt.stderr_tail
            .lock()
            .map(|buf| buf.iter().cloned().collect())
            .unwrap_or_default()
    }
}

impl Drop for FfmpegRecorder {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preferred_encoder_order_for_gpu() {
        assert_eq!(
            preferred_encoder_order_for_gpu(Some("AMD Radeon RX 7600"))[0],
            HardwareEncoder::Amf
        );
        assert_eq!(
            preferred_encoder_order_for_gpu(Some("NVIDIA GeForce RTX 4070"))[0],
            HardwareEncoder::Nvenc
        );
        assert_eq!(
            preferred_encoder_order_for_gpu(Some("Intel Arc A750"))[0],
            HardwareEncoder::Qsv
        );
    }

    #[test]
    fn test_build_capture_args_nvenc_native_and_scaled() {
        let cfg = ClipsConfig::default();
        let args = build_capture_args(&cfg);
        assert!(args.contains(&"d3d11va".to_string()));
        assert!(args.contains(&"h264_nvenc".to_string()));
        assert!(args.contains(&"-forced-idr".to_string()));
        assert!(args.contains(&"-profile:v".to_string()));
        assert!(args.contains(&"high".to_string()));
        assert!(args.contains(&"-color_range".to_string()));
        assert!(args.contains(&"pc".to_string()));
        assert!(args.contains(&"-color_trc".to_string()));
        assert!(args.contains(&"iec61966-2-1".to_string()));
        assert!(args
            .iter()
            .any(|a| a.contains("ddagrab=output_idx=0:framerate=60:draw_mouse=0:output_fmt=bgra:allow_fallback=1:dup_frames=1")));
        assert!(args.contains(&"fps=60".to_string()));
        assert!(!args.iter().any(|a| a.contains("video_size")));
        assert!(args.contains(&"-f".to_string()));
        assert!(args.contains(&"segment".to_string()));
        assert!(args.contains(&"-segment_time".to_string()));
        assert!(args.contains(&"5".to_string()));
        assert!(args.contains(&"-segment_wrap".to_string()));
        assert!(args.contains(&cfg.effective_wrap_count().to_string()));
        assert!(args.last().unwrap().ends_with("seg_%03d.ts"));

        let mut scaled = ClipsConfig::default();
        scaled.width = 1280;
        scaled.height = 720;
        let scaled_args = build_capture_args(&scaled);
        assert!(scaled_args
            .iter()
            .any(|a| a.contains("scale=1280:720:in_range=full:out_range=full:out_color_matrix=bt709")));
    }

    #[test]
    fn test_build_capture_args_amf_uses_ddagrab_full_srgb_and_no_vsrc_amf() {
        let mut amf_cfg = ClipsConfig::default();
        amf_cfg.encoder = HardwareEncoder::Amf;
        amf_cfg.width = 1280;
        amf_cfg.height = 720;

        let caps_vpp = FfmpegCapabilities {
            has_vsrc_amf: true,
            has_vpp_amf: true,
            ..FfmpegCapabilities::default()
        };
        let vpp_args = build_capture_args_for_caps(&amf_cfg, HardwareEncoder::Amf, &caps_vpp);
        assert!(vpp_args.contains(&"d3d11va=d3d0".to_string()));
        assert!(vpp_args.contains(&"amf=amf0".to_string()));
        assert!(!vpp_args.iter().any(|a| a.contains("vsrc_amf")));
        assert!(vpp_args
            .iter()
            .any(|a| a.contains("ddagrab=output_idx=0:framerate=60:draw_mouse=0:output_fmt=bgra")));
        assert!(vpp_args.iter().any(|a| a.contains(
            "vpp_amf=w=1280:h=720:format=nv12:color_profile=bt709:in_color_range=full:out_color_range=full:in_primaries=bt709:out_primaries=bt709:in_trc=iec61966-2-1:out_trc=iec61966-2-1"
        )));
        assert!(vpp_args.contains(&"-forced_idr".to_string()));
        assert!(vpp_args.contains(&"lowlatency".to_string()));
        assert!(vpp_args.contains(&"pc".to_string()));
        assert!(vpp_args.contains(&"iec61966-2-1".to_string()));

        let mut native_cfg = ClipsConfig::default();
        native_cfg.encoder = HardwareEncoder::Amf;
        let native_args = build_capture_args_for_caps(&native_cfg, HardwareEncoder::Amf, &caps_vpp);
        assert!(native_args.iter().any(|a| a.contains(
            "vpp_amf=format=nv12:color_profile=bt709:in_color_range=full:out_color_range=full"
        )));

        let caps_fallback = FfmpegCapabilities {
            has_vsrc_amf: false,
            has_vpp_amf: false,
            ..FfmpegCapabilities::default()
        };
        let fb_args = build_capture_args_for_caps(&amf_cfg, HardwareEncoder::Amf, &caps_fallback);
        assert!(fb_args.iter().any(|a| a.contains(
            "hwdownload,format=bgra,scale=1280:720:in_range=full:out_range=full:out_color_matrix=bt709"
        )));
    }

    #[test]
    fn test_build_capture_args_qsv_full_srgb() {
        let mut qsv_cfg = ClipsConfig::default();
        qsv_cfg.encoder = HardwareEncoder::Qsv;
        qsv_cfg.width = 1920;
        qsv_cfg.height = 1080;
        let caps = FfmpegCapabilities {
            has_vpp_qsv: true,
            ..FfmpegCapabilities::default()
        };
        let qsv_args = build_capture_args_for_caps(&qsv_cfg, HardwareEncoder::Qsv, &caps);
        assert!(qsv_args.contains(&"d3d11va:,vendor_id=0x8086".to_string()));
        assert!(qsv_args.contains(&"-filter_complex".to_string()));
        assert!(qsv_args.iter().any(|a| a.contains(
            "hwmap=derive_device=qsv,format=qsv,vpp_qsv=w=1920:h=1080:format=nv12:out_range=full:out_color_matrix=bt709:out_color_primaries=bt709:out_color_transfer=iec61966-2-1"
        )));
        assert!(qsv_args.contains(&"h264_qsv".to_string()));
        assert!(qsv_args.contains(&"pc".to_string()));
        assert!(qsv_args.contains(&"iec61966-2-1".to_string()));
    }

    #[test]
    fn test_probe_ffmpeg_missing_binary_returns_clear_error() {
        let err = probe_ffmpeg("counterrush_nonexistent_ffmpeg_binary_12345").unwrap_err();
        assert!(matches!(err, ClipError::FfmpegNotFound { .. }));
    }

    #[test]
    fn test_probe_ffmpeg_cached_returns_prepopulated_entry_without_spawning() {
        let fake_key = "counterrush_cached_fake_ffmpeg_key";
        let fake_caps = FfmpegCapabilities {
            version_line: "ffmpeg test cached".to_string(),
            has_ddagrab: true,
            has_vpp_amf: true,
            available_hw_encoders: vec!["h264_amf".to_string()],
            working_hw_encoders: vec![HardwareEncoder::Amf],
            recommended_encoder: Some(HardwareEncoder::Amf),
            detected_gpu_name: Some("AMD Radeon RX 7600".to_string()),
            ..FfmpegCapabilities::default()
        };
        probe_cache()
            .lock()
            .unwrap()
            .insert(fake_key.to_string(), ("resolved_fake".to_string(), fake_caps.clone()));

        let (resolved, cached) = probe_ffmpeg_cached(fake_key).unwrap();
        assert_eq!(resolved, "resolved_fake");
        assert_eq!(cached, fake_caps);

        probe_cache().lock().unwrap().remove(fake_key);
    }

    #[test]
    fn test_build_capture_args_with_audio_all_encoders() {
        let audio = AudioInputSpec {
            pipe_path: r"\\.\pipe\counterrush_audio_test_1".to_string(),
            sample_rate: 48_000,
            channels: 2,
        };
        let caps_vpp = FfmpegCapabilities {
            has_vpp_amf: true,
            has_vpp_qsv: true,
            ..FfmpegCapabilities::default()
        };
        let caps_sw = FfmpegCapabilities {
            has_vpp_amf: false,
            has_vpp_qsv: false,
            ..FfmpegCapabilities::default()
        };

        let assert_common_audio = |args: &[String], v_map: &str, a_map: &str| {
            assert!(args.contains(&"-xerror".to_string()));
            assert!(args.contains(&"f32le".to_string()));
            assert!(args.contains(&"48000".to_string()));
            assert!(args.contains(&"2".to_string()));
            assert!(args.contains(&audio.pipe_path));
            assert!(args.contains(&"-map".to_string()));
            assert!(args.contains(&v_map.to_string()));
            assert!(args.contains(&a_map.to_string()));
            assert!(args.contains(&"-c:a".to_string()));
            assert!(args.contains(&"aac".to_string()));
            assert!(args.contains(&"192k".to_string()));
            assert!(args.contains(&"-shortest".to_string()));
            assert!(!args.iter().any(|a| a.contains("vsrc_amf")));
        };

        let nvenc = build_capture_args_with_audio(
            &ClipsConfig::default(),
            HardwareEncoder::Nvenc,
            &caps_vpp,
            Some(&audio),
        );
        assert_common_audio(&nvenc, "0:v:0", "1:a:0");

        let mut amf_cfg = ClipsConfig::default();
        amf_cfg.encoder = HardwareEncoder::Amf;
        let amf_vpp =
            build_capture_args_with_audio(&amf_cfg, HardwareEncoder::Amf, &caps_vpp, Some(&audio));
        assert_common_audio(&amf_vpp, "0:v:0", "1:a:0");
        assert!(amf_vpp.iter().any(|a| a.contains("vpp_amf=")));

        let amf_sw =
            build_capture_args_with_audio(&amf_cfg, HardwareEncoder::Amf, &caps_sw, Some(&audio));
        assert_common_audio(&amf_sw, "0:v:0", "1:a:0");
        assert!(amf_sw.iter().any(|a| a.contains("hwdownload,format=bgra")));

        let mut qsv_cfg = ClipsConfig::default();
        qsv_cfg.encoder = HardwareEncoder::Qsv;
        let qsv =
            build_capture_args_with_audio(&qsv_cfg, HardwareEncoder::Qsv, &caps_vpp, Some(&audio));
        assert_common_audio(&qsv, "[v]", "0:a:0");
        assert!(qsv.iter().any(|a| a.ends_with("[v]")));
    }

    #[test]
    fn test_is_fatal_video_stderr_line_detection() {
        assert!(is_fatal_video_stderr_line(
            "[Parsed_ddagrab_0 @ 0x123] AcquireNextFrame failed: 887a0026"
        ));
        assert!(is_fatal_video_stderr_line(
            "[in#0/lavfi @ 0x456] Error during demuxing: Generic error in an external library"
        ));
        assert!(is_fatal_video_stderr_line("DXGI_ERROR_ACCESS_LOST"));
        assert!(is_fatal_video_stderr_line("EOF timestamp not reliable"));
        assert!(!is_fatal_video_stderr_line(
            "[aist#1:0/pcm_f32le @ 0x789] Guessed Channel Layout: stereo"
        ));
    }
}
