use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

use crate::{write_file_atomically, ConfigError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HardwareEncoder {
    #[default]
    #[serde(rename = "h264_nvenc")]
    Nvenc,
    #[serde(rename = "h264_amf")]
    Amf,
    #[serde(rename = "h264_qsv")]
    Qsv,
}

impl HardwareEncoder {
    pub const ALL: [Self; 3] = [Self::Nvenc, Self::Amf, Self::Qsv];

    pub fn ffmpeg_name(self) -> &'static str {
        match self {
            Self::Nvenc => "h264_nvenc",
            Self::Amf => "h264_amf",
            Self::Qsv => "h264_qsv",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Nvenc => "NVIDIA NVENC (h264_nvenc)",
            Self::Amf => "AMD AMF (h264_amf)",
            Self::Qsv => "Intel QuickSync (h264_qsv)",
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            Self::Nvenc => "NVENC",
            Self::Amf => "AMF",
            Self::Qsv => "QSV",
        }
    }

    pub fn all() -> &'static [Self] {
        &Self::ALL
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "h264_nvenc" | "nvenc" => Some(Self::Nvenc),
            "h264_amf" | "amf" => Some(Self::Amf),
            "h264_qsv" | "qsv" => Some(Self::Qsv),
            _ => None,
        }
    }
}

fn default_temp_buffer_dir() -> PathBuf {
    std::env::temp_dir().join("CounterRush").join("clips_buffer")
}

fn default_output_clips_dir() -> PathBuf {
    if let Some(profile) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
        return PathBuf::from(profile)
            .join("Videos")
            .join("CounterRush")
            .join("Clips");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home)
            .join("Videos")
            .join("CounterRush")
            .join("Clips");
    }
    PathBuf::from("clips")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipsConfig {
    pub enabled: bool,
    pub auto_record_on_cs2_launch: bool,
    pub gsi_host: String,
    pub gsi_port: u16,
    pub gsi_endpoint_path: String,
    pub gsi_auth_token: Option<String>,
    pub ffmpeg_path: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub encoder_auto: bool,
    pub encoder: HardwareEncoder,
    pub output_idx: u32,
    pub segment_duration_secs: u32,
    pub segment_wrap_count: u32,
    pub segment_settle_grace_ms: u64,
    pub temp_buffer_dir: PathBuf,
    pub pre_kill_secs: u64,
    pub post_kill_delay_secs: u64,
    pub multi_kill_window_secs: u64,
    pub output_clips_dir: PathBuf,
    pub trigger_on_kill: bool,
    pub trigger_on_headshot: bool,
    pub min_kills_per_clip: u32,
    pub headshot_only: bool,
    pub one_tap_only: bool,
    pub allowed_weapons: Vec<String>,
}

impl Default for ClipsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            auto_record_on_cs2_launch: false,
            gsi_host: "127.0.0.1".to_string(),
            gsi_port: 3000,
            gsi_endpoint_path: "/gsi".to_string(),
            gsi_auth_token: None,
            ffmpeg_path: "ffmpeg".to_string(),
            width: 0,
            height: 0,
            fps: 60,
            bitrate_kbps: 12000,
            encoder_auto: true,
            encoder: HardwareEncoder::Nvenc,
            output_idx: 0,
            segment_duration_secs: 5,
            segment_wrap_count: 6,
            segment_settle_grace_ms: 500,
            temp_buffer_dir: default_temp_buffer_dir(),
            pre_kill_secs: 15,
            post_kill_delay_secs: 3,
            multi_kill_window_secs: 12,
            output_clips_dir: default_output_clips_dir(),
            trigger_on_kill: true,
            trigger_on_headshot: true,
            min_kills_per_clip: 1,
            headshot_only: false,
            one_tap_only: false,
            allowed_weapons: Vec::new(),
        }
    }
}

impl ClipsConfig {
    pub fn normalized_endpoint_path(&self) -> String {
        let trimmed = self.gsi_endpoint_path.trim();
        if trimmed.is_empty() {
            return "/gsi".to_string();
        }
        if trimmed.starts_with('/') {
            trimmed.to_string()
        } else {
            format!("/{trimmed}")
        }
    }

    pub fn gsi_uri(&self) -> String {
        let host = self.gsi_host.trim();
        let host = if host.is_empty() { "127.0.0.1" } else { host };
        let path = self.normalized_endpoint_path();
        format!("http://{host}:{}{path}", self.gsi_port)
    }

    pub fn effective_headshot_only(&self) -> bool {
        self.headshot_only || self.one_tap_only || (!self.trigger_on_kill && self.trigger_on_headshot)
    }

    pub fn effective_wrap_count(&self) -> u32 {
        let seg_secs = u64::from(self.segment_duration_secs.max(1));
        let total_window = self
            .pre_kill_secs
            .saturating_add(self.multi_kill_window_secs)
            .saturating_add(self.post_kill_delay_secs);
        let needed_segments = total_window.div_ceil(seg_secs).saturating_add(2);
        let needed_u32 = u32::try_from(needed_segments).unwrap_or(u32::MAX);
        self.segment_wrap_count.max(needed_u32).max(2)
    }

    pub fn requires_recorder_restart(&self, other: &Self) -> bool {
        self.ffmpeg_path != other.ffmpeg_path
            || self.width != other.width
            || self.height != other.height
            || self.fps != other.fps
            || self.bitrate_kbps != other.bitrate_kbps
            || self.encoder != other.encoder
            || self.output_idx != other.output_idx
            || self.segment_duration_secs != other.segment_duration_secs
            || self.effective_wrap_count() != other.effective_wrap_count()
            || self.temp_buffer_dir != other.temp_buffer_dir
            || self.output_clips_dir != other.output_clips_dir
            || self.gsi_host != other.gsi_host
            || self.gsi_port != other.gsi_port
            || self.gsi_endpoint_path != other.gsi_endpoint_path
            || self.gsi_auth_token != other.gsi_auth_token
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.gsi_host.trim().is_empty() {
            return Err("gsi_host não pode ser vazio.".to_string());
        }
        if self.gsi_port == 0 {
            return Err("gsi_port deve estar entre 1 e 65535.".to_string());
        }
        if self.ffmpeg_path.trim().is_empty() {
            return Err("ffmpeg_path não pode ser vazio.".to_string());
        }
        if !(15..=240).contains(&self.fps) {
            return Err("fps deve estar entre 15 e 240.".to_string());
        }
        if self.bitrate_kbps < 500 {
            return Err("bitrate_kbps deve ser no mínimo 500.".to_string());
        }
        if self.segment_duration_secs < 1 {
            return Err("segment_duration_secs deve ser no mínimo 1 segundo.".to_string());
        }
        if self.segment_wrap_count < 2 {
            return Err("segment_wrap_count deve ser no mínimo 2 segmentos.".to_string());
        }
        if !(1..=5).contains(&self.min_kills_per_clip) {
            return Err("min_kills_per_clip deve estar entre 1 e 5.".to_string());
        }
        if !(3..=120).contains(&self.pre_kill_secs) {
            return Err("pre_kill_secs deve estar entre 3 e 120 segundos.".to_string());
        }
        if !(1..=30).contains(&self.post_kill_delay_secs) {
            return Err("post_kill_delay_secs deve estar entre 1 e 30 segundos.".to_string());
        }
        if self.multi_kill_window_secs > 60 {
            return Err("multi_kill_window_secs deve estar entre 0 e 60 segundos.".to_string());
        }
        let native_size = self.width == 0 && self.height == 0;
        let valid_explicit_size =
            self.width >= 320 && self.height >= 240 && self.width % 2 == 0 && self.height % 2 == 0;
        if !native_size && !valid_explicit_size {
            return Err(
                "Resolução inválida: use 0x0 (nativa) ou dimensões pares >= 320x240.".to_string(),
            );
        }
        Ok(())
    }

    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        let content = std::fs::read_to_string(path.as_ref())?;
        let trimmed = content.trim_start_matches('\u{feff}').trim();
        if trimmed.is_empty() {
            let default_cfg = Self::default();
            let _ = default_cfg.save_to_file(path.as_ref());
            return Ok(default_cfg);
        }
        let config = serde_json::from_str(trimmed)?;
        Ok(config)
    }

    pub fn save_to_file<P: AsRef<Path>>(&self, path: P) -> Result<(), ConfigError> {
        let json = serde_json::to_string_pretty(self)?;
        write_file_atomically(path.as_ref(), &json)
    }

    pub fn load_or_create<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        let path = path.as_ref();
        if path.exists() {
            Self::load_from_file(path)
        } else {
            let default_cfg = Self::default();
            default_cfg.save_to_file(path)?;
            Ok(default_cfg)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clips_config_defaults_and_uri() {
        let cfg = ClipsConfig::default();
        assert!(!cfg.enabled);
        assert!(!cfg.auto_record_on_cs2_launch);
        assert!(cfg.encoder_auto);
        assert_eq!(cfg.width, 0);
        assert_eq!(cfg.height, 0);
        assert_eq!(cfg.gsi_host, "127.0.0.1");
        assert_eq!(cfg.gsi_port, 3000);
        assert_eq!(cfg.gsi_uri(), "http://127.0.0.1:3000/gsi");
        assert_eq!(cfg.encoder, HardwareEncoder::Nvenc);
        assert_eq!(cfg.segment_duration_secs, 5);
        assert_eq!(cfg.segment_wrap_count, 6);
        assert_eq!(cfg.pre_kill_secs, 15);
        assert_eq!(cfg.post_kill_delay_secs, 3);
        assert_eq!(cfg.multi_kill_window_secs, 12);
        assert_eq!(cfg.min_kills_per_clip, 1);
        assert!(!cfg.headshot_only);
        assert!(!cfg.one_tap_only);
        assert!(cfg.allowed_weapons.is_empty());
        assert!(cfg.trigger_on_kill);
        assert!(cfg.trigger_on_headshot);
        assert_eq!(cfg.effective_wrap_count(), 8);
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn test_hardware_encoder_serde_names() {
        assert_eq!(
            serde_json::to_string(&HardwareEncoder::Nvenc).unwrap(),
            "\"h264_nvenc\""
        );
        assert_eq!(
            serde_json::to_string(&HardwareEncoder::Amf).unwrap(),
            "\"h264_amf\""
        );
        assert_eq!(
            serde_json::to_string(&HardwareEncoder::Qsv).unwrap(),
            "\"h264_qsv\""
        );
        assert_eq!(HardwareEncoder::from_name("h264_nvenc"), Some(HardwareEncoder::Nvenc));
        assert_eq!(HardwareEncoder::from_name("amf"), Some(HardwareEncoder::Amf));
        assert_eq!(HardwareEncoder::from_name("QSV"), Some(HardwareEncoder::Qsv));
        assert_eq!(HardwareEncoder::from_name("libx264"), None);
        assert_eq!(HardwareEncoder::all().len(), 3);
        assert_eq!(HardwareEncoder::Nvenc.display_name(), "NVIDIA NVENC (h264_nvenc)");
    }

    #[test]
    fn test_clips_config_roundtrip_and_partial_json() {
        let original = ClipsConfig {
            enabled: true,
            auto_record_on_cs2_launch: true,
            encoder_auto: false,
            gsi_port: 3123,
            gsi_endpoint_path: "custom/gsi".to_string(),
            gsi_auth_token: Some("secret-token".to_string()),
            encoder: HardwareEncoder::Qsv,
            width: 0,
            height: 0,
            fps: 120,
            bitrate_kbps: 20000,
            segment_duration_secs: 4,
            segment_wrap_count: 8,
            pre_kill_secs: 20,
            post_kill_delay_secs: 5,
            min_kills_per_clip: 2,
            headshot_only: true,
            one_tap_only: false,
            allowed_weapons: vec!["weapon_ak47".to_string(), "weapon_awp".to_string()],
            ..ClipsConfig::default()
        };
        assert_eq!(original.gsi_uri(), "http://127.0.0.1:3123/custom/gsi");
        assert!(original.effective_headshot_only());
        assert_eq!(original.effective_wrap_count(), 12);
        assert!(original.validate().is_ok());

        let json = serde_json::to_string_pretty(&original).unwrap();
        let restored: ClipsConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, original);

        let partial = r#"{"enabled": true, "encoder": "h264_amf", "gsi_port": 4000, "trigger_on_kill": false, "trigger_on_headshot": true}"#;
        let loaded: ClipsConfig = serde_json::from_str(partial).unwrap();
        assert!(loaded.enabled);
        assert!(!loaded.auto_record_on_cs2_launch);
        assert!(loaded.encoder_auto);
        assert_eq!(loaded.encoder, HardwareEncoder::Amf);
        assert_eq!(loaded.gsi_port, 4000);
        assert_eq!(loaded.fps, ClipsConfig::default().fps);
        assert_eq!(loaded.segment_wrap_count, ClipsConfig::default().segment_wrap_count);
        assert_eq!(loaded.pre_kill_secs, 15);
        assert_eq!(loaded.min_kills_per_clip, 1);
        assert!(loaded.effective_headshot_only());
    }

    #[test]
    fn test_requires_recorder_restart_distinguishes_gsi_vs_video_changes() {
        let base = ClipsConfig::default();
        let mut gsi_only = base.clone();
        gsi_only.min_kills_per_clip = 3;
        gsi_only.headshot_only = true;
        gsi_only.allowed_weapons = vec!["weapon_ak47".to_string()];
        assert!(!base.requires_recorder_restart(&gsi_only));

        let mut video_change = base.clone();
        video_change.encoder = HardwareEncoder::Amf;
        assert!(base.requires_recorder_restart(&video_change));
    }

    #[test]
    fn test_clips_config_validation_rejects_invalid_values() {
        let mut cfg = ClipsConfig::default();
        cfg.gsi_host = "   ".to_string();
        assert!(cfg.validate().is_err());

        cfg = ClipsConfig::default();
        cfg.gsi_port = 0;
        assert!(cfg.validate().is_err());

        cfg = ClipsConfig::default();
        cfg.ffmpeg_path = "".to_string();
        assert!(cfg.validate().is_err());

        cfg = ClipsConfig::default();
        cfg.fps = 10;
        assert!(cfg.validate().is_err());

        cfg = ClipsConfig::default();
        cfg.fps = 300;
        assert!(cfg.validate().is_err());

        cfg = ClipsConfig::default();
        cfg.bitrate_kbps = 100;
        assert!(cfg.validate().is_err());

        cfg = ClipsConfig::default();
        cfg.segment_duration_secs = 0;
        assert!(cfg.validate().is_err());

        cfg = ClipsConfig::default();
        cfg.segment_wrap_count = 1;
        assert!(cfg.validate().is_err());

        cfg = ClipsConfig::default();
        cfg.min_kills_per_clip = 0;
        assert!(cfg.validate().is_err());

        cfg = ClipsConfig::default();
        cfg.min_kills_per_clip = 6;
        assert!(cfg.validate().is_err());

        cfg = ClipsConfig::default();
        cfg.pre_kill_secs = 2;
        assert!(cfg.validate().is_err());

        cfg = ClipsConfig::default();
        cfg.post_kill_delay_secs = 0;
        assert!(cfg.validate().is_err());

        cfg = ClipsConfig::default();
        cfg.multi_kill_window_secs = 90;
        assert!(cfg.validate().is_err());

        cfg = ClipsConfig::default();
        cfg.width = 1921;
        cfg.height = 1080;
        assert!(cfg.validate().is_err());

        cfg = ClipsConfig::default();
        cfg.width = 1920;
        cfg.height = 0;
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn test_clips_config_load_or_create_and_bom() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("clips.json");

        let created = ClipsConfig::load_or_create(&path).unwrap();
        assert!(path.exists());
        assert_eq!(created, ClipsConfig::default());

        std::fs::write(&path, "\u{feff}{\"enabled\":true,\"gsi_port\":3555}").unwrap();
        let loaded = ClipsConfig::load_from_file(&path).unwrap();
        assert!(loaded.enabled);
        assert_eq!(loaded.gsi_port, 3555);
    }
}
