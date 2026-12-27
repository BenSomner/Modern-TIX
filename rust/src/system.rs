//! Small questions the clock asks Windows: the time, screens, theme and version.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;
use windows_sys::core::{PCWSTR, w};

use crate::settings::ThemeChoice;

pub fn local_time() -> SYSTEMTIME {
    unsafe {
        let mut now = zeroed();
        GetLocalTime(&mut now);
        now
    }
}

/// The time as text, in the user's own language.
pub fn time_text(time: &SYSTEMTIME, use_24_hour: bool) -> String {
    let format = if use_24_hour {
        w!("HH:mm")
    } else {
        w!("h:mm tt")
    };
    let mut text = [0u16; 32];
    let size = text.len() as i32;
    let length = unsafe { GetTimeFormatEx(null(), 0, time, format, text.as_mut_ptr(), size) };
    from_wide(&text, length)
}

pub fn date_text(time: &SYSTEMTIME) -> String {
    let mut text = [0u16; 64];
    let (format, size) = (w!("dddd d MMMM"), text.len() as i32);
    let length =
        unsafe { GetDateFormatEx(null(), 0, time, format, text.as_mut_ptr(), size, null()) };
    from_wide(&text, length)
}

/// Text from a buffer Windows has filled, where the length includes the final zero.
fn from_wide(buffer: &[u16], length: i32) -> String {
    String::from_utf16_lossy(&buffer[..(length - 1).max(0) as usize])
}

/// Copies text into a fixed-size buffer for Windows, cutting it short if need be.
pub fn copy_wide(text: &str, buffer: &mut [u16]) {
    buffer.fill(0);
    let room = buffer.len() - 1;
    for (slot, unit) in buffer[..room].iter_mut().zip(text.encode_utf16()) {
        *slot = unit;
    }
}

pub fn monitor_scale(window: HWND) -> f64 {
    f64::from(unsafe { GetDpiForWindow(window) }.max(96)) / 96.0
}

pub fn window_rect(window: HWND) -> RECT {
    unsafe {
        let mut rect = zeroed();
        GetWindowRect(window, &mut rect);
        rect
    }
}

/// The space not taken by the taskbar on the monitor nearest to a rectangle.
pub fn work_area(POINT { x, y }: POINT, width: i32, height: i32) -> RECT {
    unsafe {
        let rect = RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..zeroed()
        };
        GetMonitorInfoW(MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST), &mut info);
        info.rcWork
    }
}

pub fn keep_on_screen(position: POINT, width: i32, height: i32) -> POINT {
    let area = work_area(position, width, height);
    POINT {
        x: position.x.min(area.right - width).max(area.left),
        y: position.y.min(area.bottom - height).max(area.top),
    }
}

pub fn is_dark(theme: ThemeChoice) -> bool {
    match theme {
        ThemeChoice::Dark => true,
        ThemeChoice::Light => false,
        ThemeChoice::System => !personalisation(w!("AppsUseLightTheme")),
    }
}

/// Whether "Transparency effects" is on in Windows Settings.
pub fn transparency_effects() -> bool {
    personalisation(w!("EnableTransparency"))
}

/// One of the on/off choices from the Personalisation page in Windows Settings, which are on by default.
fn personalisation(name: PCWSTR) -> bool {
    let mut value: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            name,
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        );
    }
    value != 0
}

pub fn windows_build() -> u32 {
    unsafe {
        let mut version = zeroed();
        RtlGetVersion(&mut version);
        version.dwBuildNumber
    }
}

/// Makes right-click menus dark or light. Windows has no official call for this, but its own apps have
/// used this pair since Windows 10 1903. If they ever go, the menus just stay light.
pub fn set_menu_theme(dark: bool) {
    const FIRST_BUILD_WITH_DARK_MENUS: u32 = 18362;
    const SET_PREFERRED_APP_MODE: usize = 135;
    const FLUSH_MENU_THEMES: usize = 136;
    const FORCE_DARK: i32 = 2;
    const FORCE_LIGHT: i32 = 3;

    if windows_build() < FIRST_BUILD_WITH_DARK_MENUS {
        return;
    }
    unsafe {
        let library = LoadLibraryExW(w!("uxtheme.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if library.is_null() {
            return;
        }
        let find = |ordinal: usize| GetProcAddress(library, ordinal as *const u8);
        if let (Some(set_mode), Some(flush)) =
            (find(SET_PREFERRED_APP_MODE), find(FLUSH_MENU_THEMES))
        {
            type Found = unsafe extern "system" fn() -> isize;
            let set_mode: unsafe extern "system" fn(i32) -> i32 =
                std::mem::transmute::<Found, _>(set_mode);
            let flush: unsafe extern "system" fn() = std::mem::transmute::<Found, _>(flush);
            set_mode(if dark { FORCE_DARK } else { FORCE_LIGHT });
            flush();
        }
    }
}

/// The exe itself, which holds the icon.
pub fn instance() -> *mut c_void {
    unsafe { GetModuleHandleW(null()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_cut_to_fit() {
        let mut buffer = [1u16; 4];
        copy_wide("clock", &mut buffer);
        assert_eq!(buffer, [99, 108, 111, 0]);
    }

    #[test]
    fn formats_24_hour_time() {
        let time = SYSTEMTIME {
            wHour: 7,
            wMinute: 5,
            ..unsafe { zeroed() }
        };
        assert_eq!(time_text(&time, true), "07:05");
        assert!(time_text(&time, false).starts_with("7:05"));
    }

    #[test]
    fn finds_the_real_windows_version() {
        assert!(windows_build() >= 10240);
    }
}
