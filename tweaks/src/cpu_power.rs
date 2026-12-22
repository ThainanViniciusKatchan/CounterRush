use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub use config::{CpuEppRollbackSnapshot, DEFAULT_CPU_EPP_AC};
use serde::{Deserialize, Serialize};
use windows_api::{
    get_active_power_scheme, read_ac_default_index, read_ac_value_index, read_dc_value_index,
    set_active_power_scheme, write_ac_value_index, Guid, WindowsApiError, GUID_IDLEDEMOTE,
    GUID_IDLEPROMOTE, GUID_PERFEPP, GUID_PERFEPP1, GUID_SUB_PROCESSOR,
};

use crate::{Tweak, TweakError, TweakStatus};

pub const SUB_PROCESSOR_GUID: &str = "54533251-82be-4824-96c1-47b60b740d00";
pub const PERFEPP_GUID: &str = "36687f9e-e3a5-4dbf-b1dc-15eb381c6863";
pub const PERFEPP1_GUID: &str = "36687f9e-e3a5-4dbf-b1dc-15eb381c6864";
pub const IDLEPROMOTE_GUID: &str = "7b224883-b3cc-4d79-819f-8374152cbe7c";
pub const IDLEDEMOTE_GUID: &str = "4b92d758-5a24-4851-a470-815d78aee119";

pub const TARGET_PERFEPP_AC: u32 = 0;
pub const TARGET_PERFEPP1_AC: u32 = 0;

pub const DEFAULT_PERFEPP_AC: u32 = DEFAULT_CPU_EPP_AC;
pub const DEFAULT_PERFEPP1_AC: u32 = 50;
pub const DEFAULT_IDLEPROMOTE_AC: u32 = 60;
pub const DEFAULT_IDLEDEMOTE_AC: u32 = 40;

static CPU_EPP_OPERATION_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuPowerStatus {
    pub active_scheme_guid: String,
    pub perf_epp_ac: Option<u32>,
    pub perf_epp_dc: Option<u32>,
    pub perf_epp1_ac: Option<u32>,
    pub perf_epp1_dc: Option<u32>,
    pub idle_promote_ac: Option<u32>,
    pub idle_promote_dc: Option<u32>,
    pub idle_demote_ac: Option<u32>,
    pub idle_demote_dc: Option<u32>,
}

impl CpuPowerStatus {
    pub fn is_perf_epp1_supported(&self) -> bool {
        self.perf_epp1_ac.is_some()
    }

    pub fn is_epp_optimized(&self) -> bool {
        self.perf_epp_ac == Some(TARGET_PERFEPP_AC)
            && self.perf_epp1_ac.map_or(true, |v| v == TARGET_PERFEPP1_AC)
    }

    pub fn has_legacy_idle_lock(&self) -> bool {
        self.idle_promote_ac == Some(100) || self.idle_demote_ac == Some(100)
    }

    pub fn is_all_optimized(&self) -> bool {
        self.is_epp_optimized()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CpuEppRecoveryOutcome {
    NothingToRecover {
        legacy_cleaned: bool,
    },
    KeptActiveGameRunning {
        pid: Option<u32>,
        legacy_cleaned: bool,
    },
    RecoveredOnStartup {
        scheme_guid: String,
        restored_perfepp_ac: u32,
        restored_perfepp1_ac: Option<u32>,
        legacy_cleaned: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
struct LegacyCpuPowerSnapshot {
    scheme_guid: String,
    perf_epp_ac: Option<u32>,
    perf_epp1_ac: Option<u32>,
    idle_promote_ac: Option<u32>,
    idle_demote_ac: Option<u32>,
}

pub trait PowerBackend {
    fn get_active_scheme(&self) -> Result<Guid, WindowsApiError>;
    fn read_ac_value(
        &self,
        scheme: &Guid,
        subgroup: &Guid,
        setting: &Guid,
    ) -> Result<Option<u32>, WindowsApiError>;
    fn read_dc_value(
        &self,
        scheme: &Guid,
        subgroup: &Guid,
        setting: &Guid,
    ) -> Result<Option<u32>, WindowsApiError>;
    fn write_ac_value(
        &self,
        scheme: &Guid,
        subgroup: &Guid,
        setting: &Guid,
        value: u32,
    ) -> Result<(), WindowsApiError>;
    fn set_active_scheme(&self, scheme: &Guid) -> Result<(), WindowsApiError>;
    fn read_ac_default(
        &self,
        scheme: &Guid,
        subgroup: &Guid,
        setting: &Guid,
    ) -> Result<Option<u32>, WindowsApiError>;
}

pub struct Win32PowerBackend;

impl PowerBackend for Win32PowerBackend {
    fn get_active_scheme(&self) -> Result<Guid, WindowsApiError> {
        get_active_power_scheme()
    }

    fn read_ac_value(
        &self,
        scheme: &Guid,
        subgroup: &Guid,
        setting: &Guid,
    ) -> Result<Option<u32>, WindowsApiError> {
        read_ac_value_index(scheme, subgroup, setting)
    }

    fn read_dc_value(
        &self,
        scheme: &Guid,
        subgroup: &Guid,
        setting: &Guid,
    ) -> Result<Option<u32>, WindowsApiError> {
        read_dc_value_index(scheme, subgroup, setting)
    }

    fn write_ac_value(
        &self,
        scheme: &Guid,
        subgroup: &Guid,
        setting: &Guid,
        value: u32,
    ) -> Result<(), WindowsApiError> {
        write_ac_value_index(scheme, subgroup, setting, value)
    }

    fn set_active_scheme(&self, scheme: &Guid) -> Result<(), WindowsApiError> {
        set_active_power_scheme(scheme)
    }

    fn read_ac_default(
        &self,
        scheme: &Guid,
        subgroup: &Guid,
        setting: &Guid,
    ) -> Result<Option<u32>, WindowsApiError> {
        read_ac_default_index(scheme, subgroup, setting)
    }
}

fn resolve_config_subpath(segments: &[&str]) -> PathBuf {
    let append_segments = |mut base: PathBuf| -> PathBuf {
        for seg in segments {
            base.push(seg);
        }
        base
    };

    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));

    if let Some(ref dir) = exe_dir {
        let exe_config = dir.join("config");
        if exe_config.is_dir() {
            return append_segments(exe_config);
        }
    }

    if Path::new("Cargo.toml").is_file() {
        return append_segments(PathBuf::from("config"));
    }

    if let Some(ref dir) = exe_dir {
        return append_segments(dir.join("config"));
    }

    append_segments(PathBuf::from("config"))
}

pub fn default_cpu_epp_rollback_path() -> PathBuf {
    resolve_config_subpath(&["cpu_epp_rollback.json"])
}

pub fn legacy_cpu_power_snapshot_path() -> PathBuf {
    resolve_config_subpath(&["backups", "cpu_power_snapshot.json"])
}

pub fn default_cpu_power_snapshot_path() -> PathBuf {
    default_cpu_epp_rollback_path()
}

fn map_config_err(err: config::ConfigError) -> TweakError {
    match err {
        config::ConfigError::Io(io_err) => TweakError::WindowsApi(WindowsApiError::Io(io_err)),
        other => TweakError::ValidationFailed(format!("Erro de snapshot EPP: {other}")),
    }
}

fn load_valid_rollback_snapshot(path: &Path) -> Option<CpuEppRollbackSnapshot> {
    let snapshot = CpuEppRollbackSnapshot::load_from_file(path).ok()?;
    Guid::parse_str(&snapshot.active_scheme_guid)?;
    Some(snapshot)
}

fn load_valid_legacy_snapshot(path: &Path) -> Option<LegacyCpuPowerSnapshot> {
    let raw = std::fs::read_to_string(path).ok()?;
    let trimmed = raw.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return None;
    }
    let snapshot: LegacyCpuPowerSnapshot = serde_json::from_str(trimmed).ok()?;
    Guid::parse_str(&snapshot.scheme_guid)?;
    Some(snapshot)
}

pub fn has_pending_cpu_epp_rollback_at(rollback_path: &Path) -> bool {
    load_valid_rollback_snapshot(rollback_path).is_some()
}

pub fn has_pending_cpu_epp_rollback() -> bool {
    has_pending_cpu_epp_rollback_at(&default_cpu_epp_rollback_path())
}

fn is_unsupported_setting_error(err: &WindowsApiError) -> bool {
    match err {
        WindowsApiError::RegistryNotFound(_) => true,
        WindowsApiError::ExecutionFailed(msg) => {
            let lower = msg.to_lowercase();
            lower.contains("win32 error 50")
                || lower.contains("win32 error 87")
                || lower.contains("win32 error 1168")
                || lower.contains("not supported")
                || lower.contains("não suportad")
                || lower.contains("unsupported")
        }
        _ => false,
    }
}

fn read_optional_ac_value(
    backend: &dyn PowerBackend,
    scheme: &Guid,
    setting: &Guid,
) -> Result<Option<u32>, TweakError> {
    match backend.read_ac_value(scheme, &GUID_SUB_PROCESSOR, setting) {
        Ok(val) => Ok(val),
        Err(WindowsApiError::AccessDenied) => {
            Err(TweakError::WindowsApi(WindowsApiError::AccessDenied))
        }
        Err(err) if is_unsupported_setting_error(&err) => Ok(None),
        Err(err) => Err(TweakError::WindowsApi(err)),
    }
}

fn read_optional_dc_value(
    backend: &dyn PowerBackend,
    scheme: &Guid,
    setting: &Guid,
) -> Result<Option<u32>, TweakError> {
    match backend.read_dc_value(scheme, &GUID_SUB_PROCESSOR, setting) {
        Ok(val) => Ok(val),
        Err(WindowsApiError::AccessDenied) => {
            Err(TweakError::WindowsApi(WindowsApiError::AccessDenied))
        }
        Err(err) if is_unsupported_setting_error(&err) => Ok(None),
        Err(err) => Err(TweakError::WindowsApi(err)),
    }
}

fn read_status_for_scheme(
    backend: &dyn PowerBackend,
    scheme: &Guid,
) -> Result<CpuPowerStatus, TweakError> {
    let perf_epp_ac = backend.read_ac_value(scheme, &GUID_SUB_PROCESSOR, &GUID_PERFEPP)?;
    let perf_epp_dc = backend.read_dc_value(scheme, &GUID_SUB_PROCESSOR, &GUID_PERFEPP)?;
    let perf_epp1_ac = read_optional_ac_value(backend, scheme, &GUID_PERFEPP1)?;
    let perf_epp1_dc = read_optional_dc_value(backend, scheme, &GUID_PERFEPP1)?;
    let idle_promote_ac = read_optional_ac_value(backend, scheme, &GUID_IDLEPROMOTE)?;
    let idle_promote_dc = read_optional_dc_value(backend, scheme, &GUID_IDLEPROMOTE)?;
    let idle_demote_ac = read_optional_ac_value(backend, scheme, &GUID_IDLEDEMOTE)?;
    let idle_demote_dc = read_optional_dc_value(backend, scheme, &GUID_IDLEDEMOTE)?;

    Ok(CpuPowerStatus {
        active_scheme_guid: scheme.to_string(),
        perf_epp_ac,
        perf_epp_dc,
        perf_epp1_ac,
        perf_epp1_dc,
        idle_promote_ac,
        idle_promote_dc,
        idle_demote_ac,
        idle_demote_dc,
    })
}

pub fn get_cpu_power_status_with_backend(
    backend: &dyn PowerBackend,
) -> Result<CpuPowerStatus, TweakError> {
    let scheme = backend.get_active_scheme()?;
    read_status_for_scheme(backend, &scheme)
}

fn write_ac_setting(
    backend: &dyn PowerBackend,
    scheme: &Guid,
    setting: &Guid,
    value: u32,
    tolerant: bool,
) -> Result<(), TweakError> {
    match backend.write_ac_value(scheme, &GUID_SUB_PROCESSOR, setting, value) {
        Ok(()) => Ok(()),
        Err(WindowsApiError::AccessDenied) => Err(TweakError::WindowsApi(WindowsApiError::AccessDenied)),
        Err(err) if tolerant && is_unsupported_setting_error(&err) => Ok(()),
        Err(err) => Err(TweakError::WindowsApi(err)),
    }
}

fn revert_partial_writes(
    backend: &dyn PowerBackend,
    scheme: &Guid,
    applied: &[(Guid, u32)],
    rollback_path: &Path,
    created_snapshot: bool,
) {
    for (setting, orig) in applied.iter().rev() {
        let _ = backend.write_ac_value(scheme, &GUID_SUB_PROCESSOR, setting, *orig);
    }
    if !applied.is_empty() {
        let _ = backend.set_active_scheme(scheme);
    }
    if created_snapshot {
        let _ = std::fs::remove_file(rollback_path);
    }
}

fn current_unix_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn apply_cpu_epp_session_locked(
    backend: &dyn PowerBackend,
    rollback_path: &Path,
    pid: Option<u32>,
) -> Result<(), TweakError> {
    let current = get_cpu_power_status_with_backend(backend)?;
    let scheme = Guid::parse_str(&current.active_scheme_guid).ok_or_else(|| {
        TweakError::ValidationFailed(format!(
            "GUID do esquema de energia ativo inválido: {}",
            current.active_scheme_guid
        ))
    })?;

    // Regra de ouro: se já houver snapshot pendente em disco, nunca sobrescrever com os valores atuais.
    let mut created_snapshot = false;
    if load_valid_rollback_snapshot(rollback_path).is_none() {
        let original_perfepp_ac = match current.perf_epp_ac {
            Some(v) => v,
            None => backend
                .read_ac_default(&scheme, &GUID_SUB_PROCESSOR, &GUID_PERFEPP)?
                .unwrap_or(DEFAULT_PERFEPP_AC),
        };
        let snapshot = CpuEppRollbackSnapshot {
            active_scheme_guid: current.active_scheme_guid.clone(),
            original_perfepp_ac,
            original_perfepp1_ac: current.perf_epp1_ac,
            applied_at: current_unix_timestamp(),
            pid,
        };
        snapshot
            .save_to_file(rollback_path)
            .map_err(map_config_err)?;
        created_snapshot = true;
    }

    let mut applied_originals: Vec<(Guid, u32)> = Vec::with_capacity(2);

    if let Err(err) =
        backend.write_ac_value(&scheme, &GUID_SUB_PROCESSOR, &GUID_PERFEPP, TARGET_PERFEPP_AC)
    {
        revert_partial_writes(backend, &scheme, &applied_originals, rollback_path, created_snapshot);
        return Err(TweakError::WindowsApi(err));
    }
    if let Some(orig) = current.perf_epp_ac {
        applied_originals.push((GUID_PERFEPP, orig));
    }

    if let Some(orig_epp1) = current.perf_epp1_ac {
        match backend.write_ac_value(
            &scheme,
            &GUID_SUB_PROCESSOR,
            &GUID_PERFEPP1,
            TARGET_PERFEPP1_AC,
        ) {
            Ok(()) => applied_originals.push((GUID_PERFEPP1, orig_epp1)),
            Err(WindowsApiError::AccessDenied) => {
                revert_partial_writes(
                    backend,
                    &scheme,
                    &applied_originals,
                    rollback_path,
                    created_snapshot,
                );
                return Err(TweakError::WindowsApi(WindowsApiError::AccessDenied));
            }
            Err(err) if is_unsupported_setting_error(&err) => {}
            Err(err) => {
                revert_partial_writes(
                    backend,
                    &scheme,
                    &applied_originals,
                    rollback_path,
                    created_snapshot,
                );
                return Err(TweakError::WindowsApi(err));
            }
        }
    }

    if let Err(err) = backend.set_active_scheme(&scheme) {
        revert_partial_writes(backend, &scheme, &applied_originals, rollback_path, created_snapshot);
        return Err(TweakError::WindowsApi(err));
    }

    Ok(())
}

fn rollback_cpu_epp_session_locked(
    backend: &dyn PowerBackend,
    rollback_path: &Path,
) -> Result<Option<CpuEppRollbackSnapshot>, TweakError> {
    let Some(snapshot) = load_valid_rollback_snapshot(rollback_path) else {
        return Ok(None);
    };

    let snapshot_scheme = Guid::parse_str(&snapshot.active_scheme_guid).ok_or_else(|| {
        TweakError::ValidationFailed(format!(
            "GUID de snapshot inválido: {}",
            snapshot.active_scheme_guid
        ))
    })?;

    write_ac_setting(
        backend,
        &snapshot_scheme,
        &GUID_PERFEPP,
        snapshot.original_perfepp_ac,
        false,
    )?;

    if let Some(orig_epp1) = snapshot.original_perfepp1_ac {
        write_ac_setting(backend, &snapshot_scheme, &GUID_PERFEPP1, orig_epp1, true)?;
    }

    let active_scheme = backend.get_active_scheme()?;
    backend.set_active_scheme(&active_scheme)?;

    if rollback_path.exists() {
        std::fs::remove_file(rollback_path)
            .map_err(|e| TweakError::WindowsApi(WindowsApiError::Io(e)))?;
    }

    Ok(Some(snapshot))
}

fn restore_setting_to_default(
    backend: &dyn PowerBackend,
    scheme: &Guid,
    setting: &Guid,
    fallback: u32,
    tolerant: bool,
) -> Result<(), TweakError> {
    let default_val = match backend.read_ac_default(scheme, &GUID_SUB_PROCESSOR, setting) {
        Ok(val) => val.unwrap_or(fallback),
        Err(WindowsApiError::AccessDenied) => {
            return Err(TweakError::WindowsApi(WindowsApiError::AccessDenied));
        }
        Err(err) if tolerant && is_unsupported_setting_error(&err) => return Ok(()),
        Err(err) => return Err(TweakError::WindowsApi(err)),
    };
    write_ac_setting(backend, scheme, setting, default_val, tolerant)
}

fn cleanup_legacy_cpu_power_locked(
    backend: &dyn PowerBackend,
    legacy_snapshot_path: &Path,
    restore_epp_too: bool,
) -> Result<bool, TweakError> {
    let mut cleaned = false;
    let mut need_reactivate = false;

    if let Some(legacy) = load_valid_legacy_snapshot(legacy_snapshot_path) {
        if let Some(legacy_scheme) = Guid::parse_str(&legacy.scheme_guid) {
            if let Some(promote) = legacy.idle_promote_ac {
                write_ac_setting(backend, &legacy_scheme, &GUID_IDLEPROMOTE, promote, true)?;
            } else {
                restore_setting_to_default(
                    backend,
                    &legacy_scheme,
                    &GUID_IDLEPROMOTE,
                    DEFAULT_IDLEPROMOTE_AC,
                    true,
                )?;
            }

            if let Some(demote) = legacy.idle_demote_ac {
                write_ac_setting(backend, &legacy_scheme, &GUID_IDLEDEMOTE, demote, true)?;
            } else {
                restore_setting_to_default(
                    backend,
                    &legacy_scheme,
                    &GUID_IDLEDEMOTE,
                    DEFAULT_IDLEDEMOTE_AC,
                    true,
                )?;
            }

            if restore_epp_too {
                if let Some(epp) = legacy.perf_epp_ac {
                    write_ac_setting(backend, &legacy_scheme, &GUID_PERFEPP, epp, true)?;
                }
                if let Some(epp1) = legacy.perf_epp1_ac {
                    write_ac_setting(backend, &legacy_scheme, &GUID_PERFEPP1, epp1, true)?;
                }
            }
            need_reactivate = true;
        }
        if legacy_snapshot_path.exists() {
            std::fs::remove_file(legacy_snapshot_path)
                .map_err(|e| TweakError::WindowsApi(WindowsApiError::Io(e)))?;
        }
        cleaned = true;
    }

    let active_scheme = backend.get_active_scheme()?;
    let active_status = read_status_for_scheme(backend, &active_scheme)?;
    if active_status.has_legacy_idle_lock() {
        if active_status.idle_promote_ac == Some(100) {
            restore_setting_to_default(
                backend,
                &active_scheme,
                &GUID_IDLEPROMOTE,
                DEFAULT_IDLEPROMOTE_AC,
                true,
            )?;
        }
        if active_status.idle_demote_ac == Some(100) {
            restore_setting_to_default(
                backend,
                &active_scheme,
                &GUID_IDLEDEMOTE,
                DEFAULT_IDLEDEMOTE_AC,
                true,
            )?;
        }
        need_reactivate = true;
        cleaned = true;
    }

    if need_reactivate {
        backend.set_active_scheme(&active_scheme)?;
    }

    Ok(cleaned)
}

pub fn apply_cpu_epp_session_with_backend(
    backend: &dyn PowerBackend,
    rollback_path: &Path,
    pid: Option<u32>,
) -> Result<(), TweakError> {
    let _guard = CPU_EPP_OPERATION_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    apply_cpu_epp_session_locked(backend, rollback_path, pid)
}

pub fn rollback_cpu_epp_session_with_backend(
    backend: &dyn PowerBackend,
    rollback_path: &Path,
) -> Result<bool, TweakError> {
    let _guard = CPU_EPP_OPERATION_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    Ok(rollback_cpu_epp_session_locked(backend, rollback_path)?.is_some())
}

pub fn cleanup_legacy_cpu_power_with_backend(
    backend: &dyn PowerBackend,
    legacy_snapshot_path: &Path,
    restore_epp_too: bool,
) -> Result<bool, TweakError> {
    let _guard = CPU_EPP_OPERATION_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    cleanup_legacy_cpu_power_locked(backend, legacy_snapshot_path, restore_epp_too)
}

pub fn recover_cpu_epp_on_startup_with_backend(
    backend: &dyn PowerBackend,
    rollback_path: &Path,
    legacy_snapshot_path: &Path,
    cs2_running: bool,
) -> Result<CpuEppRecoveryOutcome, TweakError> {
    let _guard = CPU_EPP_OPERATION_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    let legacy_cleaned =
        cleanup_legacy_cpu_power_locked(backend, legacy_snapshot_path, !cs2_running)?;

    let Some(pending) = load_valid_rollback_snapshot(rollback_path) else {
        return Ok(CpuEppRecoveryOutcome::NothingToRecover { legacy_cleaned });
    };

    if cs2_running {
        return Ok(CpuEppRecoveryOutcome::KeptActiveGameRunning {
            pid: pending.pid,
            legacy_cleaned,
        });
    }

    let restored = rollback_cpu_epp_session_locked(backend, rollback_path)?
        .unwrap_or(pending);

    Ok(CpuEppRecoveryOutcome::RecoveredOnStartup {
        scheme_guid: restored.active_scheme_guid,
        restored_perfepp_ac: restored.original_perfepp_ac,
        restored_perfepp1_ac: restored.original_perfepp1_ac,
        legacy_cleaned,
    })
}

pub fn reset_cpu_power_to_defaults_with_backend(
    backend: &dyn PowerBackend,
    rollback_path: &Path,
    legacy_snapshot_path: &Path,
) -> Result<bool, TweakError> {
    let _guard = CPU_EPP_OPERATION_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    let rolled_back = rollback_cpu_epp_session_locked(backend, rollback_path)?.is_some();
    let legacy_cleaned = cleanup_legacy_cpu_power_locked(backend, legacy_snapshot_path, true)?;

    let active_scheme = backend.get_active_scheme()?;
    let active_status = read_status_for_scheme(backend, &active_scheme)?;
    let mut reset_epp = false;

    if active_status.perf_epp_ac == Some(TARGET_PERFEPP_AC) {
        restore_setting_to_default(
            backend,
            &active_scheme,
            &GUID_PERFEPP,
            DEFAULT_PERFEPP_AC,
            false,
        )?;
        reset_epp = true;
    }

    if active_status.perf_epp1_ac == Some(TARGET_PERFEPP1_AC) {
        restore_setting_to_default(
            backend,
            &active_scheme,
            &GUID_PERFEPP1,
            DEFAULT_PERFEPP1_AC,
            true,
        )?;
        reset_epp = true;
    }

    if reset_epp {
        backend.set_active_scheme(&active_scheme)?;
    }

    Ok(rolled_back || legacy_cleaned || reset_epp)
}

pub fn apply_cpu_power_with_backend(
    backend: &dyn PowerBackend,
    snapshot_path: &Path,
) -> Result<(), TweakError> {
    apply_cpu_epp_session_with_backend(backend, snapshot_path, None)
}

pub fn rollback_cpu_power_with_backend(
    backend: &dyn PowerBackend,
    snapshot_path: &Path,
) -> Result<(), TweakError> {
    let _guard = CPU_EPP_OPERATION_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    if rollback_cpu_epp_session_locked(backend, snapshot_path)?.is_some() {
        return Ok(());
    }

    let active_scheme = backend.get_active_scheme()?;
    let active_status = read_status_for_scheme(backend, &active_scheme)?;
    restore_setting_to_default(
        backend,
        &active_scheme,
        &GUID_PERFEPP,
        DEFAULT_PERFEPP_AC,
        false,
    )?;
    if active_status.perf_epp1_ac.is_some() {
        restore_setting_to_default(
            backend,
            &active_scheme,
            &GUID_PERFEPP1,
            DEFAULT_PERFEPP1_AC,
            true,
        )?;
    }
    backend.set_active_scheme(&active_scheme)?;
    Ok(())
}

pub fn get_cpu_power_status() -> Result<CpuPowerStatus, TweakError> {
    get_cpu_power_status_with_backend(&Win32PowerBackend)
}

pub fn apply_cpu_epp_session(pid: Option<u32>) -> Result<(), TweakError> {
    let rollback_path = default_cpu_epp_rollback_path();
    apply_cpu_epp_session_with_backend(&Win32PowerBackend, &rollback_path, pid)
}

pub fn apply_cpu_epp_session_with_path(
    rollback_path: &Path,
    pid: Option<u32>,
) -> Result<(), TweakError> {
    apply_cpu_epp_session_with_backend(&Win32PowerBackend, rollback_path, pid)
}

pub fn rollback_cpu_epp_session() -> Result<bool, TweakError> {
    let rollback_path = default_cpu_epp_rollback_path();
    rollback_cpu_epp_session_with_backend(&Win32PowerBackend, &rollback_path)
}

pub fn rollback_cpu_epp_session_with_path(rollback_path: &Path) -> Result<bool, TweakError> {
    rollback_cpu_epp_session_with_backend(&Win32PowerBackend, rollback_path)
}

pub fn recover_cpu_epp_on_startup_with_paths(
    rollback_path: &Path,
    legacy_snapshot_path: &Path,
    cs2_running: bool,
) -> Result<CpuEppRecoveryOutcome, TweakError> {
    recover_cpu_epp_on_startup_with_backend(
        &Win32PowerBackend,
        rollback_path,
        legacy_snapshot_path,
        cs2_running,
    )
}

pub fn reset_cpu_power_to_defaults_with_paths(
    rollback_path: &Path,
    legacy_snapshot_path: &Path,
) -> Result<bool, TweakError> {
    reset_cpu_power_to_defaults_with_backend(
        &Win32PowerBackend,
        rollback_path,
        legacy_snapshot_path,
    )
}

pub fn apply_cpu_power_optimization() -> Result<(), TweakError> {
    apply_cpu_epp_session(None)
}

pub fn rollback_cpu_power_optimization() -> Result<(), TweakError> {
    let rollback_path = default_cpu_epp_rollback_path();
    rollback_cpu_power_with_backend(&Win32PowerBackend, &rollback_path)
}

pub fn apply_cpu_power_with_snapshot_path(snapshot_path: &Path) -> Result<(), TweakError> {
    apply_cpu_epp_session_with_path(snapshot_path, None)
}

pub fn rollback_cpu_power_with_snapshot_path(snapshot_path: &Path) -> Result<(), TweakError> {
    rollback_cpu_power_with_backend(&Win32PowerBackend, snapshot_path)
}

pub struct CpuPowerTweak;

impl Tweak for CpuPowerTweak {
    fn id(&self) -> &'static str {
        "cpu_power"
    }

    fn name(&self) -> &'static str {
        "Otimização de Energia da CPU (EPP em Jogo)"
    }

    fn description(&self) -> &'static str {
        "Define EPP da CPU em 0% apenas na tomada (AC) enquanto o cs2.exe estiver em execução, revertendo automaticamente ao sair do jogo."
    }

    fn requires_admin(&self) -> bool {
        true
    }

    fn status(&self) -> Result<TweakStatus, TweakError> {
        let status = get_cpu_power_status()?;
        if status.is_epp_optimized() {
            Ok(TweakStatus::Applied)
        } else {
            Ok(TweakStatus::Default)
        }
    }

    fn apply(&self) -> Result<(), TweakError> {
        apply_cpu_power_optimization()
    }

    fn rollback(&self) -> Result<(), TweakError> {
        rollback_cpu_power_optimization()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum MockErrorKind {
        AccessDenied,
        RegistryNotFound,
        Unsupported50,
        ExecutionFailed,
    }

    impl MockErrorKind {
        fn into_error(self, detail: &str) -> WindowsApiError {
            match self {
                Self::AccessDenied => WindowsApiError::AccessDenied,
                Self::RegistryNotFound => WindowsApiError::RegistryNotFound(detail.to_string()),
                Self::Unsupported50 => {
                    WindowsApiError::ExecutionFailed(format!("{detail} falhou (Win32 error 50)"))
                }
                Self::ExecutionFailed => WindowsApiError::ExecutionFailed(detail.to_string()),
            }
        }
    }

    struct MockPowerBackend {
        active_scheme: RefCell<Guid>,
        ac_values: RefCell<HashMap<(Guid, Guid), u32>>,
        dc_values: RefCell<HashMap<(Guid, Guid), u32>>,
        default_ac_values: RefCell<HashMap<(Guid, Guid), u32>>,
        read_errors: RefCell<HashMap<Guid, MockErrorKind>>,
        write_errors: RefCell<HashMap<Guid, MockErrorKind>>,
        fail_set_active: RefCell<Option<MockErrorKind>>,
        set_active_calls: RefCell<Vec<Guid>>,
        write_log: RefCell<Vec<(Guid, Guid, u32)>>,
    }

    impl MockPowerBackend {
        fn new(scheme: Guid) -> Self {
            Self {
                active_scheme: RefCell::new(scheme),
                ac_values: RefCell::new(HashMap::new()),
                dc_values: RefCell::new(HashMap::new()),
                default_ac_values: RefCell::new(HashMap::new()),
                read_errors: RefCell::new(HashMap::new()),
                write_errors: RefCell::new(HashMap::new()),
                fail_set_active: RefCell::new(None),
                set_active_calls: RefCell::new(Vec::new()),
                write_log: RefCell::new(Vec::new()),
            }
        }

        fn set_ac_dc(&self, scheme: Guid, setting: Guid, ac: u32, dc: u32) {
            self.ac_values.borrow_mut().insert((scheme, setting), ac);
            self.dc_values.borrow_mut().insert((scheme, setting), dc);
        }

        fn set_default_ac(&self, scheme: Guid, setting: Guid, default_ac: u32) {
            self.default_ac_values
                .borrow_mut()
                .insert((scheme, setting), default_ac);
        }

        fn get_ac(&self, scheme: Guid, setting: Guid) -> Option<u32> {
            self.ac_values.borrow().get(&(scheme, setting)).copied()
        }

        fn get_dc(&self, scheme: Guid, setting: Guid) -> Option<u32> {
            self.dc_values.borrow().get(&(scheme, setting)).copied()
        }

        fn wrote_idle_thresholds(&self) -> bool {
            self.write_log
                .borrow()
                .iter()
                .any(|(_, s, _)| *s == GUID_IDLEPROMOTE || *s == GUID_IDLEDEMOTE)
        }
    }

    impl PowerBackend for MockPowerBackend {
        fn get_active_scheme(&self) -> Result<Guid, WindowsApiError> {
            Ok(*self.active_scheme.borrow())
        }

        fn read_ac_value(
            &self,
            scheme: &Guid,
            subgroup: &Guid,
            setting: &Guid,
        ) -> Result<Option<u32>, WindowsApiError> {
            assert_eq!(*subgroup, GUID_SUB_PROCESSOR);
            if let Some(err_kind) = self.read_errors.borrow().get(setting).copied() {
                return Err(err_kind.into_error(&format!("mock read_ac em {}", setting)));
            }
            Ok(self.ac_values.borrow().get(&(*scheme, *setting)).copied())
        }

        fn read_dc_value(
            &self,
            scheme: &Guid,
            subgroup: &Guid,
            setting: &Guid,
        ) -> Result<Option<u32>, WindowsApiError> {
            assert_eq!(*subgroup, GUID_SUB_PROCESSOR);
            if let Some(err_kind) = self.read_errors.borrow().get(setting).copied() {
                return Err(err_kind.into_error(&format!("mock read_dc em {}", setting)));
            }
            Ok(self.dc_values.borrow().get(&(*scheme, *setting)).copied())
        }

        fn write_ac_value(
            &self,
            scheme: &Guid,
            subgroup: &Guid,
            setting: &Guid,
            value: u32,
        ) -> Result<(), WindowsApiError> {
            assert_eq!(*subgroup, GUID_SUB_PROCESSOR);
            if let Some(err_kind) = self.write_errors.borrow().get(setting).copied() {
                return Err(err_kind.into_error(&format!("mock error em {}", setting)));
            }
            self.ac_values.borrow_mut().insert((*scheme, *setting), value);
            self.write_log.borrow_mut().push((*scheme, *setting, value));
            Ok(())
        }

        fn set_active_scheme(&self, scheme: &Guid) -> Result<(), WindowsApiError> {
            if let Some(err_kind) = *self.fail_set_active.borrow() {
                return Err(err_kind.into_error("mock set_active_scheme error"));
            }
            self.set_active_calls.borrow_mut().push(*scheme);
            Ok(())
        }

        fn read_ac_default(
            &self,
            scheme: &Guid,
            subgroup: &Guid,
            setting: &Guid,
        ) -> Result<Option<u32>, WindowsApiError> {
            assert_eq!(*subgroup, GUID_SUB_PROCESSOR);
            Ok(self
                .default_ac_values
                .borrow()
                .get(&(*scheme, *setting))
                .copied())
        }
    }

    #[test]
    fn test_apply_sets_epp_ac_only_never_touches_idle_or_dc() {
        let scheme = Guid::parse_str("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
        let backend = MockPowerBackend::new(scheme);
        backend.set_ac_dc(scheme, GUID_PERFEPP, 50, 75);
        backend.set_ac_dc(scheme, GUID_PERFEPP1, 45, 80);
        backend.set_ac_dc(scheme, GUID_IDLEPROMOTE, 60, 40);
        backend.set_ac_dc(scheme, GUID_IDLEDEMOTE, 40, 20);

        let temp_dir = tempfile::tempdir().unwrap();
        let snap_path = temp_dir.path().join("cpu_epp_rollback.json");

        apply_cpu_epp_session_with_backend(&backend, &snap_path, Some(1234))
            .expect("Aplicação deveria ter sucesso");

        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(0));
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP1), Some(0));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEPROMOTE), Some(60));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEDEMOTE), Some(40));
        assert!(!backend.wrote_idle_thresholds());

        assert_eq!(backend.get_dc(scheme, GUID_PERFEPP), Some(75));
        assert_eq!(backend.get_dc(scheme, GUID_PERFEPP1), Some(80));
        assert_eq!(backend.get_dc(scheme, GUID_IDLEPROMOTE), Some(40));
        assert_eq!(backend.get_dc(scheme, GUID_IDLEDEMOTE), Some(20));

        assert_eq!(backend.set_active_calls.borrow().as_slice(), &[scheme]);
        assert!(get_cpu_power_status_with_backend(&backend)
            .unwrap()
            .is_epp_optimized());

        let saved = CpuEppRollbackSnapshot::load_from_file(&snap_path).unwrap();
        assert_eq!(saved.active_scheme_guid, scheme.to_string());
        assert_eq!(saved.original_perfepp_ac, 50);
        assert_eq!(saved.original_perfepp1_ac, Some(45));
        assert_eq!(saved.pid, Some(1234));
    }

    #[test]
    fn test_apply_and_rollback_without_perfepp1_succeeds_tolerantly() {
        let scheme = Guid::parse_str("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
        let backend = MockPowerBackend::new(scheme);
        backend.set_ac_dc(scheme, GUID_PERFEPP, 50, 70);
        backend.set_ac_dc(scheme, GUID_IDLEPROMOTE, 60, 45);
        backend.set_ac_dc(scheme, GUID_IDLEDEMOTE, 40, 25);
        backend
            .write_errors
            .borrow_mut()
            .insert(GUID_PERFEPP1, MockErrorKind::RegistryNotFound);

        let temp_dir = tempfile::tempdir().unwrap();
        let snap_path = temp_dir.path().join("cpu_epp_rollback.json");

        apply_cpu_epp_session_with_backend(&backend, &snap_path, None)
            .expect("Aplicação sem PERFEPP1 deve suceder de forma tolerante");

        let status = get_cpu_power_status_with_backend(&backend).unwrap();
        assert!(!status.is_perf_epp1_supported());
        assert!(status.is_epp_optimized());
        assert_eq!(status.perf_epp_ac, Some(0));
        assert!(!backend.wrote_idle_thresholds());

        let reverted = rollback_cpu_epp_session_with_backend(&backend, &snap_path)
            .expect("Rollback sem PERFEPP1 deve suceder");
        assert!(reverted);

        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(50));
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP1), None);
        assert_eq!(backend.get_dc(scheme, GUID_PERFEPP), Some(70));
        assert!(!snap_path.exists());
    }

    #[test]
    fn test_apply_and_rollback_with_perfepp1_restores_exact_original_values() {
        let ryzen_balanced = Guid::parse_str("9897998c-92de-4669-853f-b7cd3ecb2790").unwrap();
        let backend = MockPowerBackend::new(ryzen_balanced);
        backend.set_ac_dc(ryzen_balanced, GUID_PERFEPP, 0, 50);
        backend.set_ac_dc(ryzen_balanced, GUID_PERFEPP1, 33, 50);

        let temp_dir = tempfile::tempdir().unwrap();
        let snap_path = temp_dir.path().join("cpu_epp_rollback.json");

        let pre_status = get_cpu_power_status_with_backend(&backend).unwrap();
        assert!(pre_status.is_perf_epp1_supported());
        assert!(!pre_status.is_epp_optimized());

        apply_cpu_epp_session_with_backend(&backend, &snap_path, Some(99)).unwrap();
        assert_eq!(backend.get_ac(ryzen_balanced, GUID_PERFEPP), Some(0));
        assert_eq!(backend.get_ac(ryzen_balanced, GUID_PERFEPP1), Some(0));

        assert!(rollback_cpu_epp_session_with_backend(&backend, &snap_path).unwrap());
        assert_eq!(backend.get_ac(ryzen_balanced, GUID_PERFEPP), Some(0));
        assert_eq!(backend.get_ac(ryzen_balanced, GUID_PERFEPP1), Some(33));
        assert_eq!(backend.get_dc(ryzen_balanced, GUID_PERFEPP), Some(50));
        assert_eq!(backend.get_dc(ryzen_balanced, GUID_PERFEPP1), Some(50));
        assert!(!snap_path.exists());
    }

    #[test]
    fn test_second_apply_and_second_rollback_are_idempotent() {
        let scheme = Guid::parse_str("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
        let backend = MockPowerBackend::new(scheme);
        backend.set_ac_dc(scheme, GUID_PERFEPP, 50, 50);
        backend.set_ac_dc(scheme, GUID_PERFEPP1, 33, 50);

        let temp_dir = tempfile::tempdir().unwrap();
        let snap_path = temp_dir.path().join("cpu_epp_rollback.json");

        apply_cpu_epp_session_with_backend(&backend, &snap_path, Some(1001)).unwrap();
        apply_cpu_epp_session_with_backend(&backend, &snap_path, Some(2002)).unwrap();

        let snap = load_valid_rollback_snapshot(&snap_path).expect("Snapshot deveria existir");
        assert_eq!(snap.original_perfepp_ac, 50);
        assert_eq!(snap.original_perfepp1_ac, Some(33));
        assert_eq!(snap.pid, Some(1001));

        assert!(rollback_cpu_epp_session_with_backend(&backend, &snap_path).unwrap());
        assert!(!rollback_cpu_epp_session_with_backend(&backend, &snap_path).unwrap());
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(50));
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP1), Some(33));
        assert!(!snap_path.exists());
    }

    #[test]
    fn test_crash_recovery_on_startup_and_legacy_cleanup() {
        let scheme = Guid::parse_str("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
        let backend = MockPowerBackend::new(scheme);
        backend.set_ac_dc(scheme, GUID_PERFEPP, 0, 70);
        backend.set_ac_dc(scheme, GUID_PERFEPP1, 0, 80);
        backend.set_ac_dc(scheme, GUID_IDLEPROMOTE, 100, 40);
        backend.set_ac_dc(scheme, GUID_IDLEDEMOTE, 100, 20);
        backend.set_default_ac(scheme, GUID_IDLEPROMOTE, 60);
        backend.set_default_ac(scheme, GUID_IDLEDEMOTE, 40);

        let temp_dir = tempfile::tempdir().unwrap();
        let rollback_path = temp_dir.path().join("cpu_epp_rollback.json");
        let legacy_path = temp_dir.path().join("backups").join("cpu_power_snapshot.json");

        CpuEppRollbackSnapshot {
            active_scheme_guid: scheme.to_string(),
            original_perfepp_ac: 55,
            original_perfepp1_ac: Some(33),
            applied_at: 1_765_000_000,
            pid: Some(777),
        }
        .save_to_file(&rollback_path)
        .unwrap();

        // Enquanto o CS2 estiver rodando, deve manter EPP=0 e preservar o rollback_path,
        // mas ainda assim limpar o bloqueio legado de IDLEPROMOTE/IDLEDEMOTE=100%.
        let outcome_running = recover_cpu_epp_on_startup_with_backend(
            &backend,
            &rollback_path,
            &legacy_path,
            true,
        )
        .unwrap();
        assert_eq!(
            outcome_running,
            CpuEppRecoveryOutcome::KeptActiveGameRunning {
                pid: Some(777),
                legacy_cleaned: true,
            }
        );
        assert!(rollback_path.exists());
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(0));
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP1), Some(0));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEPROMOTE), Some(60));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEDEMOTE), Some(40));

        // Com CS2 fechado (crash recovery), restaura imediatamente e apaga o snapshot.
        let outcome_recovered = recover_cpu_epp_on_startup_with_backend(
            &backend,
            &rollback_path,
            &legacy_path,
            false,
        )
        .unwrap();
        assert_eq!(
            outcome_recovered,
            CpuEppRecoveryOutcome::RecoveredOnStartup {
                scheme_guid: scheme.to_string(),
                restored_perfepp_ac: 55,
                restored_perfepp1_ac: Some(33),
                legacy_cleaned: false,
            }
        );
        assert!(!rollback_path.exists());
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(55));
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP1), Some(33));
        assert_eq!(backend.get_dc(scheme, GUID_PERFEPP), Some(70));
        assert_eq!(backend.get_dc(scheme, GUID_PERFEPP1), Some(80));
    }

    #[test]
    fn test_legacy_snapshot_file_is_restored_and_removed() {
        let scheme = Guid::parse_str("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
        let backend = MockPowerBackend::new(scheme);
        backend.set_ac_dc(scheme, GUID_PERFEPP, 0, 50);
        backend.set_ac_dc(scheme, GUID_PERFEPP1, 0, 50);
        backend.set_ac_dc(scheme, GUID_IDLEPROMOTE, 100, 40);
        backend.set_ac_dc(scheme, GUID_IDLEDEMOTE, 100, 20);

        let temp_dir = tempfile::tempdir().unwrap();
        let rollback_path = temp_dir.path().join("cpu_epp_rollback.json");
        let legacy_path = temp_dir.path().join("backups").join("cpu_power_snapshot.json");
        std::fs::create_dir_all(legacy_path.parent().unwrap()).unwrap();
        std::fs::write(
            &legacy_path,
            format!(
                "{{\"scheme_guid\":\"{}\",\"perf_epp_ac\":65,\"perf_epp1_ac\":35,\"idle_promote_ac\":55,\"idle_demote_ac\":30}}",
                scheme
            ),
        )
        .unwrap();

        let outcome = recover_cpu_epp_on_startup_with_backend(
            &backend,
            &rollback_path,
            &legacy_path,
            false,
        )
        .unwrap();
        assert_eq!(
            outcome,
            CpuEppRecoveryOutcome::NothingToRecover {
                legacy_cleaned: true,
            }
        );
        assert!(!legacy_path.exists());
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(65));
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP1), Some(35));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEPROMOTE), Some(55));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEDEMOTE), Some(30));
    }

    #[test]
    fn test_partial_write_failure_rolls_back_and_cleans_snapshot() {
        let scheme = Guid::parse_str("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
        let backend = MockPowerBackend::new(scheme);
        backend.set_ac_dc(scheme, GUID_PERFEPP, 50, 50);
        backend.set_ac_dc(scheme, GUID_PERFEPP1, 33, 50);
        backend
            .write_errors
            .borrow_mut()
            .insert(GUID_PERFEPP1, MockErrorKind::ExecutionFailed);

        let temp_dir = tempfile::tempdir().unwrap();
        let snap_path = temp_dir.path().join("cpu_epp_rollback.json");

        let res = apply_cpu_epp_session_with_backend(&backend, &snap_path, None);
        assert!(matches!(
            res,
            Err(TweakError::WindowsApi(WindowsApiError::ExecutionFailed(_)))
        ));

        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(50));
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP1), Some(33));
        assert!(!snap_path.exists());
    }

    #[test]
    fn test_access_denied_propagates_and_preserves_snapshot_on_rollback_failure() {
        let scheme = Guid::parse_str("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
        let backend = MockPowerBackend::new(scheme);
        backend.set_ac_dc(scheme, GUID_PERFEPP, 50, 50);
        backend.set_ac_dc(scheme, GUID_PERFEPP1, 33, 50);
        backend
            .write_errors
            .borrow_mut()
            .insert(GUID_PERFEPP1, MockErrorKind::AccessDenied);

        let temp_dir = tempfile::tempdir().unwrap();
        let snap_path = temp_dir.path().join("cpu_epp_rollback.json");

        let apply_res = apply_cpu_epp_session_with_backend(&backend, &snap_path, None);
        assert!(matches!(
            apply_res,
            Err(TweakError::WindowsApi(WindowsApiError::AccessDenied))
        ));
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(50));
        assert!(!snap_path.exists());

        CpuEppRollbackSnapshot {
            active_scheme_guid: scheme.to_string(),
            original_perfepp_ac: 50,
            original_perfepp1_ac: Some(33),
            applied_at: 100,
            pid: Some(42),
        }
        .save_to_file(&snap_path)
        .unwrap();

        let rollback_res = rollback_cpu_epp_session_with_backend(&backend, &snap_path);
        assert!(matches!(
            rollback_res,
            Err(TweakError::WindowsApi(WindowsApiError::AccessDenied))
        ));
        assert!(snap_path.exists());
    }

    #[test]
    fn test_unsupported_read_error_on_perfepp1_does_not_abort_apply_or_rollback() {
        for err_kind in [MockErrorKind::Unsupported50, MockErrorKind::RegistryNotFound] {
            let scheme = Guid::parse_str("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
            let backend = MockPowerBackend::new(scheme);
            backend.set_ac_dc(scheme, GUID_PERFEPP, 50, 75);
            backend
                .read_errors
                .borrow_mut()
                .insert(GUID_PERFEPP1, err_kind);

            let temp_dir = tempfile::tempdir().unwrap();
            let snap_path = temp_dir.path().join("cpu_epp_rollback.json");

            apply_cpu_epp_session_with_backend(&backend, &snap_path, Some(4321))
                .expect("Erro de setting não suportado na leitura de PERFEPP1 não deve abortar apply");

            let status = get_cpu_power_status_with_backend(&backend).unwrap();
            assert_eq!(status.perf_epp_ac, Some(0));
            assert_eq!(status.perf_epp1_ac, None);
            assert!(status.is_epp_optimized());

            let reverted = rollback_cpu_epp_session_with_backend(&backend, &snap_path)
                .expect("Rollback de PERFEPP deve suceder mesmo com PERFEPP1 não suportado");
            assert!(reverted);
            assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(50));
            assert!(!snap_path.exists());
        }
    }
}
