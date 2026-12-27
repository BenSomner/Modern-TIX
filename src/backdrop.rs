//! Acrylic and Mica backgrounds on Windows 11.

use std::ffi::c_void;
use std::mem::size_of;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::UI::Controls::MARGINS;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::settings::{BackdropChoice, Settings};
use crate::system::{transparency_effects, windows_build};

/// System backdrops arrived in Windows 11 22H2.
const FIRST_BUILD_WITH_BACKDROPS: u32 = 22621;

/// Whether to use a backdrop. Click-through only works on a transparent window, which can't have one, so
/// the clock falls back to its solid background while that's on.
pub fn wanted(settings: &Settings) -> bool {
    settings.backdrop != BackdropChoice::Solid
        && !settings.click_through
        && support() == Support::Ready
}

#[derive(PartialEq)]
pub enum Support {
    Ready,
    NeedsNewerWindows,
    EffectsOff,
}

pub fn support() -> Support {
    // Lets a debug build draw this way on older versions, to check everything but the effect itself.
    if cfg!(debug_assertions) && std::env::var_os("MODERN_TIX_FORCE_BACKDROP").is_some() {
        return Support::Ready;
    }
    if windows_build() < FIRST_BUILD_WITH_BACKDROPS {
        return Support::NeedsNewerWindows;
    }
    // Without effects Windows fills the window with flat grey and square corners, so the clock's own
    // background looks better. Remote sessions never have them.
    let remote = unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0;
    if remote || !transparency_effects() {
        Support::EffectsOff
    } else {
        Support::Ready
    }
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
    // The frame is what the backdrop is drawn on, so extend it over the whole window.
    extend_frame(window, -1);
    // Windows only blurs behind a window it thinks is active, which the clock hardly ever is.
    unsafe { DefWindowProcW(window, WM_NCACTIVATE, 1, 0) };
}

/// Clears the backdrop away, or it shows through behind the solid background's rounded corners.
pub fn remove(window: HWND) {
    extend_frame(window, 0);
    set(window, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE);
    set(window, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND);
}

fn extend_frame(window: HWND, size: i32) {
    let margins = MARGINS {
        cxLeftWidth: size,
        cxRightWidth: size,
        cyTopHeight: size,
        cyBottomHeight: size,
    };
    unsafe { DwmExtendFrameIntoClientArea(window, &margins) };
}

fn set(window: HWND, attribute: DWMWINDOWATTRIBUTE, value: i32) {
    let value: *const c_void = (&raw const value).cast();
    unsafe { DwmSetWindowAttribute(window, attribute as u32, value, size_of::<i32>() as u32) };
}
