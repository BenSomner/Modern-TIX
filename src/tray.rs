//! Notification-area icon: left-click shows or hides the clock, right-click opens a menu.

use std::mem::{size_of, zeroed};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::system::{copy_wide, instance};
use crate::window::WM_TRAY;

/// The icon's number in the exe, given to it by winresource.
const ICON: usize = 1;

pub struct TrayIcon {
    data: NOTIFYICONDATAW,
}

impl TrayIcon {
    pub fn new(window: HWND) -> Self {
        let mut data = unsafe {
            NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: window,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
                uCallbackMessage: WM_TRAY,
                hIcon: LoadImageW(
                    instance(),
                    ICON as *const u16,
                    IMAGE_ICON,
                    GetSystemMetrics(SM_CXSMICON),
                    GetSystemMetrics(SM_CYSMICON),
                    LR_SHARED,
                ),
                ..zeroed()
            }
        };
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        copy_wide("Modern TIX", &mut data.szTip);
        let icon = Self { data };
        icon.add();
        icon
    }

    /// Also needed when Explorer restarts, as it forgets every icon.
    pub fn add(&self) {
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &self.data);
            Shell_NotifyIconW(NIM_SETVERSION, &self.data);
        }
    }

    /// Hovering the icon shows the time as well.
    pub fn set_time(&mut self, time: &str) {
        copy_wide(&format!("Modern TIX – {time}"), &mut self.data.szTip);
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.data) };
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data) };
    }
}
