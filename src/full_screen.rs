//! Spots a full-screen game, video or presentation on the same monitor as the clock.

use std::mem::{size_of, zeroed};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::system::window_rect;

// The desktop and taskbar cover the screen too, but aren't full-screen apps.
const SHELL_CLASSES: [&str; 4] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
];

pub fn is_active(clock: HWND) -> bool {
    unsafe {
        let front = GetForegroundWindow();
        if front.is_null() {
            return false;
        }

        let mut process = 0;
        GetWindowThreadProcessId(front, &mut process);
        if process == GetCurrentProcessId() {
            return false;
        }

        let mut class = [0u16; 64];
        let length = GetClassNameW(front, class.as_mut_ptr(), class.len() as i32) as usize;
        let class = String::from_utf16_lossy(&class[..length]);
        if SHELL_CLASSES.contains(&class.as_str()) {
            return false;
        }

        let monitor = MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST);
        if monitor != MonitorFromWindow(clock, MONITOR_DEFAULTTONEAREST) {
            return false;
        }

        // A normal maximised window can cover the screen when the taskbar auto-hides, but it keeps its
        // title bar; full-screen apps that maximise themselves are borderless.
        let has_title_bar = GetWindowLongW(front, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION;
        let maximised_with_title_bar = IsZoomed(front) != 0 && has_title_bar;

        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..zeroed()
        };
        let (window, screen) = (window_rect(front), &mut info);
        if GetMonitorInfoW(monitor, screen) != 0
            && !maximised_with_title_bar
            && window.left <= screen.rcMonitor.left
            && window.top <= screen.rcMonitor.top
            && window.right >= screen.rcMonitor.right
            && window.bottom >= screen.rcMonitor.bottom
        {
            return true;
        }

        // Exclusive-mode games and presentation mode, which don't always show up as a covering window.
        let mut state = 0;
        SHQueryUserNotificationState(&mut state) == 0
            && matches!(state, QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
    }
}
