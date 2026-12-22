use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use crate::{current_exe_dir, is_workspace_cwd, join_dir, CoreError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuEppLifecycleState {
    Idle,
    Active { pid: Option<u32> },
    Reverting,
}

fn resolve_config_file_with(
    exe_dir: Option<&Path>,
    cwd: &Path,
    segments: &[&str],
) -> PathBuf {
    if let Some(dir) = exe_dir {
        if join_dir(dir, &["config"]).is_dir() {
            return join_dir(dir, segments);
        }
    }

    if is_workspace_cwd(cwd) {
        return join_dir(cwd, segments);
    }

    if let Some(dir) = exe_dir {
        return join_dir(dir, segments);
    }

    join_dir(cwd, segments)
}

pub fn resolve_cpu_epp_rollback_path_with(exe_dir: Option<&Path>, cwd: &Path) -> PathBuf {
    resolve_config_file_with(exe_dir, cwd, &["config", "cpu_epp_rollback.json"])
}

pub fn resolve_cpu_epp_rollback_path() -> PathBuf {
    resolve_cpu_epp_rollback_path_with(current_exe_dir().as_deref(), Path::new("."))
}

pub fn resolve_legacy_cpu_power_snapshot_path_with(
    exe_dir: Option<&Path>,
    cwd: &Path,
) -> PathBuf {
    resolve_config_file_with(exe_dir, cwd, &["config", "backups", "cpu_power_snapshot.json"])
}

pub fn resolve_legacy_cpu_power_snapshot_path() -> PathBuf {
    resolve_legacy_cpu_power_snapshot_path_with(current_exe_dir().as_deref(), Path::new("."))
}

fn sleep_interruptible(duration: Duration, stop_flag: &AtomicBool) -> bool {
    let chunk = Duration::from_millis(100);
    let mut elapsed = Duration::ZERO;
    while elapsed < duration {
        if stop_flag.load(Ordering::SeqCst) {
            return false;
        }
        let step = chunk.min(duration - elapsed);
        std::thread::sleep(step);
        elapsed += step;
    }
    !stop_flag.load(Ordering::SeqCst)
}

pub struct CpuEppSessionController {
    rollback_path: PathBuf,
    legacy_snapshot_path: PathBuf,
    state: Arc<RwLock<CpuEppLifecycleState>>,
    watcher_stop: Arc<AtomicBool>,
    watcher_handle: Arc<Mutex<Option<std::thread::JoinHandle<()>>>>,
}

impl CpuEppSessionController {
    pub fn new() -> Self {
        Self::with_paths(
            resolve_cpu_epp_rollback_path(),
            resolve_legacy_cpu_power_snapshot_path(),
        )
    }

    pub fn with_paths(rollback_path: PathBuf, legacy_snapshot_path: PathBuf) -> Self {
        Self {
            rollback_path,
            legacy_snapshot_path,
            state: Arc::new(RwLock::new(CpuEppLifecycleState::Idle)),
            watcher_stop: Arc::new(AtomicBool::new(false)),
            watcher_handle: Arc::new(Mutex::new(None)),
        }
    }

    pub fn rollback_path(&self) -> &Path {
        &self.rollback_path
    }

    pub fn legacy_snapshot_path(&self) -> &Path {
        &self.legacy_snapshot_path
    }

    pub fn current_state(&self) -> CpuEppLifecycleState {
        *self.state.read().unwrap()
    }

    pub fn has_pending_rollback(&self) -> bool {
        tweaks::has_pending_cpu_epp_rollback_at(&self.rollback_path)
    }

    pub fn recover_on_startup(&self) -> Result<tweaks::CpuEppRecoveryOutcome, CoreError> {
        let cs2_running = windows_api::is_cs2_process_running_win32().unwrap_or(false);
        let outcome = tweaks::recover_cpu_epp_on_startup_with_paths(
            &self.rollback_path,
            &self.legacy_snapshot_path,
            cs2_running,
        )?;

        match &outcome {
            tweaks::CpuEppRecoveryOutcome::NothingToRecover { legacy_cleaned } => {
                *self.state.write().unwrap() = CpuEppLifecycleState::Idle;
                if *legacy_cleaned {
                    eprintln!(
                        "[CounterRush] Limpeza de configuração legada de energia (IDLEPROMOTE/IDLEDEMOTE) concluída no startup."
                    );
                }
            }
            tweaks::CpuEppRecoveryOutcome::KeptActiveGameRunning {
                pid,
                legacy_cleaned,
            } => {
                *self.state.write().unwrap() = CpuEppLifecycleState::Active { pid: *pid };
                eprintln!(
                    "[CounterRush] CS2 em execução no startup (PID: {:?}); snapshot EPP preservado até o encerramento do jogo (legacy_cleaned={}).",
                    pid, legacy_cleaned
                );
            }
            tweaks::CpuEppRecoveryOutcome::RecoveredOnStartup {
                scheme_guid,
                restored_perfepp_ac,
                restored_perfepp1_ac,
                legacy_cleaned,
            } => {
                *self.state.write().unwrap() = CpuEppLifecycleState::Idle;
                eprintln!(
                    "[CounterRush] Crash recovery de EPP executado no startup: esquema={}, PERFEPP={}, PERFEPP1={:?}, legacy_cleaned={}.",
                    scheme_guid, restored_perfepp_ac, restored_perfepp1_ac, legacy_cleaned
                );
            }
        }

        Ok(outcome)
    }

    pub fn begin_session(&self, pid: Option<u32>) -> Result<(), CoreError> {
        tweaks::apply_cpu_epp_session_with_path(&self.rollback_path, pid)?;
        *self.state.write().unwrap() = CpuEppLifecycleState::Active { pid };
        Ok(())
    }

    pub fn end_session(&self) -> Result<bool, CoreError> {
        *self.state.write().unwrap() = CpuEppLifecycleState::Reverting;
        match tweaks::rollback_cpu_epp_session_with_path(&self.rollback_path) {
            Ok(reverted) => {
                *self.state.write().unwrap() = CpuEppLifecycleState::Idle;
                Ok(reverted)
            }
            Err(err) => {
                let next = if self.has_pending_rollback() {
                    CpuEppLifecycleState::Active { pid: None }
                } else {
                    CpuEppLifecycleState::Idle
                };
                *self.state.write().unwrap() = next;
                Err(CoreError::Tweak(err))
            }
        }
    }

    pub fn reset_defaults(&self) -> Result<bool, CoreError> {
        self.stop_watcher();
        let changed = tweaks::reset_cpu_power_to_defaults_with_paths(
            &self.rollback_path,
            &self.legacy_snapshot_path,
        )?;
        *self.state.write().unwrap() = CpuEppLifecycleState::Idle;
        Ok(changed)
    }

    pub fn stop_watcher(&self) {
        self.watcher_stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.watcher_handle.lock().unwrap().take() {
            let _ = handle.join();
        }
    }

    pub fn start_launched_session_watcher<F>(&self, on_applied_changed: F)
    where
        F: Fn(bool) + Send + Sync + 'static,
    {
        self.spawn_watcher_loop(true, Arc::new(on_applied_changed));
    }

    pub fn attach_running_session_watcher<F>(&self, on_applied_changed: F)
    where
        F: Fn(bool) + Send + Sync + 'static,
    {
        self.spawn_watcher_loop(false, Arc::new(on_applied_changed));
    }

    fn spawn_watcher_loop(
        &self,
        wait_for_launch: bool,
        on_applied_changed: Arc<dyn Fn(bool) + Send + Sync + 'static>,
    ) {
        self.stop_watcher();
        self.watcher_stop.store(false, Ordering::SeqCst);

        let rollback_path = self.rollback_path.clone();
        let state_arc = Arc::clone(&self.state);
        let stop_flag = Arc::clone(&self.watcher_stop);

        let handle = std::thread::Builder::new()
            .name("counterrush-epp-watcher".into())
            .spawn(move || {
                let mut active_pid: Option<u32> = None;

                if wait_for_launch {
                    let launch_start = Instant::now();
                    let launch_timeout = Duration::from_secs(90);

                    while !stop_flag.load(Ordering::SeqCst)
                        && launch_start.elapsed() < launch_timeout
                    {
                        if let Ok(Some(pid)) = windows_api::get_process_id_by_name("cs2.exe") {
                            match tweaks::apply_cpu_epp_session_with_path(&rollback_path, Some(pid)) {
                                Ok(()) => {
                                    *state_arc.write().unwrap() =
                                        CpuEppLifecycleState::Active { pid: Some(pid) };
                                    active_pid = Some(pid);
                                    on_applied_changed(true);
                                    break;
                                }
                                Err(err) => {
                                    eprintln!(
                                        "[CounterRush] Falha ao aplicar EPP ao iniciar cs2.exe (PID {pid}): {err}"
                                    );
                                    return;
                                }
                            }
                        }

                        if !sleep_interruptible(Duration::from_millis(500), &stop_flag) {
                            return;
                        }
                    }

                    if active_pid.is_none() {
                        return;
                    }
                } else {
                    active_pid = windows_api::get_process_id_by_name("cs2.exe")
                        .ok()
                        .flatten();
                }

                while !stop_flag.load(Ordering::SeqCst) {
                    if !sleep_interruptible(Duration::from_millis(1500), &stop_flag) {
                        return;
                    }

                    let pid_alive = active_pid
                        .map(windows_api::is_pid_alive)
                        .unwrap_or(false);
                    if pid_alive {
                        continue;
                    }

                    if let Ok(Some(new_pid)) = windows_api::get_process_id_by_name("cs2.exe") {
                        active_pid = Some(new_pid);
                        *state_arc.write().unwrap() =
                            CpuEppLifecycleState::Active { pid: Some(new_pid) };
                        continue;
                    }

                    *state_arc.write().unwrap() = CpuEppLifecycleState::Reverting;
                    match tweaks::rollback_cpu_epp_session_with_path(&rollback_path) {
                        Ok(_) => {
                            *state_arc.write().unwrap() = CpuEppLifecycleState::Idle;
                        }
                        Err(err) => {
                            eprintln!(
                                "[CounterRush] Erro no rollback automático de EPP após encerramento do CS2: {err}"
                            );
                            let next = if tweaks::has_pending_cpu_epp_rollback_at(&rollback_path) {
                                CpuEppLifecycleState::Active { pid: None }
                            } else {
                                CpuEppLifecycleState::Idle
                            };
                            *state_arc.write().unwrap() = next;
                        }
                    }
                    on_applied_changed(false);
                    return;
                }
            });

        if let Ok(handle) = handle {
            *self.watcher_handle.lock().unwrap() = Some(handle);
        }
    }

    pub fn shutdown(&self) {
        self.stop_watcher();
        if let Err(err) = self.end_session() {
            eprintln!("[CounterRush] Erro ao executar rollback de EPP no encerramento: {err}");
        }
    }
}

impl Default for CpuEppSessionController {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for CpuEppSessionController {
    fn drop(&mut self) {
        self.stop_watcher();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_cpu_epp_rollback_path_build_vs_workspace() {
        let exe_dir = tempfile::tempdir().unwrap();
        let sys_cwd = tempfile::tempdir().unwrap();
        assert_eq!(
            resolve_cpu_epp_rollback_path_with(Some(exe_dir.path()), sys_cwd.path()),
            exe_dir.path().join("config").join("cpu_epp_rollback.json")
        );

        let ws_cwd = tempfile::tempdir().unwrap();
        std::fs::write(ws_cwd.path().join("Cargo.toml"), "[workspace]\n").unwrap();
        assert_eq!(
            resolve_cpu_epp_rollback_path_with(Some(exe_dir.path()), ws_cwd.path()),
            ws_cwd.path().join("config").join("cpu_epp_rollback.json")
        );

        std::fs::create_dir_all(exe_dir.path().join("config")).unwrap();
        assert_eq!(
            resolve_cpu_epp_rollback_path_with(Some(exe_dir.path()), ws_cwd.path()),
            exe_dir.path().join("config").join("cpu_epp_rollback.json")
        );
    }

    #[test]
    fn test_controller_initial_state_and_noop_end_session() {
        let temp_dir = tempfile::tempdir().unwrap();
        let rollback_path = temp_dir.path().join("cpu_epp_rollback.json");
        let legacy_path = temp_dir.path().join("backups").join("cpu_power_snapshot.json");

        let controller = CpuEppSessionController::with_paths(rollback_path, legacy_path);
        assert_eq!(controller.current_state(), CpuEppLifecycleState::Idle);
        assert!(!controller.has_pending_rollback());
        assert!(!controller.end_session().unwrap());
        assert_eq!(controller.current_state(), CpuEppLifecycleState::Idle);
    }
}
