use std::path::Path;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ConfigError {
    #[error("Erro de I/O ao acessar configurações: {0}")]
    Io(#[from] std::io::Error),
    #[error("Falha ao serializar/desserializar configurações: {0}")]
    Serialization(#[from] toml::de::Error),
    #[error("Falha ao processar arquivo JSON de configurações: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    pub auto_backup: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ContentViewMode {
    #[default]
    List,
    Grid,
}

impl ContentViewMode {
    pub fn is_grid(self) -> bool {
        matches!(self, Self::Grid)
    }

    pub fn from_is_grid(is_grid: bool) -> Self {
        if is_grid {
            Self::Grid
        } else {
            Self::List
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub language: String,
    pub start_with_system: bool,
    pub optimize_on_steam_launch: bool,
    pub initial_optimization_done: bool,
    pub minimize_to_tray: bool,
    pub active_preset: Option<String>,
    pub content_view_mode: ContentViewMode,
    pub known_optimizations: Option<Vec<String>>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: "pt_BR".to_string(),
            start_with_system: false,
            optimize_on_steam_launch: false,
            initial_optimization_done: false,
            minimize_to_tray: false,
            active_preset: None,
            content_view_mode: ContentViewMode::List,
            known_optimizations: None,
        }
    }
}

pub mod clips;
pub use clips::*;

pub(crate) fn write_file_atomically(path: &Path, content: &str) -> Result<(), ConfigError> {
    use std::io::Write;

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            std::fs::create_dir_all(parent)?;
        }
    }
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temp_path = path.with_extension(format!("tmp.{}.{}", std::process::id(), id));

    let res = (|| -> Result<(), std::io::Error> {
        {
            let mut file = std::fs::File::create(&temp_path)?;
            file.write_all(content.as_bytes())?;
            file.flush()?;
            file.sync_all()?;
        }
        #[cfg(target_os = "windows")]
        {
            if let Err(_) = std::fs::rename(&temp_path, path) {
                if path.exists() {
                    let _ = std::fs::remove_file(path);
                }
                std::fs::rename(&temp_path, path)?;
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::fs::rename(&temp_path, path)?;
        }
        Ok(())
    })();

    if let Err(e) = res {
        if temp_path.exists() {
            let _ = std::fs::remove_file(&temp_path);
        }
        return Err(e.into());
    }
    Ok(())
}

pub const DEFAULT_CPU_EPP_AC: u32 = 50;

fn default_original_perfepp_ac() -> u32 {
    DEFAULT_CPU_EPP_AC
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CpuEppRollbackSnapshot {
    pub active_scheme_guid: String,
    #[serde(default = "default_original_perfepp_ac")]
    pub original_perfepp_ac: u32,
    pub original_perfepp1_ac: Option<u32>,
    pub applied_at: u64,
    pub pid: Option<u32>,
}

impl Default for CpuEppRollbackSnapshot {
    fn default() -> Self {
        Self {
            active_scheme_guid: String::new(),
            original_perfepp_ac: DEFAULT_CPU_EPP_AC,
            original_perfepp1_ac: None,
            applied_at: 0,
            pid: None,
        }
    }
}

impl CpuEppRollbackSnapshot {
    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        let content = std::fs::read_to_string(path.as_ref())?;
        let trimmed = content.trim_start_matches('\u{feff}').trim();
        if trimmed.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Snapshot de rollback de EPP está vazio",
            )
            .into());
        }
        let snapshot = serde_json::from_str(trimmed)?;
        Ok(snapshot)
    }

    pub fn save_to_file<P: AsRef<Path>>(&self, path: P) -> Result<(), ConfigError> {
        let json = serde_json::to_string_pretty(self)?;
        write_file_atomically(path.as_ref(), &json)
    }

    pub fn save_if_absent<P: AsRef<Path>>(&self, path: P) -> Result<bool, ConfigError> {
        let path = path.as_ref();
        if path.exists() {
            if let Ok(existing) = Self::load_from_file(path) {
                if !existing.active_scheme_guid.trim().is_empty() {
                    return Ok(false);
                }
            }
        }
        self.save_to_file(path)?;
        Ok(true)
    }
}

impl AppSettings {
    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        let content = std::fs::read_to_string(path.as_ref())?;
        let trimmed = content.trim_start_matches('\u{feff}').trim();
        if trimmed.is_empty() {
            let default_settings = Self::default();
            let _ = default_settings.save_to_file(path.as_ref());
            return Ok(default_settings);
        }
        let settings = serde_json::from_str(trimmed)?;
        Ok(settings)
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
            let default_settings = Self::default();
            default_settings.save_to_file(path)?;
            Ok(default_settings)
        }
    }

    pub fn ensure_content_view_mode_migrated<P: AsRef<Path>>(&self, path: P) {
        let path = path.as_ref();
        let Ok(raw) = std::fs::read_to_string(path) else {
            return;
        };
        let trimmed = raw.trim_start_matches('\u{feff}').trim();
        if let Ok(serde_json::Value::Object(map)) =
            serde_json::from_str::<serde_json::Value>(trimmed)
        {
            if !map.contains_key("content_view_mode") {
                let _ = self.save_to_file(path);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomOptimizationConfig {
    pub launch_args: Vec<String>,
    pub empty_standby_list: bool,
    pub cs2_priority: bool,
    pub cs2_affinity: bool,
    pub disable_gpu_acceleration: bool,
    pub apply_dpi_optimization: bool,
    pub disable_memory_compression: bool,
    pub apply_timer_resolution: bool,
    pub apply_mmcss: bool,
    pub disable_hpet: bool,
    pub disable_game_bar: bool,
    pub enable_msi: bool,
    pub disable_power_saving: bool,
    pub apply_render_queue: bool,
    pub optimize_cpu_power: bool,
}

impl Default for CustomOptimizationConfig {
    fn default() -> Self {
        Self {
            launch_args: Vec::new(),
            empty_standby_list: true,
            cs2_priority: false,
            cs2_affinity: true,
            disable_gpu_acceleration: false,
            apply_dpi_optimization: false,
            disable_memory_compression: false,
            apply_timer_resolution: true,
            apply_mmcss: false,
            disable_hpet: false,
            disable_game_bar: false,
            enable_msi: false,
            disable_power_saving: false,
            apply_render_queue: false,
            optimize_cpu_power: false,
        }
    }
}

impl CustomOptimizationConfig {
    pub fn all_disabled() -> Self {
        Self {
            launch_args: Vec::new(),
            empty_standby_list: false,
            cs2_priority: false,
            cs2_affinity: false,
            disable_gpu_acceleration: false,
            apply_dpi_optimization: false,
            disable_memory_compression: false,
            apply_timer_resolution: false,
            apply_mmcss: false,
            disable_hpet: false,
            disable_game_bar: false,
            enable_msi: false,
            disable_power_saving: false,
            apply_render_queue: false,
            optimize_cpu_power: false,
        }
    }

    pub fn default_with_launch_args(args: Vec<String>) -> Self {
        Self {
            launch_args: args,
            ..Default::default()
        }
    }

    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        let content = std::fs::read_to_string(path.as_ref())?;
        let trimmed = content.trim_start_matches('\u{feff}').trim();
        if trimmed.is_empty() {
            let default_config = Self::default();
            let _ = default_config.save_to_file(path.as_ref());
            return Ok(default_config);
        }
        let config = serde_json::from_str(trimmed)?;
        Ok(config)
    }

    pub fn save_to_file<P: AsRef<Path>>(&self, path: P) -> Result<(), ConfigError> {
        let json = serde_json::to_string_pretty(self)?;
        write_file_atomically(path.as_ref(), &json)
    }

    pub fn load_or_create<P: AsRef<Path>>(
        path: P,
        default_args: Vec<String>,
    ) -> Result<Self, ConfigError> {
        let path = path.as_ref();
        if path.exists() {
            Self::load_from_file(path)
        } else {
            let default_config = Self::default_with_launch_args(default_args);
            default_config.save_to_file(path)?;
            Ok(default_config)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_custom_optimization_config_all_disabled() {
        let config = CustomOptimizationConfig::all_disabled();
        assert!(config.launch_args.is_empty());
        assert!(!config.empty_standby_list);
        assert!(!config.cs2_priority);
        assert!(!config.cs2_affinity);
        assert!(!config.disable_gpu_acceleration);
        assert!(!config.apply_dpi_optimization);
        assert!(!config.disable_memory_compression);
        assert!(!config.apply_timer_resolution);
        assert!(!config.apply_mmcss);
        assert!(!config.disable_hpet);
        assert!(!config.disable_game_bar);
        assert!(!config.enable_msi);
        assert!(!config.disable_power_saving);
        assert!(!config.apply_render_queue);
        assert!(!config.optimize_cpu_power);
    }

    #[test]
    fn test_json_roundtrip_integrity() {
        let original = CustomOptimizationConfig {
            launch_args: vec!["-novid".to_string(), "+fps_max 0".to_string()],
            empty_standby_list: true,
            cs2_priority: false,
            cs2_affinity: true,
            disable_gpu_acceleration: false,
            apply_dpi_optimization: true,
            disable_memory_compression: false,
            apply_timer_resolution: true,
            apply_mmcss: false,
            disable_hpet: true,
            disable_game_bar: false,
            enable_msi: true,
            disable_power_saving: true,
            apply_render_queue: false,
            optimize_cpu_power: true,
        };

        let json = serde_json::to_string_pretty(&original)
            .expect("Falha ao serializar CustomOptimizationConfig");
        let deserialized: CustomOptimizationConfig =
            serde_json::from_str(&json).expect("Falha ao desserializar CustomOptimizationConfig");

        assert_eq!(original, deserialized);
    }

    #[test]
    fn test_save_and_load_file() {
        let temp_dir = tempfile::tempdir().expect("Falha ao criar diretório temporário");
        let target_path = temp_dir.path().join("profiles").join("test_preset.json");

        let original = CustomOptimizationConfig {
            launch_args: vec!["-high".to_string(), "-threads 8".to_string()],
            apply_timer_resolution: true,
            disable_hpet: true,
            ..CustomOptimizationConfig::all_disabled()
        };

        original
            .save_to_file(&target_path)
            .expect("Falha ao salvar no arquivo temporário");
        assert!(target_path.exists());

        let loaded = CustomOptimizationConfig::load_from_file(&target_path)
            .expect("Falha ao recarregar arquivo");
        assert_eq!(original, loaded);
    }

    #[test]
    fn test_load_with_bom() {
        let temp_dir = tempfile::tempdir().expect("Falha ao criar diretório temporário");
        let target_path = temp_dir.path().join("bom_config.json");

        let json_with_bom = "\u{feff}{\"launch_args\":[\"-novid\"],\"apply_timer_resolution\":true}";
        std::fs::write(&target_path, json_with_bom).expect("Falha ao escrever JSON com BOM");

        let loaded = CustomOptimizationConfig::load_from_file(&target_path)
            .expect("Falha ao carregar arquivo com BOM");
        assert_eq!(loaded.launch_args, vec!["-novid".to_string()]);
        assert!(loaded.apply_timer_resolution);
    }

    #[test]
    fn test_malformed_json_handling() {
        let temp_dir = tempfile::tempdir().expect("Falha ao criar diretório temporário");
        let target_path = temp_dir.path().join("malformed.json");

        std::fs::write(&target_path, "{ \"broken_json\": [").expect("Falha ao escrever JSON inválido");

        let result = CustomOptimizationConfig::load_from_file(&target_path);
        match result {
            Err(ConfigError::Json(_)) => {}
            other => panic!("Esperava ConfigError::Json, mas obteve: {:?}", other),
        }
    }

    #[test]
    fn test_serde_default_omitted_fields() {
        let partial_json = r#"{"launch_args": ["-tickrate 128"]}"#;
        let loaded: CustomOptimizationConfig =
            serde_json::from_str(partial_json).expect("Falha ao desserializar JSON com campos omitidos");

        assert_eq!(loaded.launch_args, vec!["-tickrate 128".to_string()]);
        let default_config = CustomOptimizationConfig::default();
        assert_eq!(loaded.apply_timer_resolution, default_config.apply_timer_resolution);
        assert_eq!(loaded.cs2_priority, default_config.cs2_priority);
        assert_eq!(loaded.disable_game_bar, default_config.disable_game_bar);
        assert_eq!(loaded.optimize_cpu_power, default_config.optimize_cpu_power);
    }

    #[test]
    fn test_legacy_json_without_optimize_cpu_power_defaults_false() {
        let legacy_json = r#"{
            "launch_args": ["-novid"],
            "empty_standby_list": true,
            "cs2_priority": false,
            "cs2_affinity": true,
            "disable_gpu_acceleration": false,
            "apply_dpi_optimization": true,
            "disable_memory_compression": true,
            "apply_timer_resolution": true,
            "apply_mmcss": true,
            "disable_hpet": false,
            "disable_game_bar": true,
            "enable_msi": true,
            "disable_power_saving": true,
            "apply_render_queue": true
        }"#;

        let loaded: CustomOptimizationConfig = serde_json::from_str(legacy_json)
            .expect("Falha ao desserializar JSON legado sem optimize_cpu_power");

        assert!(!loaded.optimize_cpu_power);
        assert!(loaded.apply_render_queue);
        assert!(loaded.disable_power_saving);
    }

    #[test]
    fn test_app_settings_default() {
        let settings = AppSettings::default();
        assert_eq!(settings.language, "pt_BR");
        assert!(!settings.start_with_system);
        assert!(!settings.optimize_on_steam_launch);
        assert!(!settings.initial_optimization_done);
        assert!(!settings.minimize_to_tray);
        assert!(settings.active_preset.is_none());
        assert_eq!(settings.content_view_mode, ContentViewMode::List);
        assert!(!settings.content_view_mode.is_grid());
    }

    #[test]
    fn test_app_settings_roundtrip() {
        let original = AppSettings {
            language: "en_US".to_string(),
            start_with_system: true,
            optimize_on_steam_launch: true,
            initial_optimization_done: true,
            minimize_to_tray: true,
            active_preset: Some("AutoDetect".to_string()),
            content_view_mode: ContentViewMode::Grid,
            known_optimizations: Some(vec![
                "empty_standby_list".to_string(),
                "optimize_cpu_power".to_string(),
            ]),
        };

        let json = serde_json::to_string_pretty(&original).expect("Falha ao serializar AppSettings");
        let deserialized: AppSettings =
            serde_json::from_str(&json).expect("Falha ao desserializar AppSettings");
        assert_eq!(original, deserialized);
    }

    #[test]
    fn test_app_settings_backwards_compatible_with_missing_initial_optimization() {
        let json_legacy = r#"{
            "language": "pt_BR",
            "start_with_system": true,
            "optimize_on_steam_launch": false
        }"#;
        let settings: AppSettings = serde_json::from_str(json_legacy).expect("Falha ao desserializar");
        assert_eq!(settings.language, "pt_BR");
        assert!(settings.start_with_system);
        assert!(!settings.optimize_on_steam_launch);
        assert!(!settings.initial_optimization_done);
        assert!(!settings.minimize_to_tray);
        assert!(settings.active_preset.is_none());
        assert_eq!(settings.content_view_mode, ContentViewMode::List);
    }

    #[test]
    fn test_app_settings_backwards_compatible_with_missing_minimize_to_tray() {
        let json_legacy = r#"{
            "language": "pt_BR",
            "start_with_system": true,
            "optimize_on_steam_launch": false,
            "initial_optimization_done": true
        }"#;
        let settings: AppSettings = serde_json::from_str(json_legacy).expect("Falha ao desserializar");
        assert_eq!(settings.language, "pt_BR");
        assert!(settings.start_with_system);
        assert!(!settings.optimize_on_steam_launch);
        assert!(settings.initial_optimization_done);
        assert!(!settings.minimize_to_tray);
        assert!(settings.active_preset.is_none());
        assert_eq!(settings.content_view_mode, ContentViewMode::List);
    }

    #[test]
    fn test_app_settings_backwards_compatible_with_missing_content_view_mode() {
        let json_legacy = r#"{
            "language": "en_US",
            "start_with_system": false,
            "optimize_on_steam_launch": true,
            "initial_optimization_done": true,
            "minimize_to_tray": true,
            "active_preset": "AutoDetect"
        }"#;
        let settings: AppSettings = serde_json::from_str(json_legacy).expect("Falha ao desserializar");
        assert_eq!(settings.active_preset.as_deref(), Some("AutoDetect"));
        assert_eq!(settings.content_view_mode, ContentViewMode::List);
        assert!(settings.known_optimizations.is_none());
    }

    #[test]
    fn test_app_settings_backwards_compatible_with_missing_known_optimizations() {
        let json_legacy = r#"{
            "language": "en_US",
            "start_with_system": true,
            "optimize_on_steam_launch": false,
            "initial_optimization_done": true,
            "minimize_to_tray": false,
            "active_preset": "AutoDetect",
            "content_view_mode": "grid"
        }"#;
        let settings: AppSettings = serde_json::from_str(json_legacy).expect("Falha ao desserializar");
        assert_eq!(settings.language, "en_US");
        assert!(settings.start_with_system);
        assert!(!settings.optimize_on_steam_launch);
        assert!(settings.initial_optimization_done);
        assert_eq!(settings.active_preset.as_deref(), Some("AutoDetect"));
        assert_eq!(settings.content_view_mode, ContentViewMode::Grid);
        assert!(settings.known_optimizations.is_none());
    }

    #[test]
    fn test_content_view_mode_helpers_and_serialization() {
        assert_eq!(ContentViewMode::from_is_grid(false), ContentViewMode::List);
        assert_eq!(ContentViewMode::from_is_grid(true), ContentViewMode::Grid);
        assert!(!ContentViewMode::List.is_grid());
        assert!(ContentViewMode::Grid.is_grid());

        assert_eq!(serde_json::to_string(&ContentViewMode::List).unwrap(), "\"list\"");
        assert_eq!(serde_json::to_string(&ContentViewMode::Grid).unwrap(), "\"grid\"");
        assert_eq!(
            serde_json::from_str::<ContentViewMode>("\"list\"").unwrap(),
            ContentViewMode::List
        );
        assert_eq!(
            serde_json::from_str::<ContentViewMode>("\"grid\"").unwrap(),
            ContentViewMode::Grid
        );

        let temp_dir = tempfile::tempdir().expect("Falha ao criar tempdir");
        let invalid_path = temp_dir.path().join("invalid_view_mode.json");
        std::fs::write(&invalid_path, r#"{"content_view_mode": "invalid"}"#).unwrap();
        assert!(matches!(
            AppSettings::load_from_file(&invalid_path),
            Err(ConfigError::Json(_))
        ));
    }

    #[test]
    fn test_app_settings_save_and_load_file() {
        let temp_dir = tempfile::tempdir().expect("Falha ao criar tempdir");
        let path = temp_dir.path().join("config").join("settings.json");

        let settings = AppSettings {
            language: "ru".to_string(),
            start_with_system: false,
            optimize_on_steam_launch: true,
            initial_optimization_done: true,
            minimize_to_tray: false,
            active_preset: Some("custom_optimization".to_string()),
            content_view_mode: ContentViewMode::Grid,
            known_optimizations: Some(vec!["optimize_cpu_power".to_string()]),
        };

        settings.save_to_file(&path).expect("Falha ao salvar settings.json");
        assert!(path.exists());
        let raw = std::fs::read_to_string(&path).expect("Falha ao ler settings.json");
        assert!(raw.contains("\"content_view_mode\": \"grid\""));

        let loaded = AppSettings::load_from_file(&path).expect("Falha ao carregar settings.json");
        assert_eq!(settings, loaded);
    }

    #[test]
    fn test_app_settings_load_or_create() {
        let temp_dir = tempfile::tempdir().expect("Falha ao criar tempdir");
        let path = temp_dir.path().join("config").join("new_settings.json");

        assert!(!path.exists());
        let created = AppSettings::load_or_create(&path).expect("Falha no load_or_create");
        assert!(path.exists());
        assert_eq!(created, AppSettings::default());
    }

    #[test]
    fn test_app_settings_ensure_content_view_mode_migrated() {
        let temp_dir = tempfile::tempdir().expect("Falha ao criar tempdir");
        let legacy_path = temp_dir.path().join("legacy_settings.json");

        std::fs::write(
            &legacy_path,
            "{\n  \"language\": \"en_US\",\n  \"start_with_system\": true,\n  \"optimize_on_steam_launch\": false,\n  \"initial_optimization_done\": true,\n  \"minimize_to_tray\": true,\n  \"active_preset\": \"AutoDetect\"\n}",
        )
        .unwrap();

        let loaded = AppSettings::load_or_create(&legacy_path).expect("Falha ao carregar legado");
        assert_eq!(loaded.content_view_mode, ContentViewMode::List);

        loaded.ensure_content_view_mode_migrated(&legacy_path);
        let raw = std::fs::read_to_string(&legacy_path).expect("Falha ao ler legado migrado");
        assert!(raw.contains("\"content_view_mode\": \"list\""));

        let reloaded = AppSettings::load_from_file(&legacy_path).expect("Falha ao recarregar migrado");
        assert_eq!(reloaded.language, "en_US");
        assert!(reloaded.start_with_system);
        assert!(reloaded.minimize_to_tray);
        assert_eq!(reloaded.active_preset.as_deref(), Some("AutoDetect"));
        assert_eq!(reloaded.content_view_mode, ContentViewMode::List);

        // Idempotência quando content_view_mode já existe (não sobrescreve "grid")
        let grid_path = temp_dir.path().join("grid_settings.json");
        let grid_raw = "{\n  \"language\": \"pt_BR\",\n  \"content_view_mode\": \"grid\"\n}";
        std::fs::write(&grid_path, grid_raw).unwrap();
        let default_settings = AppSettings::default();
        default_settings.ensure_content_view_mode_migrated(&grid_path);
        assert_eq!(
            std::fs::read_to_string(&grid_path).unwrap(),
            grid_raw
        );
    }

    #[test]
    fn test_concurrent_save_and_load_atomic() {
        use std::sync::Arc;
        use std::thread;

        let temp_dir = tempfile::tempdir().expect("Falha ao criar tempdir");
        let path = Arc::new(temp_dir.path().join("concurrent_settings.json"));

        let initial = AppSettings::default();
        initial.save_to_file(&*path).expect("Falha ao salvar inicial");

        let mut handles = Vec::new();
        for tid in 0..6 {
            let p = path.clone();
            handles.push(thread::spawn(move || {
                for i in 0..20 {
                    if tid % 2 == 0 {
                        let mut s = AppSettings::default();
                        s.minimize_to_tray = (i % 2) == 0;
                        s.language = format!("lang_{}_{}", tid, i);
                        let _ = s.save_to_file(&*p);
                    } else {
                        if let Ok(loaded) = AppSettings::load_from_file(&*p) {
                            assert!(!loaded.language.is_empty());
                        }
                    }
                }
            }));
        }

        for h in handles {
            h.join().expect("Thread concorrente falhou");
        }

        let final_loaded = AppSettings::load_from_file(&*path).expect("Arquivo final deve ser válido");
        assert!(!final_loaded.language.is_empty());
    }

    #[test]
    fn test_cpu_epp_rollback_snapshot_roundtrip_and_defaults() {
        let temp_dir = tempfile::tempdir().expect("Falha ao criar tempdir");
        let path = temp_dir.path().join("cpu_epp_rollback.json");

        let snap = CpuEppRollbackSnapshot {
            active_scheme_guid: "381b4222-f694-41f0-9685-ff5bb260df2e".to_string(),
            original_perfepp_ac: 50,
            original_perfepp1_ac: Some(33),
            applied_at: 1_765_000_000,
            pid: Some(4242),
        };
        assert!(snap.save_if_absent(&path).unwrap());

        let loaded = CpuEppRollbackSnapshot::load_from_file(&path).unwrap();
        assert_eq!(loaded, snap);

        let partial_path = temp_dir.path().join("partial_epp.json");
        std::fs::write(
            &partial_path,
            r#"{"active_scheme_guid": "381b4222-f694-41f0-9685-ff5bb260df2e"}"#,
        )
        .unwrap();
        let partial = CpuEppRollbackSnapshot::load_from_file(&partial_path).unwrap();
        assert_eq!(partial.original_perfepp_ac, DEFAULT_CPU_EPP_AC);
        assert_eq!(partial.original_perfepp1_ac, None);
        assert_eq!(partial.applied_at, 0);
        assert_eq!(partial.pid, None);
    }

    #[test]
    fn test_cpu_epp_rollback_snapshot_save_if_absent_idempotent_and_rejects_empty() {
        let temp_dir = tempfile::tempdir().expect("Falha ao criar tempdir");
        let path = temp_dir.path().join("cpu_epp_rollback.json");

        let original = CpuEppRollbackSnapshot {
            active_scheme_guid: "381b4222-f694-41f0-9685-ff5bb260df2e".to_string(),
            original_perfepp_ac: 65,
            original_perfepp1_ac: Some(33),
            applied_at: 100,
            pid: Some(1234),
        };
        assert!(original.save_if_absent(&path).unwrap());

        let overwrite_attempt = CpuEppRollbackSnapshot {
            active_scheme_guid: "381b4222-f694-41f0-9685-ff5bb260df2e".to_string(),
            original_perfepp_ac: 0,
            original_perfepp1_ac: Some(0),
            applied_at: 200,
            pid: Some(5678),
        };
        assert!(!overwrite_attempt.save_if_absent(&path).unwrap());

        let loaded = CpuEppRollbackSnapshot::load_from_file(&path).unwrap();
        assert_eq!(loaded, original);

        let empty_path = temp_dir.path().join("empty_epp.json");
        std::fs::write(&empty_path, "   \n").unwrap();
        assert!(matches!(
            CpuEppRollbackSnapshot::load_from_file(&empty_path),
            Err(ConfigError::Io(_))
        ));

        let malformed_path = temp_dir.path().join("malformed_epp.json");
        std::fs::write(&malformed_path, "{ invalid").unwrap();
        assert!(matches!(
            CpuEppRollbackSnapshot::load_from_file(&malformed_path),
            Err(ConfigError::Json(_))
        ));
    }
}
