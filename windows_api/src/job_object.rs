use std::path::Path;
use crate::WindowsApiError;

#[cfg(windows)]
mod win32_impl {
    use super::*;
    use std::ffi::c_void;
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;

    type HANDLE = *mut c_void;
    type BOOL = i32;
    type DWORD = u32;

    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS: DWORD = 9;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: DWORD = 0x0000_2000;
    const PROCESS_SET_QUOTA: DWORD = 0x0100;
    const PROCESS_TERMINATE: DWORD = 0x0001;
    const FILE_SHARE_READ: u32 = 0x0000_0001;

    #[repr(C)]
    #[allow(non_snake_case)]
    #[derive(Default)]
    pub(crate) struct JOBOBJECT_BASIC_LIMIT_INFORMATION {
        pub PerProcessUserTimeLimit: i64,
        pub PerJobUserTimeLimit: i64,
        pub LimitFlags: DWORD,
        pub MinimumWorkingSetSize: usize,
        pub MaximumWorkingSetSize: usize,
        pub ActiveProcessLimit: DWORD,
        pub Affinity: usize,
        pub PriorityClass: DWORD,
        pub SchedulingClass: DWORD,
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    #[derive(Default)]
    pub(crate) struct IO_COUNTERS {
        pub ReadOperationCount: u64,
        pub WriteOperationCount: u64,
        pub OtherOperationCount: u64,
        pub ReadTransferCount: u64,
        pub WriteTransferCount: u64,
        pub OtherTransferCount: u64,
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    #[derive(Default)]
    pub(crate) struct JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
        pub BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION,
        pub IoInfo: IO_COUNTERS,
        pub ProcessMemoryLimit: usize,
        pub JobMemoryLimit: usize,
        pub PeakProcessMemoryUsed: usize,
        pub PeakJobMemoryUsed: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(lpJobAttributes: *mut c_void, lpName: *const u16) -> HANDLE;

        fn SetInformationJobObject(
            hJob: HANDLE,
            JobObjectInformationClass: DWORD,
            lpJobObjectInformation: *const c_void,
            cbJobObjectInformationLength: DWORD,
        ) -> BOOL;

        fn AssignProcessToJobObject(hJob: HANDLE, hProcess: HANDLE) -> BOOL;

        fn OpenProcess(dwDesiredAccess: DWORD, bInheritHandle: BOOL, dwProcessId: DWORD) -> HANDLE;

        fn CloseHandle(hObject: HANDLE) -> BOOL;

        fn GetLastError() -> DWORD;
    }

    pub struct JobObjectGuard {
        handle: HANDLE,
    }

    unsafe impl Send for JobObjectGuard {}
    unsafe impl Sync for JobObjectGuard {}

    impl JobObjectGuard {
        pub fn new_kill_on_close() -> Result<Self, WindowsApiError> {
            let handle = unsafe { CreateJobObjectW(std::ptr::null_mut(), std::ptr::null()) };
            if handle.is_null() {
                let code = unsafe { GetLastError() };
                return Err(WindowsApiError::ExecutionFailed(format!(
                    "CreateJobObjectW falhou (erro Win32 {code})"
                )));
            }

            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

            let ok = unsafe {
                SetInformationJobObject(
                    handle,
                    JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS,
                    &info as *const _ as *const c_void,
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as DWORD,
                )
            };

            if ok == 0 {
                let code = unsafe { GetLastError() };
                unsafe {
                    CloseHandle(handle);
                }
                return Err(WindowsApiError::ExecutionFailed(format!(
                    "SetInformationJobObject falhou (erro Win32 {code})"
                )));
            }

            Ok(Self { handle })
        }

        pub fn assign_pid(&self, pid: u32) -> Result<(), WindowsApiError> {
            let process = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid) };
            if process.is_null() {
                let code = unsafe { GetLastError() };
                return Err(WindowsApiError::ExecutionFailed(format!(
                    "OpenProcess falhou para PID {pid} (erro Win32 {code})"
                )));
            }

            let ok = unsafe { AssignProcessToJobObject(self.handle, process) };
            let code = if ok == 0 { unsafe { GetLastError() } } else { 0 };
            unsafe {
                CloseHandle(process);
            }

            if ok == 0 {
                return Err(WindowsApiError::ExecutionFailed(format!(
                    "AssignProcessToJobObject falhou para PID {pid} (erro Win32 {code})"
                )));
            }

            Ok(())
        }
    }

    impl Drop for JobObjectGuard {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    CloseHandle(self.handle);
                }
                self.handle = std::ptr::null_mut();
            }
        }
    }

    pub fn is_file_exclusively_unlocked(path: &Path) -> bool {
        OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)
            .is_ok()
    }

    #[cfg(test)]
    pub(crate) fn extended_limit_info_size() -> usize {
        std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()
    }
}

#[cfg(not(windows))]
mod win32_impl {
    use super::*;

    pub struct JobObjectGuard;

    impl JobObjectGuard {
        pub fn new_kill_on_close() -> Result<Self, WindowsApiError> {
            Ok(Self)
        }

        pub fn assign_pid(&self, _pid: u32) -> Result<(), WindowsApiError> {
            Ok(())
        }
    }

    pub fn is_file_exclusively_unlocked(path: &Path) -> bool {
        path.is_file()
    }
}

pub use win32_impl::{is_file_exclusively_unlocked, JobObjectGuard};

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[cfg(all(windows, target_pointer_width = "64"))]
    #[test]
    fn test_extended_limit_info_struct_size() {
        assert_eq!(win32_impl::extended_limit_info_size(), 144);
    }

    #[test]
    fn test_job_object_creation() {
        let guard = JobObjectGuard::new_kill_on_close()
            .expect("Falha ao criar JobObjectGuard kill-on-close");
        drop(guard);
    }

    #[cfg(windows)]
    #[test]
    fn test_is_file_exclusively_unlocked_detects_open_writer() {
        let temp_dir = tempfile::tempdir().unwrap();
        let file_path = temp_dir.path().join("seg_000.ts");

        {
            let mut writer = std::fs::File::create(&file_path).unwrap();
            writer.write_all(b"partial-mpegts-chunk").unwrap();
            writer.flush().unwrap();
            assert!(
                !is_file_exclusively_unlocked(&file_path),
                "Arquivo aberto para escrita deve ser detectado como travado"
            );
        }

        assert!(
            is_file_exclusively_unlocked(&file_path),
            "Arquivo fechado deve ser detectado como desbloqueado"
        );
    }
}
