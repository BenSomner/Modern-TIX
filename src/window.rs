//! The clock's window: creating it, and passing what happens to it on to the clock.

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::SystemServices::MK_CONTROL;
use windows_sys::Win32::UI::Controls::{NMHDR, TTN_GETDISPINFOW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows_sys::Win32::UI::Shell::NIN_SELECT;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use crate::clock::{Clock, FADE_TIMER, FULL_SCREEN_TIMER};
use crate::settings::Settings;
use crate::system::instance;
use crate::{link, menu, tooltip};

const WM_REFRESH: u32 = WM_APP;
pub const WM_TRAY: u32 = WM_APP + 1; // WM_APP + 2 is link::WM_RELOAD
/// The tray icon chosen with the keyboard, which windows-sys doesn't define.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

/// Sent to every window when Explorer restarts. Its number is only known once the app is running.
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

thread_local! {
    static CLOCK: RefCell<Option<Clock>> = const { RefCell::new(None) };
}

/// Runs something on the clock. While it runs the clock is borrowed, so if it causes another message that
/// also needs the clock, that second one is skipped.
pub fn with_clock(action: impl FnOnce(&mut Clock)) {
    CLOCK.with(|clock| {
        if let Ok(mut clock) = clock.try_borrow_mut()
            && let Some(clock) = clock.as_mut()
        {
            action(clock);
        }
    });
}

pub fn open(settings: Settings) {
    unsafe {
        TASKBAR_CREATED.get_or_init(|| RegisterWindowMessageW(w!("TaskbarCreated")));
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: link::CLOCK_CLASS,
            ..std::mem::zeroed()
        };
        RegisterClassW(&class);

        // A tool window stays out of the taskbar and Alt+Tab. It has to be topmost from the start, or it
        // opens underneath any other window that's always on top.
        let topmost = if settings.always_on_top {
            WS_EX_TOPMOST
        } else {
            0
        };
        let window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | topmost,
            class.lpszClassName,
            w!("Modern TIX"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            class.hInstance,
            null(),
        );
        assert!(!window.is_null(), "couldn't create the clock's window");

        CLOCK.set(Some(Clock::new(window, settings)));
        with_clock(Clock::place);
        ShowWindow(window, SW_SHOWNOACTIVATE);
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_TIMER => match wparam {
            FADE_TIMER => with_clock(Clock::fade_step),
            FULL_SCREEN_TIMER => with_clock(Clock::check_full_screen),
            _ => {
                with_clock(Clock::tick);
            }
        },
        // Only used with Acrylic or Mica, as Windows keeps its own copy of a transparent window.
        WM_PAINT => with_clock(|clock| clock.canvas.paint(window)),
        WM_ERASEBKGND => return 1,
        // Always say the window is active, or Windows stops blurring behind it.
        WM_NCACTIVATE => return unsafe { DefWindowProcW(window, message, 1, lparam) },
        WM_LBUTTONDOWN => {
            let mut locked = false;
            with_clock(|clock| locked = clock.settings.lock_position);
            if !locked {
                // Let Windows drag the window as if it had been grabbed by its title bar.
                unsafe {
                    ReleaseCapture();
                    SendMessageW(window, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, 0);
                }
                with_clock(Clock::save_position);
            }
        }
        WM_RBUTTONUP => menu::show_for_clock(window),
        WM_MOUSEWHEEL if wparam as u32 & MK_CONTROL != 0 => {
            let step = if (wparam >> 16) as i16 > 0 { 0.1 } else { -0.1 };
            with_clock(|clock| {
                clock.change(|settings| {
                    let scale = ((settings.scale + step) * 10.0).round() / 10.0;
                    settings.scale = scale.clamp(0.5, 3.0);
                });
            });
        }
        WM_NOTIFY => {
            let header = unsafe { &*(lparam as *const NMHDR) };
            if header.code == TTN_GETDISPINFOW {
                with_clock(|clock| tooltip::answer(lparam, &clock.tooltip_text()));
            }
        }
        WM_TRAY => match lparam as u32 & 0xFFFF {
            NIN_SELECT | NIN_KEYSELECT => with_clock(Clock::toggle_visibility),
            WM_CONTEXTMENU => menu::show_for_tray(window),
            // Refreshed on the way in, as the time may have moved on since the last hover.
            WM_MOUSEMOVE => with_clock(|clock| {
                let time = clock.time_text();
                clock.tray.set_time(&time);
            }),
            _ => {}
        },
        // Posted rather than handled here, as these can arrive while the clock is part-way through a move.
        WM_DPICHANGED | WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_TIMECHANGE | WM_POWERBROADCAST => unsafe {
            PostMessageW(window, WM_REFRESH, 0, 0);
            return DefWindowProcW(window, message, wparam, lparam);
        },
        WM_REFRESH => {
            with_clock(Clock::refresh);
            // It may have been the light or dark theme that changed, which the settings window follows too.
            link::tell_settings_window(link::CHANGED);
        }
        link::WM_RELOAD => with_clock(Clock::reload),
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ if Some(&message) == TASKBAR_CREATED.get() => with_clock(|clock| clock.tray.add()),
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    0
}

/// Clears everything away, which also takes the icon out of the notification area.
pub fn close() {
    CLOCK.set(None);
}
