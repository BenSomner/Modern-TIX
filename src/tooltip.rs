//! The time and date shown when hovering over the clock.

use std::mem::{size_of, zeroed};
use std::ptr::null;

use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PWSTR, w};

use crate::system::{copy_wide, instance};

/// Asks for the text each time it's shown, rather than keeping a copy.
const ASK_FOR_TEXT: PWSTR = -1isize as PWSTR;
/// Wide enough for any date, and having a limit at all is what allows a second line.
const MAX_WIDTH: LPARAM = 600;

pub struct Tooltip {
    window: HWND,
}

impl Tooltip {
    pub fn new(clock: HWND) -> Self {
        unsafe {
            // Also makes sure the tooltip window class is loaded.
            InitCommonControls();
            let window = CreateWindowExW(
                WS_EX_TOPMOST,
                TOOLTIPS_CLASSW,
                null(),
                WS_POPUP | TTS_NOPREFIX | TTS_ALWAYSTIP,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                clock,
                std::ptr::null_mut(),
                instance(),
                null(),
            );
            let tool = TTTOOLINFOW {
                cbSize: size_of::<TTTOOLINFOW>() as u32,
                uFlags: TTF_IDISHWND | TTF_SUBCLASS,
                hwnd: clock,
                uId: clock as usize,
                lpszText: ASK_FOR_TEXT,
                ..zeroed()
            };
            SendMessageW(window, TTM_ADDTOOLW, 0, &raw const tool as LPARAM);
            SendMessageW(window, TTM_SETMAXTIPWIDTH, 0, MAX_WIDTH);
            Self { window }
        }
    }

    pub fn configure(&self, enabled: bool, dark: bool) {
        let theme = if dark {
            w!("DarkMode_Explorer")
        } else {
            w!("Explorer")
        };
        unsafe {
            SendMessageW(self.window, TTM_ACTIVATE, WPARAM::from(enabled), 0);
            SetWindowTheme(self.window, theme, null());
        }
    }
}

/// Answers the tooltip's request for text. `request` is the WM_NOTIFY message's lparam.
pub fn answer(request: LPARAM, text: &str) {
    unsafe {
        let request = &mut *(request as *mut NMTTDISPINFOW);
        copy_wide(text, &mut request.szText);
        request.lpszText = request.szText.as_mut_ptr();
    }
}
