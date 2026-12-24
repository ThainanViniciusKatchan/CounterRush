use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteamNotReadyReason {
    ExecutableNotFound,
    ProcessNotStarted,
    ClientNotInitialized,
    UserNotLoggedIn,
}

fn format_steam_not_ready_pt_br(reason: SteamNotReadyReason, timeout_secs: u64) -> String {
    match reason {
        SteamNotReadyReason::ExecutableNotFound => {
            "Executável da Steam não encontrado. Verifique se a Steam está instalada corretamente."
                .to_string()
        }
        SteamNotReadyReason::ProcessNotStarted => {
            format!("A Steam não iniciou em até {timeout_secs}s. Abra a Steam manualmente e tente novamente.")
        }
        SteamNotReadyReason::ClientNotInitialized => {
            format!("A Steam iniciou, mas não concluiu a inicialização dos serviços em até {timeout_secs}s. Aguarde eventuais atualizações da Steam e tente novamente.")
        }
        SteamNotReadyReason::UserNotLoggedIn => {
            format!("A Steam abriu, mas não confirmou uma sessão de usuário ativa em até {timeout_secs}s. Faça login na Steam e tente novamente.")
        }
    }
}

#[derive(Error, Debug)]
pub enum WindowsApiError {
    #[error("Falha ao executar comando do sistema: {0}")]
    ExecutionFailed(String),
    #[error("Acesso negado. Privilégios de Administrador são necessários.")]
    AccessDenied,
    #[error("Chave ou valor do Registro não encontrado: {0}")]
    RegistryNotFound(String),
    #[error("{}", format_steam_not_ready_pt_br(*.reason, *.timeout_secs))]
    SteamNotReady {
        reason: SteamNotReadyReason,
        timeout_secs: u64,
    },
    #[error("Operação cancelada pelo usuário.")]
    OperationCancelled,
    #[error("Erro de I/O: {0}")]
    Io(#[from] std::io::Error),
}

pub mod launcher;
pub use launcher::{
    check_downloading_dir_has_730, ensure_steam_running, ensure_steam_running_cancellable,
    evaluate_steam_readiness, get_cs2_download_validation_status,
    get_cs2_download_validation_status_for_paths, get_steam_downloading_dirs,
    get_steam_downloading_dirs_from_base, inspect_downloading_dir_730,
    is_cs2_downloading_or_updating, launch_cs2, launch_cs2_economico, launch_cs2_intermediario,
    launch_cs2_potente, launch_cs2_with_args, launch_cs2_with_args_slice,
    launch_cs2_with_args_slice_cancellable, launch_on_interactive_desktop, probe_steam_readiness,
    shell_execute, wait_for_steam_ready_with_probe, DownloadingDirCheckResult,
    SteamReadinessState, DEFAULT_STEAM_READY_POLL_INTERVAL, DEFAULT_STEAM_READY_TIMEOUT,
};

pub mod steamcmd;
pub use steamcmd::{
    check_bootstrap_log_file, check_content_log_file, check_steamcmd_logs_in_dir,
    get_running_steamcmd_processes, is_command_line_updating_app, monitor_child_stdout,
    parse_bootstrap_log_lines, parse_content_log_lines, parse_steamcmd_stdout_line,
    DownloadActivityState, SteamCmdClient, SteamCmdLogStatus, SteamCmdProcessInfo,
    SteamCmdStdoutEvent, SteamCmdUpdateSummary, CS2_APP_ID, DEFAULT_STEAMCMD_DIR,
};

pub mod powershell;
pub use powershell::{run_powershell, run_powershell_script};

pub mod process;
pub use process::{is_process_running, wait_for_process};

pub mod hardware;
pub use hardware::{detect_hardware, get_cpu_physical_cores, CpuInfo, GpuInfo, HardwareInfo, RamInfo};

pub mod memory;
pub use memory::empty_standby_list;

pub mod clipboard;
pub use clipboard::set_clipboard_text;

pub mod dialog;
pub use dialog::{open_folder, open_folder_and_select_file, pick_folder_dialog};

pub mod security;
pub use security::{is_elevated, relaunch_as_admin};

pub mod scheduler;
pub use scheduler::{create_logon_task, delete_task, is_task_registered, DEFAULT_STARTUP_TASK_NAME};

pub mod steam_monitor;
pub use steam_monitor::{
    get_foreground_process_id, get_process_id_by_name, get_process_ids_by_name,
    get_steam_active_process_info, get_steam_running_app_id, has_visible_window_for_pid,
    is_cs2_process_running_win32, is_cs2_window_ready_win32, is_pid_alive,
    is_steam_app_running_in_registry, resolve_steam_install_path_from_registry, RegistryWatcher,
    SteamActiveProcessInfo, SteamGameLaunchEvent, SteamGameProcessLogWatcher,
};

pub mod single_instance;
pub use single_instance::{
    acquire_single_instance, notify_existing_instance, SingleInstanceGuard, SingleInstanceOutcome,
    DEFAULT_SINGLE_INSTANCE_ID,
};

pub mod updater;
pub use updater::{
    build_msi_upgrade_powershell_script, is_installed_via_msi, resolve_post_msi_relaunch_exe,
    spawn_msi_upgrade_and_relaunch,
};

pub mod audio_loopback;
pub use audio_loopback::{AudioLoopbackInfo, AudioLoopbackPipe};

pub mod job_object;
pub use job_object::{is_file_exclusively_unlocked, JobObjectGuard};

pub mod power;
pub use power::{
    get_active_power_scheme, read_ac_default_index, read_ac_value_index, read_dc_value_index,
    set_active_power_scheme, write_ac_value_index, Guid, GUID_IDLEDEMOTE, GUID_IDLEPROMOTE,
    GUID_PERFEPP, GUID_PERFEPP1, GUID_SUB_PROCESSOR, GUID_TYPICAL_POWER_SAVINGS,
};
