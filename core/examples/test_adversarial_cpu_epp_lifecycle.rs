use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;

use config::CpuEppRollbackSnapshot;
use core::{CpuEppLifecycleState, CpuEppSessionController};
use tweaks::cpu_power::{
    apply_cpu_epp_session_with_backend, get_cpu_power_status_with_backend,
    recover_cpu_epp_on_startup_with_backend, rollback_cpu_epp_session_with_backend,
    CpuEppRecoveryOutcome, PowerBackend,
};
use tweaks::TweakError;
use windows_api::{
    Guid, WindowsApiError, GUID_IDLEDEMOTE, GUID_IDLEPROMOTE, GUID_PERFEPP, GUID_PERFEPP1,
    GUID_SUB_PROCESSOR,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum MockErrorKind {
    AccessDenied,
    RegistryNotFound,
    Unsupported50,
}

impl MockErrorKind {
    fn into_error(self, detail: &str) -> WindowsApiError {
        match self {
            Self::AccessDenied => WindowsApiError::AccessDenied,
            Self::RegistryNotFound => WindowsApiError::RegistryNotFound(detail.to_string()),
            Self::Unsupported50 => {
                WindowsApiError::ExecutionFailed(format!("{detail} falhou (Win32 error 50)"))
            }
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
            .any(|(_, setting, _)| *setting == GUID_IDLEPROMOTE || *setting == GUID_IDLEDEMOTE)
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
            return Err(err_kind.into_error(&format!("mock read_ac em {setting}")));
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
            return Err(err_kind.into_error(&format!("mock read_dc em {setting}")));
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
            return Err(err_kind.into_error(&format!("mock write em {setting}")));
        }
        self.ac_values.borrow_mut().insert((*scheme, *setting), value);
        self.write_log.borrow_mut().push((*scheme, *setting, value));
        Ok(())
    }

    fn set_active_scheme(&self, scheme: &Guid) -> Result<(), WindowsApiError> {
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

fn main() {
    println!("================================================================================");
    println!("  CounterRush — Suíte Adversarial: Ciclo de Vida CPU EPP, Rollback & Crash");
    println!("================================================================================");

    let mut total_tests = 0;
    let mut passed_tests = 0;
    let mut failed_tests = 0;

    macro_rules! check {
        ($name:expr, $cond:expr, $msg:expr) => {
            total_tests += 1;
            if $cond {
                println!("  [PASS] {}: {}", $name, $msg);
                passed_tests += 1;
            } else {
                println!("  [FAIL] {}: {}", $name, $msg);
                failed_tests += 1;
            }
        };
    }

    let scheme_balanced = Guid::parse_str("381b4222-f694-41f0-9685-ff5bb260df2e").unwrap();
    let scheme_ryzen = Guid::parse_str("9897998c-92de-4669-853f-b7cd3ecb2790").unwrap();
    let temp_dir = tempfile::tempdir().expect("Falha ao criar tempdir");

    // -------------------------------------------------------------------------
    // [1] CICLO COMPLETO: SNAPSHOT -> APPLY (EPP=0, SEM IDLE) -> ROLLBACK
    // -------------------------------------------------------------------------
    println!("\n[1] CICLO COMPLETO E AUSÊNCIA DE ESCRITA EM IDLEPROMOTE/IDLEDEMOTE");
    {
        let backend = MockPowerBackend::new(scheme_balanced);
        backend.set_ac_dc(scheme_balanced, GUID_PERFEPP, 50, 75);
        backend.set_ac_dc(scheme_balanced, GUID_PERFEPP1, 33, 80);
        backend.set_ac_dc(scheme_balanced, GUID_IDLEPROMOTE, 60, 40);
        backend.set_ac_dc(scheme_balanced, GUID_IDLEDEMOTE, 40, 20);

        let rollback_path = temp_dir.path().join("cycle").join("cpu_epp_rollback.json");
        let apply_res = apply_cpu_epp_session_with_backend(&backend, &rollback_path, Some(1515));
        check!("apply_cpu_epp_session_with_backend retorna Ok", apply_res.is_ok(), format!("{apply_res:?}"));
        check!(
            "PERFEPP e PERFEPP1 em AC definidos como 0",
            backend.get_ac(scheme_balanced, GUID_PERFEPP) == Some(0)
                && backend.get_ac(scheme_balanced, GUID_PERFEPP1) == Some(0),
            format!(
                "PERFEPP={:?}, PERFEPP1={:?}",
                backend.get_ac(scheme_balanced, GUID_PERFEPP),
                backend.get_ac(scheme_balanced, GUID_PERFEPP1)
            )
        );
        check!(
            "ZERO escrita em IDLEPROMOTE e IDLEDEMOTE (prevenção de BSOD)",
            !backend.wrote_idle_thresholds()
                && backend.get_ac(scheme_balanced, GUID_IDLEPROMOTE) == Some(60)
                && backend.get_ac(scheme_balanced, GUID_IDLEDEMOTE) == Some(40),
            "IDLEPROMOTE e IDLEDEMOTE permaneceram intocados"
        );
        check!(
            "Valores DC totalmente preservados",
            backend.get_dc(scheme_balanced, GUID_PERFEPP) == Some(75)
                && backend.get_dc(scheme_balanced, GUID_PERFEPP1) == Some(80),
            "DC intacto"
        );
        check!(
            "PowerSetActiveScheme acionado após aplicação",
            backend.set_active_calls.borrow().as_slice() == [scheme_balanced],
            format!("calls={:?}", backend.set_active_calls.borrow())
        );

        let snap = CpuEppRollbackSnapshot::load_from_file(&rollback_path).unwrap();
        check!(
            "JSON persistido com schema completo e sem .tmp residual",
            snap.active_scheme_guid == scheme_balanced.to_string()
                && snap.original_perfepp_ac == 50
                && snap.original_perfepp1_ac == Some(33)
                && snap.pid == Some(1515)
                && snap.applied_at > 0
                && fs::read_dir(rollback_path.parent().unwrap())
                    .unwrap()
                    .filter_map(|e| e.ok())
                    .count()
                    == 1,
            format!("{snap:?}")
        );

        let rollback_res = rollback_cpu_epp_session_with_backend(&backend, &rollback_path);
        check!(
            "rollback_cpu_epp_session_with_backend restaura exatamente e remove JSON",
            matches!(rollback_res, Ok(true))
                && backend.get_ac(scheme_balanced, GUID_PERFEPP) == Some(50)
                && backend.get_ac(scheme_balanced, GUID_PERFEPP1) == Some(33)
                && !rollback_path.exists(),
            format!(
                "res={rollback_res:?}, PERFEPP={:?}, PERFEPP1={:?}, exists={}",
                backend.get_ac(scheme_balanced, GUID_PERFEPP),
                backend.get_ac(scheme_balanced, GUID_PERFEPP1),
                rollback_path.exists()
            )
        );
    }

    // -------------------------------------------------------------------------
    // [2] IDEMPOTÊNCIA (REGRA DE OURO): DUPLO APPLY E DUPLO ROLLBACK
    // -------------------------------------------------------------------------
    println!("\n[2] IDEMPOTÊNCIA (REGRA DE OURO)");
    {
        let backend = MockPowerBackend::new(scheme_ryzen);
        backend.set_ac_dc(scheme_ryzen, GUID_PERFEPP, 60, 50);
        backend.set_ac_dc(scheme_ryzen, GUID_PERFEPP1, 40, 50);

        let rollback_path = temp_dir.path().join("idempotent").join("cpu_epp_rollback.json");
        apply_cpu_epp_session_with_backend(&backend, &rollback_path, Some(1001)).unwrap();
        // Simula segundo evento disparado quando PERFEPP já está em 0
        apply_cpu_epp_session_with_backend(&backend, &rollback_path, Some(2002)).unwrap();

        let snap = CpuEppRollbackSnapshot::load_from_file(&rollback_path).unwrap();
        check!(
            "Segundo apply NÃO sobrescreve valores originais no JSON com 0",
            snap.original_perfepp_ac == 60
                && snap.original_perfepp1_ac == Some(40)
                && snap.pid == Some(1001),
            format!("{snap:?}")
        );

        let first_rb = rollback_cpu_epp_session_with_backend(&backend, &rollback_path).unwrap();
        let second_rb = rollback_cpu_epp_session_with_backend(&backend, &rollback_path).unwrap();
        check!(
            "Primeiro rollback restaura (true) e segundo rollback é no-op seguro (false)",
            first_rb
                && !second_rb
                && backend.get_ac(scheme_ryzen, GUID_PERFEPP) == Some(60)
                && backend.get_ac(scheme_ryzen, GUID_PERFEPP1) == Some(40),
            format!("first={first_rb}, second={second_rb}")
        );
    }

    // -------------------------------------------------------------------------
    // [3] CRASH RECOVERY NO STARTUP + LIMPEZA DE LEGADO v0.26.1
    // -------------------------------------------------------------------------
    println!("\n[3] CRASH RECOVERY NO STARTUP (BSOD / QUEDA DE ENERGIA) & LEGADO");
    {
        let backend = MockPowerBackend::new(scheme_balanced);
        backend.set_ac_dc(scheme_balanced, GUID_PERFEPP, 0, 70);
        backend.set_ac_dc(scheme_balanced, GUID_PERFEPP1, 0, 80);
        backend.set_ac_dc(scheme_balanced, GUID_IDLEPROMOTE, 100, 40);
        backend.set_ac_dc(scheme_balanced, GUID_IDLEDEMOTE, 100, 20);
        backend.set_default_ac(scheme_balanced, GUID_IDLEPROMOTE, 60);
        backend.set_default_ac(scheme_balanced, GUID_IDLEDEMOTE, 40);

        let rollback_path = temp_dir.path().join("recovery").join("cpu_epp_rollback.json");
        let legacy_path = temp_dir
            .path()
            .join("recovery")
            .join("backups")
            .join("cpu_power_snapshot.json");

        CpuEppRollbackSnapshot {
            active_scheme_guid: scheme_balanced.to_string(),
            original_perfepp_ac: 55,
            original_perfepp1_ac: Some(33),
            applied_at: 1_765_000_000,
            pid: Some(9090),
        }
        .save_to_file(&rollback_path)
        .unwrap();

        // Caso 3.1: cs2.exe ainda rodando -> preserva EPP=0 e rollback_path, mas remove lock legado de idle=100%
        let running_res = recover_cpu_epp_on_startup_with_backend(
            &backend,
            &rollback_path,
            &legacy_path,
            true,
        )
        .unwrap();
        check!(
            "Startup com cs2.exe ativo mantém snapshot EPP=0 e limpa idle=100% legado",
            running_res
                == CpuEppRecoveryOutcome::KeptActiveGameRunning {
                    pid: Some(9090),
                    legacy_cleaned: true,
                }
                && rollback_path.exists()
                && backend.get_ac(scheme_balanced, GUID_PERFEPP) == Some(0)
                && backend.get_ac(scheme_balanced, GUID_IDLEPROMOTE) == Some(60)
                && backend.get_ac(scheme_balanced, GUID_IDLEDEMOTE) == Some(40),
            format!("{running_res:?}")
        );

        // Caso 3.2: erro no rollback (AccessDenied) preserva JSON sem apagar
        backend
            .write_errors
            .borrow_mut()
            .insert(GUID_PERFEPP, MockErrorKind::AccessDenied);
        let denied_res = recover_cpu_epp_on_startup_with_backend(
            &backend,
            &rollback_path,
            &legacy_path,
            false,
        );
        check!(
            "Erro AccessDenied durante recovery NÃO apaga snapshot pendente",
            matches!(
                denied_res,
                Err(TweakError::WindowsApi(WindowsApiError::AccessDenied))
            ) && rollback_path.exists(),
            format!("{denied_res:?}")
        );
        backend.write_errors.borrow_mut().remove(&GUID_PERFEPP);

        // Caso 3.3: cs2.exe fechado -> rollback automático imediato no startup e limpeza do JSON
        let recovered_res = recover_cpu_epp_on_startup_with_backend(
            &backend,
            &rollback_path,
            &legacy_path,
            false,
        )
        .unwrap();
        check!(
            "Startup com cs2.exe fechado executa rollback automático e apaga JSON",
            recovered_res
                == CpuEppRecoveryOutcome::RecoveredOnStartup {
                    scheme_guid: scheme_balanced.to_string(),
                    restored_perfepp_ac: 55,
                    restored_perfepp1_ac: Some(33),
                    legacy_cleaned: false,
                }
                && !rollback_path.exists()
                && backend.get_ac(scheme_balanced, GUID_PERFEPP) == Some(55)
                && backend.get_ac(scheme_balanced, GUID_PERFEPP1) == Some(33),
            format!("{recovered_res:?}")
        );
    }

    // -------------------------------------------------------------------------
    // [4] TOLERÂNCIA A FALHA: HARDWARE SEM PERFEPP1
    // -------------------------------------------------------------------------
    println!("\n[4] TOLERÂNCIA A FALHA COM PERFEPP1 AUSENTE / NÃO SUPORTADO");
    {
        // Modo 1: PERFEPP1 ausente no plano (read_ac_value retorna Ok(None))
        {
            let backend = MockPowerBackend::new(scheme_balanced);
            backend.set_ac_dc(scheme_balanced, GUID_PERFEPP, 50, 75);

            let rollback_path = temp_dir
                .path()
                .join("no_epp1_absent")
                .join("cpu_epp_rollback.json");
            let apply_res = apply_cpu_epp_session_with_backend(&backend, &rollback_path, None);
            let status = get_cpu_power_status_with_backend(&backend).unwrap();
            let snap = CpuEppRollbackSnapshot::load_from_file(&rollback_path).unwrap();
            let rb_res = rollback_cpu_epp_session_with_backend(&backend, &rollback_path);
            check!(
                "Modo 1 — PERFEPP1 ausente (Ok(None)): apply e rollback de PERFEPP sucedem",
                apply_res.is_ok()
                    && status.perf_epp_ac == Some(0)
                    && !status.is_perf_epp1_supported()
                    && status.is_epp_optimized()
                    && snap.original_perfepp1_ac.is_none()
                    && matches!(rb_res, Ok(true))
                    && backend.get_ac(scheme_balanced, GUID_PERFEPP) == Some(50)
                    && !rollback_path.exists(),
                format!("apply={apply_res:?}, rb={rb_res:?}")
            );
        }

        // Modo 2: PERFEPP1 falha na leitura com erro não suportado (Win32 error 50 / RegistryNotFound)
        for (label, err_kind) in [
            ("Win32 error 50 (Unsupported)", MockErrorKind::Unsupported50),
            ("RegistryNotFound", MockErrorKind::RegistryNotFound),
        ] {
            let backend = MockPowerBackend::new(scheme_balanced);
            backend.set_ac_dc(scheme_balanced, GUID_PERFEPP, 50, 75);
            backend
                .read_errors
                .borrow_mut()
                .insert(GUID_PERFEPP1, err_kind);

            let rollback_path = temp_dir
                .path()
                .join(format!("no_epp1_read_{}", label.replace(' ', "_")))
                .join("cpu_epp_rollback.json");
            let apply_res = apply_cpu_epp_session_with_backend(&backend, &rollback_path, None);
            let status = get_cpu_power_status_with_backend(&backend).unwrap();
            let rb_res = rollback_cpu_epp_session_with_backend(&backend, &rollback_path);
            check!(
                format!("Modo 2 — Leitura PERFEPP1 não suportada ({label})"),
                apply_res.is_ok()
                    && status.perf_epp_ac == Some(0)
                    && !status.is_perf_epp1_supported()
                    && status.is_epp_optimized()
                    && matches!(rb_res, Ok(true))
                    && backend.get_ac(scheme_balanced, GUID_PERFEPP) == Some(50)
                    && !rollback_path.exists(),
                format!("apply={apply_res:?}, rb={rb_res:?}")
            );
        }

        // Modo 3: PERFEPP1 presente na leitura (Some(33)), mas falha na escrita com Win32 error 50 / RegistryNotFound
        for (label, err_kind) in [
            ("Win32 error 50 (Unsupported)", MockErrorKind::Unsupported50),
            ("RegistryNotFound", MockErrorKind::RegistryNotFound),
        ] {
            let backend = MockPowerBackend::new(scheme_balanced);
            backend.set_ac_dc(scheme_balanced, GUID_PERFEPP, 50, 75);
            backend.set_ac_dc(scheme_balanced, GUID_PERFEPP1, 33, 80);
            backend
                .write_errors
                .borrow_mut()
                .insert(GUID_PERFEPP1, err_kind);

            let rollback_path = temp_dir
                .path()
                .join(format!("no_epp1_write_{}", label.replace(' ', "_")))
                .join("cpu_epp_rollback.json");
            let apply_res = apply_cpu_epp_session_with_backend(&backend, &rollback_path, None);
            let rb_res = rollback_cpu_epp_session_with_backend(&backend, &rollback_path);
            check!(
                format!("Modo 3 — Escrita PERFEPP1 não suportada ({label}) com read=Some(33)"),
                apply_res.is_ok()
                    && matches!(rb_res, Ok(true))
                    && backend.get_ac(scheme_balanced, GUID_PERFEPP) == Some(50)
                    && backend.get_ac(scheme_balanced, GUID_PERFEPP1) == Some(33)
                    && !rollback_path.exists(),
                format!("apply={apply_res:?}, rb={rb_res:?}")
            );
        }
    }

    // -------------------------------------------------------------------------
    // [5] INTEGRIDADE DE JSON / COMPATIBILIDADE SERDE(DEFAULT) & CONTROLLER
    // -------------------------------------------------------------------------
    println!("\n[5] INTEGRIDADE DE JSON, CORROMPIMENTO E CONTROLADOR DE SESSÃO");
    {
        let partial_path = temp_dir.path().join("partial_snapshot.json");
        fs::write(
            &partial_path,
            format!("{{\"active_scheme_guid\":\"{scheme_balanced}\",\"original_perfepp_ac\":70}}"),
        )
        .unwrap();
        let partial = CpuEppRollbackSnapshot::load_from_file(&partial_path).unwrap();
        check!(
            "JSON parcial sem pid/applied_at carrega com #[serde(default)]",
            partial.original_perfepp_ac == 70
                && partial.original_perfepp1_ac.is_none()
                && partial.applied_at == 0
                && partial.pid.is_none(),
            format!("{partial:?}")
        );

        let corrupt_path = temp_dir.path().join("corrupt.json");
        fs::write(&corrupt_path, "{ broken json").unwrap();
        let legacy_path = temp_dir.path().join("unused_legacy.json");
        let backend = MockPowerBackend::new(scheme_balanced);
        backend.set_ac_dc(scheme_balanced, GUID_PERFEPP, 50, 50);

        let corrupt_recovery = recover_cpu_epp_on_startup_with_backend(
            &backend,
            &corrupt_path,
            &legacy_path,
            false,
        )
        .unwrap();
        check!(
            "Arquivo JSON corrompido não causa panic no startup recovery",
            corrupt_recovery == CpuEppRecoveryOutcome::NothingToRecover { legacy_cleaned: false }
                && backend.get_ac(scheme_balanced, GUID_PERFEPP) == Some(50),
            format!("{corrupt_recovery:?}")
        );

        let ctrl = CpuEppSessionController::with_paths(
            temp_dir.path().join("ctrl_missing.json"),
            temp_dir.path().join("ctrl_legacy.json"),
        );
        check!(
            "CpuEppSessionController inicia Idle e faz end_session no-op seguro",
            ctrl.current_state() == CpuEppLifecycleState::Idle
                && !ctrl.has_pending_rollback()
                && !ctrl.end_session().unwrap(),
            format!("state={:?}", ctrl.current_state())
        );
    }

    println!("\n================================================================================");
    println!(
        "     RESULTADO FINAL: {} testes executados | {} APROVADOS | {} FALHAS",
        total_tests, passed_tests, failed_tests
    );
    println!("================================================================================");

    if failed_tests > 0 {
        std::process::exit(1);
    }
}
