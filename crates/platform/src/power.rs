use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, LUID};
use windows::Win32::Security::{AdjustTokenPrivileges, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Enables SeShutdownPrivilege on this process token (SetSuspendState needs it).
fn enable_shutdown_privilege() -> Result<(), String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token).map_err(|e| format!("OpenProcessToken: {e}"))?;
        let mut luid = LUID::default();
        let r = LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut luid).map_err(|e| format!("LookupPrivilegeValueW: {e}")).and_then(|_| {
            let mut tp = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
            tp.Privileges[0].Luid = luid;
            tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None).map_err(|e| format!("AdjustTokenPrivileges: {e}"))?;
            // Succeeds with ERROR_NOT_ALL_ASSIGNED when the privilege is not held.
            let last = GetLastError();
            if last.0 != 0 {
                return Err(format!("AdjustTokenPrivileges: {last:?}"));
            }
            Ok(())
        });
        let _ = CloseHandle(token);
        r
    }
}

/// Puts the machine to sleep (S3) or, with `hibernate`, into hibernation. Blocks until resume.
pub fn suspend(hibernate: bool) -> Result<(), String> {
    if let Err(e) = enable_shutdown_privilege() {
        crate::log::line("power", &format!("privilege: {e}"));
    }
    if unsafe { SetSuspendState(hibernate, false, false) } {
        Ok(())
    } else {
        Err(format!("SetSuspendState({hibernate}): {:?}", unsafe { GetLastError() }))
    }
}
