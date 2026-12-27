//! Modern TIX: a modern Windows take on the TIX LED clock.

#![windows_subsystem = "windows"]
// The exe is named the way people see it.
#![allow(non_snake_case)]

mod backdrop;
mod canvas;
mod clock;
mod full_screen;
mod link;
mod menu;
mod presets;
mod render;
mod settings;
mod settings_window;
mod startup;
mod system;
mod tix_time;
mod tooltip;
mod tray;
mod window;

use std::mem::zeroed;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

fn main() {
    // Started by the clock to show its settings window.
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments
        .first()
        .is_some_and(|first| first == link::SETTINGS_WINDOW_ARG)
    {
        settings_window::run(&arguments[1..]);
        return;
    }

    unsafe {
        // The same names as version 1, so only one of the two runs at a time. They share a settings file
        // and would overwrite each other's changes.
        let _single = CreateMutexW(null(), 0, w!("Local\\ModernTIX.SingleInstance"));
        let already_running = GetLastError() == ERROR_ALREADY_EXISTS;
        let show_event = CreateEventW(null(), 0, 0, w!("Local\\ModernTIX.Show"));
        if already_running {
            // Ask that copy to show itself, then quit.
            SetEvent(show_event);
            return;
        }

        startup::refresh_path();
        window::open(settings::Settings::load().unwrap_or_default());
        run(show_event);
        window::close();
    }
}

/// Handles messages until the clock closes, and shows the clock if another copy is started.
unsafe fn run(show_event: HANDLE) {
    unsafe {
        let mut message = zeroed();
        loop {
            let woken_by = MsgWaitForMultipleObjectsEx(
                1,
                &show_event,
                INFINITE,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            if woken_by == WAIT_OBJECT_0 {
                window::with_clock(clock::Clock::show);
            }
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if message.message == WM_QUIT {
                    return;
                }
                DispatchMessageW(&message);
            }
        }
    }
}
