//! Keeps the clock and its settings window in step. They run separately and share the settings file, so
//! all they need to tell each other is when to look at it again.

use std::ptr::null;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_APP};
use windows_sys::core::{PCWSTR, w};

/// Starts the app as the settings window, followed by the clock's process number.
pub const SETTINGS_WINDOW_ARG: &str = "--settings-window";
/// Added after that to open it at the About tab.
pub const ABOUT_ARG: &str = "--about";

pub const CLOCK_CLASS: PCWSTR = w!("ModernTIX.Clock");
pub const WM_RELOAD: u32 = WM_APP + 2;

// What the clock can tell the settings window.
pub const CHANGED: PCWSTR = w!("Local\\ModernTIX.SettingsChanged");
pub const SHOW: PCWSTR = w!("Local\\ModernTIX.ShowSettings");
pub const SHOW_ABOUT: PCWSTR = w!("Local\\ModernTIX.ShowAbout");

/// Makes one of the events above, or opens it if the other side already has.
pub fn event(name: PCWSTR) -> HANDLE {
    unsafe { CreateEventW(null(), 0, 0, name) }
}

/// Does nothing if the settings window isn't open, as the event goes as soon as nobody is using it.
pub fn tell_settings_window(what: PCWSTR) {
    unsafe {
        let event = event(what);
        SetEvent(event);
        CloseHandle(event);
    }
}

pub fn tell_clock_to_reload() {
    unsafe {
        let clock = FindWindowW(CLOCK_CLASS, null());
        if !clock.is_null() {
            PostMessageW(clock, WM_RELOAD, 0, 0);
        }
    }
}
