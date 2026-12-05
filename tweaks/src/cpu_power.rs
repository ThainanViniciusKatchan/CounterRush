use std::path::{Path, PathBuf};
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
pub const TARGET_IDLEPROMOTE_AC: u32 = 100;
pub const TARGET_IDLEDEMOTE_AC: u32 = 100;

pub const DEFAULT_PERFEPP_AC: u32 = 50;
pub const DEFAULT_PERFEPP1_AC: u32 = 50;
pub const DEFAULT_IDLEPROMOTE_AC: u32 = 60;
pub const DEFAULT_IDLEDEMOTE_AC: u32 = 40;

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

    pub fn is_idle_optimized(&self) -> bool {
        self.idle_promote_ac == Some(TARGET_IDLEPROMOTE_AC)
            && self.idle_demote_ac == Some(TARGET_IDLEDEMOTE_AC)
    }

    pub fn is_all_optimized(&self) -> bool {
        self.is_epp_optimized() && self.is_idle_optimized()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpuPowerSnapshot {
    pub scheme_guid: String,
    pub perf_epp_ac: Option<u32>,
    pub perf_epp1_ac: Option<u32>,
    pub idle_promote_ac: Option<u32>,
    pub idle_demote_ac: Option<u32>,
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

pub fn default_cpu_power_snapshot_path() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));

    if let Some(ref dir) = exe_dir {
        let exe_config = dir.join("config");
        if exe_config.is_dir() {
            return exe_config.join("backups").join("cpu_power_snapshot.json");
        }
    }

    if Path::new("Cargo.toml").is_file() {
        return PathBuf::from("config/backups/cpu_power_snapshot.json");
    }

    if let Some(ref dir) = exe_dir {
        return dir.join("config").join("backups").join("cpu_power_snapshot.json");
    }

    PathBuf::from("config/backups/cpu_power_snapshot.json")
}

fn save_snapshot_atomically(path: &Path, snapshot: &CpuPowerSnapshot) -> Result<(), TweakError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            std::fs::create_dir_all(parent)
                .map_err(|e| TweakError::WindowsApi(WindowsApiError::Io(e)))?;
        }
    }

    let json = serde_json::to_string_pretty(snapshot)
        .map_err(|e| TweakError::ValidationFailed(format!("Falha ao serializar snapshot: {e}")))?;

    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temp_path = path.with_extension(format!("tmp.{}.{}", std::process::id(), id));

    let res = (|| -> Result<(), std::io::Error> {
        std::fs::write(&temp_path, json)?;
        #[cfg(target_os = "windows")]
        {
            if std::fs::rename(&temp_path, path).is_err() {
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
        return Err(TweakError::WindowsApi(WindowsApiError::Io(e)));
    }

    Ok(())
}

fn load_valid_snapshot(path: &Path) -> Option<CpuPowerSnapshot> {
    let raw = std::fs::read_to_string(path).ok()?;
    let trimmed = raw.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return None;
    }
    let snapshot: CpuPowerSnapshot = serde_json::from_str(trimmed).ok()?;
    Guid::parse_str(&snapshot.scheme_guid)?;
    Some(snapshot)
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

fn read_status_for_scheme(
    backend: &dyn PowerBackend,
    scheme: &Guid,
) -> Result<CpuPowerStatus, TweakError> {
    let perf_epp_ac = backend.read_ac_value(scheme, &GUID_SUB_PROCESSOR, &GUID_PERFEPP)?;
    let perf_epp_dc = backend.read_dc_value(scheme, &GUID_SUB_PROCESSOR, &GUID_PERFEPP)?;
    let perf_epp1_ac = backend.read_ac_value(scheme, &GUID_SUB_PROCESSOR, &GUID_PERFEPP1)?;
    let perf_epp1_dc = backend.read_dc_value(scheme, &GUID_SUB_PROCESSOR, &GUID_PERFEPP1)?;
    let idle_promote_ac = backend.read_ac_value(scheme, &GUID_SUB_PROCESSOR, &GUID_IDLEPROMOTE)?;
    let idle_promote_dc = backend.read_dc_value(scheme, &GUID_SUB_PROCESSOR, &GUID_IDLEPROMOTE)?;
    let idle_demote_ac = backend.read_ac_value(scheme, &GUID_SUB_PROCESSOR, &GUID_IDLEDEMOTE)?;
    let idle_demote_dc = backend.read_dc_value(scheme, &GUID_SUB_PROCESSOR, &GUID_IDLEDEMOTE)?;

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

fn revert_partial_writes(
    backend: &dyn PowerBackend,
    scheme: &Guid,
    applied: &[(Guid, u32)],
    snapshot_path: &Path,
    created_snapshot: bool,
) {
    for (setting, orig) in applied.iter().rev() {
        let _ = backend.write_ac_value(scheme, &GUID_SUB_PROCESSOR, setting, *orig);
    }
    if !applied.is_empty() {
        let _ = backend.set_active_scheme(scheme);
    }
    if created_snapshot {
        let _ = std::fs::remove_file(snapshot_path);
    }
}

pub fn apply_cpu_power_with_backend(
    backend: &dyn PowerBackend,
    snapshot_path: &Path,
) -> Result<(), TweakError> {
    let current = get_cpu_power_status_with_backend(backend)?;
    let scheme = Guid::parse_str(&current.active_scheme_guid).ok_or_else(|| {
        TweakError::ValidationFailed(format!(
            "GUID do esquema de energia ativo inválido: {}",
            current.active_scheme_guid
        ))
    })?;

    let existing = load_valid_snapshot(snapshot_path);
    let should_save_snapshot = match existing {
        None => true,
        Some(ref snap) if !snap.scheme_guid.eq_ignore_ascii_case(&current.active_scheme_guid) => {
            !current.is_all_optimized()
        }
        Some(_) => false,
    };

    let mut created_snapshot = false;
    if should_save_snapshot {
        let snapshot = CpuPowerSnapshot {
            scheme_guid: current.active_scheme_guid.clone(),
            perf_epp_ac: current.perf_epp_ac,
            perf_epp1_ac: current.perf_epp1_ac,
            idle_promote_ac: current.idle_promote_ac,
            idle_demote_ac: current.idle_demote_ac,
        };
        save_snapshot_atomically(snapshot_path, &snapshot)?;
        created_snapshot = true;
    }

    let mut applied_originals: Vec<(Guid, u32)> = Vec::with_capacity(4);

    if let Err(err) =
        backend.write_ac_value(&scheme, &GUID_SUB_PROCESSOR, &GUID_PERFEPP, TARGET_PERFEPP_AC)
    {
        revert_partial_writes(backend, &scheme, &applied_originals, snapshot_path, created_snapshot);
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
                    snapshot_path,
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
                    snapshot_path,
                    created_snapshot,
                );
                return Err(TweakError::WindowsApi(err));
            }
        }
    }

    if let Err(err) = backend.write_ac_value(
        &scheme,
        &GUID_SUB_PROCESSOR,
        &GUID_IDLEPROMOTE,
        TARGET_IDLEPROMOTE_AC,
    ) {
        revert_partial_writes(backend, &scheme, &applied_originals, snapshot_path, created_snapshot);
        return Err(TweakError::WindowsApi(err));
    }
    if let Some(orig) = current.idle_promote_ac {
        applied_originals.push((GUID_IDLEPROMOTE, orig));
    }

    if let Err(err) = backend.write_ac_value(
        &scheme,
        &GUID_SUB_PROCESSOR,
        &GUID_IDLEDEMOTE,
        TARGET_IDLEDEMOTE_AC,
    ) {
        revert_partial_writes(backend, &scheme, &applied_originals, snapshot_path, created_snapshot);
        return Err(TweakError::WindowsApi(err));
    }
    if let Some(orig) = current.idle_demote_ac {
        applied_originals.push((GUID_IDLEDEMOTE, orig));
    }

    if let Err(err) = backend.set_active_scheme(&scheme) {
        revert_partial_writes(backend, &scheme, &applied_originals, snapshot_path, created_snapshot);
        return Err(TweakError::WindowsApi(err));
    }

    Ok(())
}

fn restore_defaults_for_scheme(
    backend: &dyn PowerBackend,
    scheme: &Guid,
    status: &CpuPowerStatus,
) -> Result<(), TweakError> {
    let entries = [
        (GUID_PERFEPP, true, DEFAULT_PERFEPP_AC, false),
        (
            GUID_PERFEPP1,
            status.perf_epp1_ac.is_some(),
            DEFAULT_PERFEPP1_AC,
            true,
        ),
        (GUID_IDLEPROMOTE, true, DEFAULT_IDLEPROMOTE_AC, false),
        (GUID_IDLEDEMOTE, true, DEFAULT_IDLEDEMOTE_AC, false),
    ];

    for (setting, present, fallback, tolerant) in entries {
        if !present {
            continue;
        }
        let default_val = backend
            .read_ac_default(scheme, &GUID_SUB_PROCESSOR, &setting)?
            .unwrap_or(fallback);
        match backend.write_ac_value(scheme, &GUID_SUB_PROCESSOR, &setting, default_val) {
            Ok(()) => {}
            Err(WindowsApiError::AccessDenied) => {
                return Err(TweakError::WindowsApi(WindowsApiError::AccessDenied));
            }
            Err(err) if tolerant && is_unsupported_setting_error(&err) => {}
            Err(err) => return Err(TweakError::WindowsApi(err)),
        }
    }

    Ok(())
}

pub fn rollback_cpu_power_with_backend(
    backend: &dyn PowerBackend,
    snapshot_path: &Path,
) -> Result<(), TweakError> {
    let active_scheme = backend.get_active_scheme()?;

    if let Some(snapshot) = load_valid_snapshot(snapshot_path) {
        let snapshot_scheme = Guid::parse_str(&snapshot.scheme_guid).ok_or_else(|| {
            TweakError::ValidationFailed(format!(
                "GUID de snapshot inválido: {}",
                snapshot.scheme_guid
            ))
        })?;

        let entries = [
            (GUID_PERFEPP, snapshot.perf_epp_ac),
            (GUID_PERFEPP1, snapshot.perf_epp1_ac),
            (GUID_IDLEPROMOTE, snapshot.idle_promote_ac),
            (GUID_IDLEDEMOTE, snapshot.idle_demote_ac),
        ];

        for (setting, maybe_orig) in entries {
            let Some(orig) = maybe_orig else {
                continue;
            };
            match backend.write_ac_value(&snapshot_scheme, &GUID_SUB_PROCESSOR, &setting, orig) {
                Ok(()) => {}
                Err(WindowsApiError::AccessDenied) => {
                    return Err(TweakError::WindowsApi(WindowsApiError::AccessDenied));
                }
                Err(WindowsApiError::RegistryNotFound(_)) => {}
                Err(err) if setting == GUID_PERFEPP1 && is_unsupported_setting_error(&err) => {}
                Err(err) => return Err(TweakError::WindowsApi(err)),
            }
        }

        if active_scheme == snapshot_scheme {
            backend.set_active_scheme(&active_scheme)?;
        } else {
            let active_status = read_status_for_scheme(backend, &active_scheme)?;
            if active_status.is_all_optimized() {
                restore_defaults_for_scheme(backend, &active_scheme, &active_status)?;
                backend.set_active_scheme(&active_scheme)?;
            }
        }

        if snapshot_path.exists() {
            let _ = std::fs::remove_file(snapshot_path);
        }
        return Ok(());
    }

    let active_status = read_status_for_scheme(backend, &active_scheme)?;
    restore_defaults_for_scheme(backend, &active_scheme, &active_status)?;
    backend.set_active_scheme(&active_scheme)?;
    Ok(())
}

pub fn get_cpu_power_status() -> Result<CpuPowerStatus, TweakError> {
    get_cpu_power_status_with_backend(&Win32PowerBackend)
}

pub fn apply_cpu_power_optimization() -> Result<(), TweakError> {
    let snapshot_path = default_cpu_power_snapshot_path();
    apply_cpu_power_with_backend(&Win32PowerBackend, &snapshot_path)
}

pub fn rollback_cpu_power_optimization() -> Result<(), TweakError> {
    let snapshot_path = default_cpu_power_snapshot_path();
    rollback_cpu_power_with_backend(&Win32PowerBackend, &snapshot_path)
}

pub fn apply_cpu_power_with_snapshot_path(snapshot_path: &Path) -> Result<(), TweakError> {
    apply_cpu_power_with_backend(&Win32PowerBackend, snapshot_path)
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
        "Otimização de Energia da CPU (EPP & C-States)"
    }

    fn description(&self) -> &'static str {
        "Define EPP da CPU em 0% (subida imediata de clock) e desativa sono profundo (IDLEPROMOTE/IDLEDEMOTE = 100%) apenas na tomada (AC), mantendo bateria (DC) intacta e sono leve ativo."
    }

    fn requires_admin(&self) -> bool {
        true
    }

    fn status(&self) -> Result<TweakStatus, TweakError> {
        let status = get_cpu_power_status()?;
        if status.is_all_optimized() {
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
        ExecutionFailed,
    }

    impl MockErrorKind {
        fn into_error(self, detail: &str) -> WindowsApiError {
            match self {
                Self::AccessDenied => WindowsApiError::AccessDenied,
                Self::RegistryNotFound => WindowsApiError::RegistryNotFound(detail.to_string()),
                Self::ExecutionFailed => WindowsApiError::ExecutionFailed(detail.to_string()),
            }
        }
    }

    struct MockPowerBackend {
        active_scheme: RefCell<Guid>,
        ac_values: RefCell<HashMap<(Guid, Guid), u32>>,
        dc_values: RefCell<HashMap<(Guid, Guid), u32>>,
        default_ac_values: RefCell<HashMap<(Guid, Guid), u32>>,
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
            Ok(self.ac_values.borrow().get(&(*scheme, *setting)).copied())
        }

        fn read_dc_value(
            &self,
            scheme: &Guid,
            subgroup: &Guid,
            setting: &Guid,
        ) -> Result<Option<u32>, WindowsApiError> {
            assert_eq!(*subgroup, GUID_SUB_PROCESSOR);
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
    fn test_apply_sets_ac_only_preserves_dc_and_reactivates_scheme() {
        let scheme = Guid::parse_str("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
        let backend = MockPowerBackend::new(scheme);
        backend.set_ac_dc(scheme, GUID_PERFEPP, 50, 75);
        backend.set_ac_dc(scheme, GUID_PERFEPP1, 45, 80);
        backend.set_ac_dc(scheme, GUID_IDLEPROMOTE, 60, 40);
        backend.set_ac_dc(scheme, GUID_IDLEDEMOTE, 40, 20);

        let temp_dir = tempfile::tempdir().unwrap();
        let snap_path = temp_dir.path().join("cpu_power_snapshot.json");

        apply_cpu_power_with_backend(&backend, &snap_path).expect("Aplicação deveria ter sucesso");

        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(0));
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP1), Some(0));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEPROMOTE), Some(100));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEDEMOTE), Some(100));

        assert_eq!(backend.get_dc(scheme, GUID_PERFEPP), Some(75));
        assert_eq!(backend.get_dc(scheme, GUID_PERFEPP1), Some(80));
        assert_eq!(backend.get_dc(scheme, GUID_IDLEPROMOTE), Some(40));
        assert_eq!(backend.get_dc(scheme, GUID_IDLEDEMOTE), Some(20));

        assert_eq!(backend.set_active_calls.borrow().as_slice(), &[scheme]);
        assert!(get_cpu_power_status_with_backend(&backend)
            .unwrap()
            .is_all_optimized());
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
        let snap_path = temp_dir.path().join("cpu_power_snapshot.json");

        apply_cpu_power_with_backend(&backend, &snap_path)
            .expect("Aplicação sem PERFEPP1 deve suceder de forma tolerante");

        let status = get_cpu_power_status_with_backend(&backend).unwrap();
        assert!(!status.is_perf_epp1_supported());
        assert!(status.is_all_optimized());
        assert_eq!(status.perf_epp_ac, Some(0));
        assert_eq!(status.idle_promote_ac, Some(100));
        assert_eq!(status.idle_demote_ac, Some(100));

        rollback_cpu_power_with_backend(&backend, &snap_path)
            .expect("Rollback sem PERFEPP1 deve suceder");

        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(50));
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP1), None);
        assert_eq!(backend.get_ac(scheme, GUID_IDLEPROMOTE), Some(60));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEDEMOTE), Some(40));
        assert_eq!(backend.get_dc(scheme, GUID_PERFEPP), Some(70));
        assert_eq!(backend.get_dc(scheme, GUID_IDLEPROMOTE), Some(45));
        assert_eq!(backend.get_dc(scheme, GUID_IDLEDEMOTE), Some(25));
        assert!(!snap_path.exists());
    }

    #[test]
    fn test_apply_and_rollback_with_perfepp1_restores_exact_original_values() {
        let ryzen_balanced = Guid::parse_str("9897998c-92de-4669-853f-b7cd3ecb2790").unwrap();
        let backend = MockPowerBackend::new(ryzen_balanced);
        backend.set_ac_dc(ryzen_balanced, GUID_PERFEPP, 0, 50);
        backend.set_ac_dc(ryzen_balanced, GUID_PERFEPP1, 33, 50);
        backend.set_ac_dc(ryzen_balanced, GUID_IDLEPROMOTE, 60, 40);
        backend.set_ac_dc(ryzen_balanced, GUID_IDLEDEMOTE, 40, 20);

        let temp_dir = tempfile::tempdir().unwrap();
        let snap_path = temp_dir.path().join("cpu_power_snapshot.json");

        let pre_status = get_cpu_power_status_with_backend(&backend).unwrap();
        assert!(pre_status.is_perf_epp1_supported());
        assert!(!pre_status.is_all_optimized());

        apply_cpu_power_with_backend(&backend, &snap_path).unwrap();
        assert_eq!(backend.get_ac(ryzen_balanced, GUID_PERFEPP), Some(0));
        assert_eq!(backend.get_ac(ryzen_balanced, GUID_PERFEPP1), Some(0));
        assert_eq!(backend.get_ac(ryzen_balanced, GUID_IDLEPROMOTE), Some(100));
        assert_eq!(backend.get_ac(ryzen_balanced, GUID_IDLEDEMOTE), Some(100));

        rollback_cpu_power_with_backend(&backend, &snap_path).unwrap();
        assert_eq!(backend.get_ac(ryzen_balanced, GUID_PERFEPP), Some(0));
        assert_eq!(backend.get_ac(ryzen_balanced, GUID_PERFEPP1), Some(33));
        assert_eq!(backend.get_ac(ryzen_balanced, GUID_IDLEPROMOTE), Some(60));
        assert_eq!(backend.get_ac(ryzen_balanced, GUID_IDLEDEMOTE), Some(40));

        assert_eq!(backend.get_dc(ryzen_balanced, GUID_PERFEPP), Some(50));
        assert_eq!(backend.get_dc(ryzen_balanced, GUID_PERFEPP1), Some(50));
        assert_eq!(backend.get_dc(ryzen_balanced, GUID_IDLEPROMOTE), Some(40));
        assert_eq!(backend.get_dc(ryzen_balanced, GUID_IDLEDEMOTE), Some(20));
        assert!(!snap_path.exists());
    }

    #[test]
    fn test_second_apply_does_not_overwrite_original_snapshot() {
        let scheme = Guid::parse_str("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
        let backend = MockPowerBackend::new(scheme);
        backend.set_ac_dc(scheme, GUID_PERFEPP, 50, 50);
        backend.set_ac_dc(scheme, GUID_PERFEPP1, 33, 50);
        backend.set_ac_dc(scheme, GUID_IDLEPROMOTE, 60, 40);
        backend.set_ac_dc(scheme, GUID_IDLEDEMOTE, 40, 20);

        let temp_dir = tempfile::tempdir().unwrap();
        let snap_path = temp_dir.path().join("cpu_power_snapshot.json");

        apply_cpu_power_with_backend(&backend, &snap_path).unwrap();
        apply_cpu_power_with_backend(&backend, &snap_path).unwrap();

        let snap = load_valid_snapshot(&snap_path).expect("Snapshot deveria existir");
        assert_eq!(snap.perf_epp_ac, Some(50));
        assert_eq!(snap.perf_epp1_ac, Some(33));
        assert_eq!(snap.idle_promote_ac, Some(60));
        assert_eq!(snap.idle_demote_ac, Some(40));

        rollback_cpu_power_with_backend(&backend, &snap_path).unwrap();
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(50));
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP1), Some(33));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEPROMOTE), Some(60));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEDEMOTE), Some(40));
    }

    #[test]
    fn test_rollback_without_snapshot_uses_defaults() {
        let scheme = Guid::parse_str("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
        let backend = MockPowerBackend::new(scheme);
        backend.set_ac_dc(scheme, GUID_PERFEPP, 0, 50);
        backend.set_ac_dc(scheme, GUID_PERFEPP1, 0, 50);
        backend.set_ac_dc(scheme, GUID_IDLEPROMOTE, 100, 40);
        backend.set_ac_dc(scheme, GUID_IDLEDEMOTE, 100, 20);

        backend.set_default_ac(scheme, GUID_PERFEPP, 55);
        backend.set_default_ac(scheme, GUID_PERFEPP1, 65);
        // IDLEPROMOTE e IDLEDEMOTE ficam sem default explícito no mock para testar fallback 60/40

        let temp_dir = tempfile::tempdir().unwrap();
        let snap_path = temp_dir.path().join("missing_snapshot.json");

        rollback_cpu_power_with_backend(&backend, &snap_path).unwrap();

        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(55));
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP1), Some(65));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEPROMOTE), Some(60));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEDEMOTE), Some(40));
        assert_eq!(backend.set_active_calls.borrow().as_slice(), &[scheme]);
    }

    #[test]
    fn test_partial_write_failure_rolls_back_and_cleans_snapshot() {
        let scheme = Guid::parse_str("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
        let backend = MockPowerBackend::new(scheme);
        backend.set_ac_dc(scheme, GUID_PERFEPP, 50, 50);
        backend.set_ac_dc(scheme, GUID_PERFEPP1, 33, 50);
        backend.set_ac_dc(scheme, GUID_IDLEPROMOTE, 60, 40);
        backend.set_ac_dc(scheme, GUID_IDLEDEMOTE, 40, 20);
        backend
            .write_errors
            .borrow_mut()
            .insert(GUID_IDLEDEMOTE, MockErrorKind::ExecutionFailed);

        let temp_dir = tempfile::tempdir().unwrap();
        let snap_path = temp_dir.path().join("cpu_power_snapshot.json");

        let res = apply_cpu_power_with_backend(&backend, &snap_path);
        assert!(matches!(
            res,
            Err(TweakError::WindowsApi(WindowsApiError::ExecutionFailed(_)))
        ));

        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(50));
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP1), Some(33));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEPROMOTE), Some(60));
        assert_eq!(backend.get_ac(scheme, GUID_IDLEDEMOTE), Some(40));
        assert!(!snap_path.exists());
    }

    #[test]
    fn test_access_denied_propagates_cleanly() {
        let scheme = Guid::parse_str("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
        let backend = MockPowerBackend::new(scheme);
        backend.set_ac_dc(scheme, GUID_PERFEPP, 50, 50);
        backend.set_ac_dc(scheme, GUID_PERFEPP1, 33, 50);
        backend.set_ac_dc(scheme, GUID_IDLEPROMOTE, 60, 40);
        backend.set_ac_dc(scheme, GUID_IDLEDEMOTE, 40, 20);
        backend
            .write_errors
            .borrow_mut()
            .insert(GUID_PERFEPP1, MockErrorKind::AccessDenied);

        let temp_dir = tempfile::tempdir().unwrap();
        let snap_path = temp_dir.path().join("cpu_power_snapshot.json");

        let apply_res = apply_cpu_power_with_backend(&backend, &snap_path);
        assert!(matches!(
            apply_res,
            Err(TweakError::WindowsApi(WindowsApiError::AccessDenied))
        ));
        assert_eq!(backend.get_ac(scheme, GUID_PERFEPP), Some(50));
        assert!(!snap_path.exists());

        // Também valida propagação de AccessDenied no rollback
        save_snapshot_atomically(
            &snap_path,
            &CpuPowerSnapshot {
                scheme_guid: scheme.to_string(),
                perf_epp_ac: Some(50),
                perf_epp1_ac: Some(33),
                idle_promote_ac: Some(60),
                idle_demote_ac: Some(40),
            },
        )
        .unwrap();

        let rollback_res = rollback_cpu_power_with_backend(&backend, &snap_path);
        assert!(matches!(
            rollback_res,
            Err(TweakError::WindowsApi(WindowsApiError::AccessDenied))
        ));
        assert!(snap_path.exists());
    }
}
