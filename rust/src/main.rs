//! Clock-only prototype of Modern TIX in Rust, to see how much lighter it is than the .NET app.
//! There's no settings window, tray icon, tooltip, click-through or full-screen detection yet.

#![windows_subsystem = "windows"]

mod render;
mod settings;
mod tix_time;

use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::SystemServices::MK_CONTROL;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PCWSTR, w};

use render::{Lit, Renderer};
use settings::{Settings, ThemeChoice};
use tix_time::{BLOCK_COLUMNS, ROWS, Rng};

const TICK_TIMER: usize = 1;
const FADE_TIMER: usize = 2;
const FADE_TIME: Duration = Duration::from_millis(400);
const WM_REFRESH: u32 = WM_APP;

thread_local! {
    static CLOCK: RefCell<Option<Clock>> = const { RefCell::new(None) };
}

/// Runs something on the clock. Don't call anything in here that sends messages back to the window and
/// needs an answer, as the clock is already borrowed.
fn with_clock(action: impl FnOnce(&mut Clock)) {
    CLOCK.with(|clock| {
        if let Ok(mut clock) = clock.try_borrow_mut()
            && let Some(clock) = clock.as_mut()
        {
            action(clock);
        }
    });
}

struct Clock {
    window: HWND,
    settings: Settings,
    rng: Rng,
    renderer: Renderer,
    canvas: Canvas,
    dark: bool,
    brightness: f64,
    pattern: [Vec<bool>; 4],
    /// What's on screen now, which lags behind the pattern during a fade.
    lit: Lit,
    fade: Option<(Instant, Lit)>,
    shown_digits: Option<[usize; 4]>,
    last_shuffle: Instant,
}

impl Clock {
    fn new(window: HWND, settings: Settings) -> Self {
        let renderer = Renderer::new(&settings, settings.scale * monitor_scale(window));
        Self {
            window,
            rng: Rng::new(),
            canvas: Canvas::new(renderer.width, renderer.height),
            renderer,
            dark: is_dark(settings.theme),
            brightness: 1.0,
            pattern: BLOCK_COLUMNS.map(|columns| vec![false; columns * ROWS]),
            lit: BLOCK_COLUMNS.map(|columns| vec![0.0; columns * ROWS]),
            fade: None,
            shown_digits: None,
            last_shuffle: Instant::now(),
            settings,
        }
    }

    /// Updates the clock if anything is due, then sleeps until the next change.
    fn tick(&mut self) {
        let now = local_time();
        let brightness = self.settings.effective_brightness(now.wHour, now.wMinute);
        let digits = tix_time::digits(now.wHour, now.wMinute, self.settings.use24_hour);
        let interval = Duration::from_secs(self.settings.update_interval_seconds.into());

        // At a one-minute interval the pattern changes with the minute, so there's no separate reshuffle.
        let reshuffles = self.settings.update_interval_seconds < 60;
        let due = reshuffles && self.last_shuffle.elapsed() >= interval;

        if due || self.shown_digits != Some(digits) {
            for (pattern, lit) in self.pattern.iter_mut().zip(digits) {
                *pattern = tix_time::random_pattern(&mut self.rng, pattern.len(), lit, pattern);
            }
            // The first pattern appears straight away rather than fading in from blank.
            let fade = self.settings.smooth_transitions && self.shown_digits.is_some();
            self.shown_digits = Some(digits);
            self.last_shuffle = Instant::now();
            self.brightness = brightness;
            if fade {
                self.fade = Some((Instant::now(), self.lit.clone()));
                unsafe { SetTimer(self.window, FADE_TIMER, 16, None) };
            } else {
                self.stop_fade();
                self.redraw();
            }
        } else if self.brightness != brightness {
            self.brightness = brightness;
            self.redraw();
        }

        let to_next_minute = 60_000 - u32::from(now.wSecond) * 1000 - u32::from(now.wMilliseconds);
        let to_next_shuffle = interval
            .saturating_sub(self.last_shuffle.elapsed())
            .as_millis() as u32
            + 1;
        let wait = if reshuffles {
            to_next_minute.min(to_next_shuffle)
        } else {
            to_next_minute
        };
        unsafe { SetTimer(self.window, TICK_TIMER, wait, None) };
    }

    fn fade_step(&mut self) {
        let Some((started, from)) = &self.fade else {
            return;
        };
        let progress = started.elapsed().as_secs_f32() / FADE_TIME.as_secs_f32();
        if progress >= 1.0 {
            self.stop_fade();
        } else {
            for block in 0..4 {
                for (i, lit) in self.lit[block].iter_mut().enumerate() {
                    let target = f32::from(u8::from(self.pattern[block][i]));
                    *lit = from[block][i] + (target - from[block][i]) * progress;
                }
            }
        }
        self.redraw();
    }

    /// Jumps straight to the current pattern.
    fn stop_fade(&mut self) {
        if self.fade.take().is_some() {
            unsafe { KillTimer(self.window, FADE_TIMER) };
        }
        for (lit, pattern) in self.lit.iter_mut().zip(&self.pattern) {
            *lit = pattern.iter().map(|on| f32::from(u8::from(*on))).collect();
        }
    }

    fn redraw(&mut self) {
        self.renderer.draw(
            self.canvas.pixels(),
            &self.settings,
            self.dark,
            self.brightness,
            &self.lit,
        );
        self.canvas.show(self.window, None);
    }

    /// Applies a change of size, shape, theme or monitor, staying centred where the clock was.
    fn refresh(&mut self) {
        self.dark = is_dark(self.settings.theme);
        let old = window_rect(self.window);
        self.renderer = Renderer::new(
            &self.settings,
            self.settings.scale * monitor_scale(self.window),
        );
        let (width, height) = (self.renderer.width, self.renderer.height);
        if (width, height) != (self.canvas.width, self.canvas.height) {
            self.canvas = Canvas::new(width, height);
        }
        self.renderer.draw(
            self.canvas.pixels(),
            &self.settings,
            self.dark,
            self.brightness,
            &self.lit,
        );
        let position = POINT {
            x: old.left + (old.right - old.left - width as i32) / 2,
            y: old.top + (old.bottom - old.top - height as i32) / 2,
        };
        self.canvas.show(
            self.window,
            Some(keep_on_screen(position, width as i32, height as i32)),
        );
        self.tick();
    }

    /// Puts the clock at its saved position, or in the top-right corner of the main screen.
    fn place(&mut self) {
        let scale = monitor_scale(self.window);
        let (width, height) = (self.renderer.width as i32, self.renderer.height as i32);
        let position = match (self.settings.left, self.settings.top) {
            (Some(left), Some(top)) => POINT {
                x: (left * scale) as i32,
                y: (top * scale) as i32,
            },
            _ => {
                let area = work_area(POINT { x: 0, y: 0 }, 1, 1);
                let margin = (24.0 * scale) as i32;
                POINT {
                    x: area.right - width - margin,
                    y: area.top + margin,
                }
            }
        };
        self.canvas
            .show(self.window, Some(keep_on_screen(position, width, height)));
    }
}

/// The bitmap the clock is drawn into.
struct Canvas {
    width: usize,
    height: usize,
    context: HDC,
    bitmap: HBITMAP,
    bits: *mut u32,
}

impl Canvas {
    fn new(width: usize, height: usize) -> Self {
        unsafe {
            let context = CreateCompatibleDC(null_mut());
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32), // negative means the first row is at the top
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..zeroed()
            };
            let mut bits: *mut c_void = null_mut();
            let bitmap = CreateDIBSection(context, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bits.is_null(), "couldn't create the clock's bitmap");
            SelectObject(context, bitmap);
            Self {
                width,
                height,
                context,
                bitmap,
                bits: bits.cast(),
            }
        }
    }

    fn pixels(&mut self) -> &mut [u32] {
        // Safe because the bitmap is this size and lives as long as the canvas.
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.width * self.height) }
    }

    /// Hands the bitmap to Windows, which keeps its own copy, moving and resizing the window to fit.
    fn show(&self, window: HWND, position: Option<POINT>) {
        let size = SIZE {
            cx: self.width as i32,
            cy: self.height as i32,
        };
        let origin = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let position = position
            .as_ref()
            .map_or(null(), |position| position as *const POINT);
        unsafe {
            GdiFlush();
            UpdateLayeredWindow(
                window,
                null_mut(),
                position,
                &size,
                self.context,
                &origin,
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.context);
            DeleteObject(self.bitmap);
        }
    }
}

fn local_time() -> SYSTEMTIME {
    unsafe {
        let mut now = zeroed();
        GetLocalTime(&mut now);
        now
    }
}

fn monitor_scale(window: HWND) -> f64 {
    f64::from(unsafe { GetDpiForWindow(window) }.max(96)) / 96.0
}

fn window_rect(window: HWND) -> RECT {
    unsafe {
        let mut rect = zeroed();
        GetWindowRect(window, &mut rect);
        rect
    }
}

/// The space not taken by the taskbar on the monitor nearest to a rectangle.
fn work_area(POINT { x, y }: POINT, width: i32, height: i32) -> RECT {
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

fn keep_on_screen(position: POINT, width: i32, height: i32) -> POINT {
    let area = work_area(position, width, height);
    POINT {
        x: position.x.min(area.right - width).max(area.left),
        y: position.y.min(area.bottom - height).max(area.top),
    }
}

fn is_dark(theme: ThemeChoice) -> bool {
    match theme {
        ThemeChoice::Dark => true,
        ThemeChoice::Light => false,
        ThemeChoice::System => {
            let mut light: u32 = 1;
            let mut size = size_of::<u32>() as u32;
            unsafe {
                RegGetValueW(
                    HKEY_CURRENT_USER,
                    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                    w!("AppsUseLightTheme"),
                    RRF_RT_REG_DWORD,
                    null_mut(),
                    (&raw mut light).cast(),
                    &mut size,
                );
            }
            light == 0
        }
    }
}

// Menu item numbers. Intervals and rotations carry their value on top of a base.
const MENU_24_HOUR: usize = 1;
const MENU_TOPMOST: usize = 2;
const MENU_LOCK: usize = 3;
const MENU_EXIT: usize = 4;
const MENU_INTERVAL: usize = 1000;
const MENU_ROTATE: usize = 2000;

fn show_menu(window: HWND) {
    let mut settings = None;
    with_clock(|clock| settings = Some(clock.settings.clone()));
    let Some(settings) = settings else { return };

    let chosen = unsafe {
        let add = |menu: HMENU, id: usize, label: PCWSTR, ticked: bool| {
            AppendMenuW(menu, if ticked { MF_CHECKED } else { MF_STRING }, id, label);
        };
        let interval = CreatePopupMenu();
        for (label, seconds) in [
            (w!("Every second"), 1),
            (w!("Every 4 seconds"), 4),
            (w!("Every minute"), 60),
        ] {
            let ticked = settings.update_interval_seconds == seconds;
            add(interval, MENU_INTERVAL + seconds as usize, label, ticked);
        }
        let rotate = CreatePopupMenu();
        for (label, degrees) in [
            (w!("Normal"), 0),
            (w!("90° clockwise"), 90),
            (w!("180°"), 180),
            (w!("90° anticlockwise"), 270),
        ] {
            add(
                rotate,
                MENU_ROTATE + degrees as usize,
                label,
                settings.rotation == degrees,
            );
        }
        let menu = CreatePopupMenu();
        add(menu, MENU_24_HOUR, w!("24-hour time"), settings.use24_hour);
        AppendMenuW(menu, MF_POPUP, interval as usize, w!("Change pattern"));
        AppendMenuW(menu, MF_POPUP, rotate as usize, w!("Rotate"));
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add(
            menu,
            MENU_TOPMOST,
            w!("Always on top"),
            settings.always_on_top,
        );
        add(menu, MENU_LOCK, w!("Lock position"), settings.lock_position);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add(menu, MENU_EXIT, w!("Exit"), false);

        let mut cursor = zeroed();
        GetCursorPos(&mut cursor);
        // Without this the menu doesn't close when you click elsewhere.
        SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(menu, flags, cursor.x, cursor.y, 0, window, null());
        DestroyMenu(menu);
        chosen as usize
    };

    match chosen {
        0 => return,
        MENU_EXIT => {
            unsafe { DestroyWindow(window) };
            return;
        }
        MENU_TOPMOST => set_topmost(window, !settings.always_on_top),
        _ => {}
    }
    with_clock(|clock| {
        let settings = &mut clock.settings;
        match chosen {
            MENU_24_HOUR => settings.use24_hour = !settings.use24_hour,
            MENU_TOPMOST => settings.always_on_top = !settings.always_on_top,
            MENU_LOCK => settings.lock_position = !settings.lock_position,
            MENU_ROTATE.. => settings.rotation = (chosen - MENU_ROTATE) as i32,
            _ => settings.update_interval_seconds = (chosen - MENU_INTERVAL) as u32,
        }
        clock.refresh();
    });
}

fn set_topmost(window: HWND, topmost: bool) {
    let after = if topmost {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    unsafe {
        SetWindowPos(
            window,
            after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    };
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_TIMER if wparam == FADE_TIMER => with_clock(Clock::fade_step),
        WM_TIMER => with_clock(Clock::tick),
        WM_LBUTTONDOWN => {
            let mut locked = false;
            with_clock(|clock| locked = clock.settings.lock_position);
            if !locked {
                // Let Windows drag the window as if it had been grabbed by its title bar.
                unsafe {
                    ReleaseCapture();
                    SendMessageW(window, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, 0);
                }
            }
        }
        WM_RBUTTONUP => show_menu(window),
        WM_MOUSEWHEEL if wparam as u32 & MK_CONTROL != 0 => {
            let up = (wparam >> 16) as i16 > 0;
            with_clock(|clock| {
                let scale = clock.settings.scale + if up { 0.1 } else { -0.1 };
                clock.settings.scale = ((scale * 10.0).round() / 10.0).clamp(0.5, 3.0);
                clock.refresh();
            });
        }
        // Posted rather than handled here, as these can arrive while the clock is part-way through a move.
        WM_DPICHANGED | WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_TIMECHANGE | WM_POWERBROADCAST => unsafe {
            PostMessageW(window, WM_REFRESH, 0, 0);
            return DefWindowProcW(window, message, wparam, lparam);
        },
        WM_REFRESH => with_clock(Clock::refresh),
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    0
}

fn main() {
    let settings = Settings::load();
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: GetModuleHandleW(null()),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: w!("ModernTixRust"),
            ..zeroed()
        };
        RegisterClassW(&class);

        // A tool window stays out of the taskbar and Alt+Tab.
        let topmost = if settings.always_on_top {
            WS_EX_TOPMOST
        } else {
            0
        };
        let window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | topmost,
            class.lpszClassName,
            w!("Modern TIX (Rust)"),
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
        with_clock(|clock| {
            clock.tick();
            clock.place();
        });
        ShowWindow(window, SW_SHOWNOACTIVATE);

        let mut message = zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
    CLOCK.set(None);
}
