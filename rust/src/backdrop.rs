//! Acrylic and Mica backgrounds on Windows 11.

use std::ffi::c_void;
use std::mem::size_of;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::UI::Controls::MARGINS;

use crate::settings::{BackdropChoice, Settings};
use crate::system::windows_build;

/// System backdrops arrived in Windows 11 22H2.
const FIRST_BUILD_WITH_BACKDROPS: u32 = 22621;

/// Whether to use a backdrop. Click-through only works on a transparent window, which can't have one, so
/// the clock falls back to its solid background while that's on.
pub fn wanted(settings: &Settings) -> bool {
    settings.backdrop != BackdropChoice::Solid && !settings.click_through && supported()
}

fn supported() -> bool {
    // Lets a debug build draw this way on older versions, to check everything but the effect itself.
    if cfg!(debug_assertions) && std::env::var_os("MODERN_TIX_FORCE_BACKDROP").is_some() {
        return true;
    }
    windows_build() >= FIRST_BUILD_WITH_BACKDROPS
}

pub fn apply(window: HWND, backdrop: BackdropChoice, dark: bool) {
    let kind = match backdrop {
        BackdropChoice::Acrylic => DWMSBT_TRANSIENTWINDOW,
        BackdropChoice::Mica => DWMSBT_MAINWINDOW,
        BackdropChoice::Solid => DWMSBT_NONE,
    };
    set(window, DWMWA_USE_IMMERSIVE_DARK_MODE, i32::from(dark));
    set(window, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
    set(window, DWMWA_SYSTEMBACKDROP_TYPE, kind);
    // Extends the window frame over everything, which is what the backdrop is drawn on.
    let everywhere = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    unsafe { DwmExtendFrameIntoClientArea(window, &everywhere) };
}

fn set(window: HWND, attribute: DWMWINDOWATTRIBUTE, value: i32) {
    let value: *const c_void = (&raw const value).cast();
    unsafe { DwmSetWindowAttribute(window, attribute as u32, value, size_of::<i32>() as u32) };
}
