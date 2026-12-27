//! The right-click menus on the clock and its tray icon.

use std::mem::zeroed;
use std::ptr::null;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PCWSTR, w};

use crate::clock::Clock;
use crate::window::with_clock;

// Item numbers. Intervals and rotations carry their value on top of a base.
const TWENTY_FOUR_HOUR: usize = 1;
const TOPMOST: usize = 2;
const LOCK: usize = 3;
const CLICK_THROUGH: usize = 4;
const SHOW_OR_HIDE: usize = 5;
const EXIT: usize = 6;
const SETTINGS: usize = 7;
const ABOUT: usize = 8;
const INTERVAL: usize = 1000;
const ROTATE: usize = 2000;

/// A menu being put together.
struct Menu(HMENU);

impl Menu {
    fn new() -> Self {
        Self(unsafe { CreatePopupMenu() })
    }

    fn item(&self, id: usize, label: PCWSTR, ticked: bool) {
        let flags = if ticked { MF_CHECKED } else { MF_STRING };
        unsafe { AppendMenuW(self.0, flags, id, label) };
    }

    fn submenu(&self, label: PCWSTR, menu: Self) {
        unsafe { AppendMenuW(self.0, MF_POPUP, menu.0 as usize, label) };
    }

    fn separator(&self) {
        unsafe { AppendMenuW(self.0, MF_SEPARATOR, 0, null()) };
    }

    /// Shows the menu at the mouse pointer and waits for a choice, which is 0 if there wasn't one.
    fn choose(self, window: HWND) -> usize {
        unsafe {
            let mut cursor = zeroed();
            GetCursorPos(&mut cursor);
            // Without this the menu doesn't close when you click elsewhere.
            SetForegroundWindow(window);
            let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON;
            let chosen = TrackPopupMenu(self.0, flags, cursor.x, cursor.y, 0, window, null());
            // This also destroys its submenus.
            DestroyMenu(self.0);
            chosen as usize
        }
    }
}

pub fn show_for_clock(window: HWND) {
    let menu = Menu::new();
    with_clock(|clock| {
        let settings = &clock.settings;
        let interval = Menu::new();
        for (label, seconds) in [
            (w!("Every second"), 1),
            (w!("Every 4 seconds"), 4),
            (w!("Every minute"), 60),
        ] {
            let ticked = settings.update_interval_seconds == seconds;
            interval.item(INTERVAL + seconds as usize, label, ticked);
        }
        let rotate = Menu::new();
        for (label, degrees) in [
            (w!("Normal"), 0),
            (w!("90° clockwise"), 90),
            (w!("180°"), 180),
            (w!("90° anticlockwise"), 270),
        ] {
            rotate.item(
                ROTATE + degrees as usize,
                label,
                settings.rotation == degrees,
            );
        }
        menu.item(TWENTY_FOUR_HOUR, w!("24-hour time"), settings.use24_hour);
        menu.submenu(w!("Change pattern"), interval);
        menu.submenu(w!("Rotate"), rotate);
        menu.separator();
        menu.item(TOPMOST, w!("Always on top"), settings.always_on_top);
        menu.item(LOCK, w!("Lock position"), settings.lock_position);
        // Click-through is deliberately left out: once it's on, this menu can't be reached to undo it,
        // so it's only offered in settings and the tray menu.
        menu.separator();
        menu.item(SETTINGS, w!("Settings…"), false);
        menu.item(ABOUT, w!("About"), false);
        menu.item(SHOW_OR_HIDE, w!("Hide"), false);
        menu.item(EXIT, w!("Exit"), false);
    });
    act(window, menu.choose(window));
}

pub fn show_for_tray(window: HWND) {
    let menu = Menu::new();
    with_clock(|clock| {
        let show_or_hide = if clock.is_visible() {
            w!("Hide clock")
        } else {
            w!("Show clock")
        };
        let settings = &clock.settings;
        menu.item(SHOW_OR_HIDE, show_or_hide, false);
        menu.item(TOPMOST, w!("Always on top"), settings.always_on_top);
        menu.item(CLICK_THROUGH, w!("Click-through"), settings.click_through);
        menu.separator();
        menu.item(SETTINGS, w!("Settings…"), false);
        menu.separator();
        menu.item(EXIT, w!("Exit"), false);
    });
    act(window, menu.choose(window));
}

fn act(window: HWND, chosen: usize) {
    match chosen {
        0 => {}
        EXIT => unsafe {
            DestroyWindow(window);
        },
        SHOW_OR_HIDE => with_clock(Clock::toggle_visibility),
        SETTINGS | ABOUT => with_clock(|clock| clock.open_settings(chosen == ABOUT)),
        _ => with_clock(|clock| {
            clock.change(|settings| match chosen {
                TWENTY_FOUR_HOUR => settings.use24_hour = !settings.use24_hour,
                TOPMOST => settings.always_on_top = !settings.always_on_top,
                LOCK => settings.lock_position = !settings.lock_position,
                CLICK_THROUGH => settings.click_through = !settings.click_through,
                ROTATE.. => settings.rotation = (chosen - ROTATE) as i32,
                INTERVAL.. => settings.update_interval_seconds = (chosen - INTERVAL) as u32,
                _ => {}
            });
        }),
    }
}
