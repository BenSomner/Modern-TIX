//! "Start with Windows", using the current user's Run key.

use std::io::Error;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows_sys::Win32::System::Registry::*;
use windows_sys::core::{PCWSTR, w};

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("Modern TIX");

pub fn is_enabled() -> bool {
    current().is_some()
}

pub fn set_enabled(enabled: bool) -> Result<(), Error> {
    let result = if enabled {
        let command = command();
        let size = size_of_val(command.as_slice()) as u32;
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                NAME,
                REG_SZ,
                command.as_ptr().cast(),
                size,
            )
        }
    } else {
        match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, NAME) } {
            ERROR_FILE_NOT_FOUND => ERROR_SUCCESS,
            result => result,
        }
    };
    check(result)
}

/// If the exe has moved since startup was turned on, points the entry at its new place.
pub fn refresh_path() {
    if current().is_some_and(|current| current != command()) {
        let _ = set_enabled(true);
    }
}

/// What the entry runs now, if there is one.
fn current() -> Option<Vec<u16>> {
    let mut text = vec![0u16; 1024];
    let mut size = size_of_val(text.as_slice()) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            NAME,
            RRF_RT_REG_SZ,
            null_mut(),
            text.as_mut_ptr().cast(),
            &mut size,
        )
    };
    text.truncate(size as usize / 2);
    (result == ERROR_SUCCESS).then_some(text)
}

/// This exe's path in quotes, ending with the zero Windows expects.
fn command() -> Vec<u16> {
    let exe = std::env::current_exe().unwrap_or_default();
    format!("\"{}\"\0", exe.display()).encode_utf16().collect()
}

fn check(result: WIN32_ERROR) -> Result<(), Error> {
    if result == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(Error::from_raw_os_error(result as i32))
    }
}
