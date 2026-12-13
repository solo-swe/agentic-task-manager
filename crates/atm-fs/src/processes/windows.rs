//! atm's standard handles kept from a process it starts detached on Windows ([`super::start`], T-480).
#![allow(unsafe_code)]

use windows_sys::Win32::Foundation::{
    GetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, SetHandleInformation,
};
use windows_sys::Win32::System::Console::{
    GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
};

/// Mark atm's standard handles not inheritable; returns those that were, to restore.
pub fn stop_inheriting() -> Vec<HANDLE> {
    let mut were = Vec::new();
    for which in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: GetStdHandle takes one of the three constants above and returns this process's handle for it, or
        // null or INVALID_HANDLE_VALUE, which are skipped; GetHandleInformation and SetHandleInformation only read and
        // change that handle's flags, and `flags` outlives the call that writes it
        unsafe {
            let handle = GetStdHandle(which);
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                continue;
            }
            let mut flags = 0u32;
            if GetHandleInformation(handle, &raw mut flags) != 0
                && flags & HANDLE_FLAG_INHERIT != 0
                && SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) != 0
            {
                were.push(handle);
            }
        }
    }
    were
}

/// Make the handles inheritable again, for atm's own children afterwards (git, with atm's stderr).
pub fn restore(handles: &[HANDLE]) {
    for &handle in handles {
        // SAFETY: a handle stop_inheriting just took from GetStdHandle; only its inherit flag changes
        unsafe {
            SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT);
        }
    }
}
