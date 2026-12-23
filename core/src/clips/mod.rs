pub mod gsi;
pub mod library;
pub mod recorder;
pub mod remuxer;
pub mod ring_buffer;
pub mod service;
pub mod weapons;

use std::path::{Path, PathBuf};
use thiserror::Error;

use crate::{current_exe_dir, is_workspace_cwd, join_dir};

pub use config::{ClipsConfig, HardwareEncoder};
pub use gsi::{
    install_gsi_cfg, is_gsi_cfg_installed_and_current, render_gsi_cfg, ClipTriggerEvent, GsiAuth,
    GsiHttpServer, GsiMap, GsiPayload, GsiPlayer, GsiPlayerState, GsiProvider, GsiRound,
    GsiTracker, GsiWeapon, KillEvent, MultiKillAggregator, GSI_CFG_FILENAME,
};
pub use library::{
    delete_saved_clip, format_bytes_human, scan_saved_clips, ClipLibraryItem, ClipLibrarySummary,
};
pub use recorder::{
    build_capture_args, build_capture_args_for_caps, build_capture_args_with_audio,
    build_ddagrab_spec, detect_ffmpeg_path, preferred_encoder_order_for_gpu, probe_ffmpeg,
    probe_ffmpeg_cached, probe_ffmpeg_resolved, resolve_effective_encoder,
    validate_capture_environment, AudioInputSpec, FfmpegCapabilities, FfmpegRecorder,
};
pub use remuxer::{
    build_output_filename, build_remux_args, format_concat_list, format_remux_log, ClipRemuxer,
    RemuxReport,
};
pub use ring_buffer::{
    parse_segment_index, select_ordered_closed_segments, select_segments_for_window, RingBuffer,
    SegmentMeta, StagedSegments, TempRemuxDir,
};
pub use service::{
    ClipCaptureService, ClipEventCallback, ClipsRuntimeStatus, RecorderBackend, RemuxBackend,
};
pub use weapons::{
    normalize_weapon_id, weapon_display_name, weapon_from_short_tag, weapon_matches_filter,
    weapon_short_tag, Cs2WeaponInfo, WeaponCategory, CS2_WEAPONS,
};

#[derive(Error, Debug)]
pub enum ClipError {
    #[error("Configuração de clips inválida: {0}")]
    InvalidConfig(String),
    #[error("Plataforma não suportada para captura ddagrab: {0}")]
    UnsupportedPlatform(String),
    #[error("FFmpeg não encontrado no caminho configurado ('{configured_path}'). Instale o FFmpeg e adicione ao PATH ou ajuste 'ffmpeg_path' em config/clips.json.")]
    FfmpegNotFound { configured_path: String },
    #[error("Filtro FFmpeg '{filter}' não suportado nesta instalação: {detail}")]
    FilterNotSupported { filter: String, detail: String },
    #[error("Encoder de hardware '{encoder}' não suportado pelo FFmpeg local. Encoders detectados: {available:?}")]
    EncoderNotSupported {
        encoder: String,
        available: Vec<String>,
    },
    #[error("Falha ao iniciar captura FFmpeg: {0}")]
    RecorderStartFailed(String),
    #[error("O gravador FFmpeg não está em execução")]
    RecorderNotRunning,
    #[error("Nenhum segmento .ts finalizado disponível no buffer '{0}'")]
    NoReadySegments(PathBuf),
    #[error("Falha no remux para MP4: {0}")]
    RemuxFailed(String),
    #[error("Erro no servidor HTTP GSI: {0}")]
    GsiServer(String),
    #[error("Erro nas configurações de clips: {0}")]
    Config(#[from] config::ConfigError),
    #[error("Erro na API do Windows: {0}")]
    WindowsApi(#[from] windows_api::WindowsApiError),
    #[error("Erro de I/O no módulo de clips: {0}")]
    Io(#[from] std::io::Error),
}

pub(crate) fn resolve_clips_config_path_with(exe_dir: Option<&Path>, cwd: &Path) -> PathBuf {
    if let Some(dir) = exe_dir {
        let candidate = join_dir(dir, &["config", "clips.json"]);
        if candidate.exists() {
            return candidate;
        }
    }

    if is_workspace_cwd(cwd) {
        let direct = join_dir(cwd, &["config", "clips.json"]);
        if direct.exists() {
            return direct;
        }
    }

    if let Some(dir) = exe_dir {
        return join_dir(dir, &["config", "clips.json"]);
    }

    join_dir(cwd, &["config", "clips.json"])
}

pub fn resolve_clips_config_path() -> PathBuf {
    resolve_clips_config_path_with(current_exe_dir().as_deref(), Path::new("."))
}
