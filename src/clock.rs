//! The clock itself: what it's showing, when it changes, and where it is.

use std::process::{Child, Command};
use std::ptr::null;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::canvas::Canvas;
use crate::render::{Lit, Renderer};
use crate::settings::Settings;
use crate::system::*;
use crate::tix_time::{self, BLOCK_COLUMNS, ROWS, Rng};
use crate::tooltip::Tooltip;
use crate::tray::TrayIcon;
use crate::{backdrop, full_screen, link};

pub const TICK_TIMER: usize = 1;
pub const FADE_TIMER: usize = 2;
pub const FULL_SCREEN_TIMER: usize = 3;
const FADE_TIME: Duration = Duration::from_millis(400);

pub struct Clock {
    pub settings: Settings,
    pub tray: TrayIcon,
    pub canvas: Canvas,
    window: HWND,
    settings_window: Option<Child>,
    tooltip: Tooltip,
    rng: Rng,
    renderer: Renderer,
    dark: bool,
    /// True for the Acrylic/Mica window, false for the per-pixel transparent one.
    backdrop: bool,
    brightness: f64,
    pattern: [Vec<bool>; 4],
    /// What's on screen now, which lags behind the pattern during a fade.
    lit: Lit,
    fade: Option<(Instant, Lit)>,
    shown_digits: Option<[usize; 4]>,
    last_shuffle: Instant,
    auto_hidden: bool,
    shown_during_full_screen: bool,
}

impl Clock {
    pub fn new(window: HWND, settings: Settings) -> Self {
        let renderer = Renderer::new(&settings, settings.scale * monitor_scale(window));
        Self {
            tray: TrayIcon::new(window),
            tooltip: Tooltip::new(window),
            canvas: Canvas::new(renderer.width, renderer.height),
            window,
            settings_window: None,
            rng: Rng::new(),
            renderer,
            dark: false,
            backdrop: false,
            brightness: 1.0,
            pattern: BLOCK_COLUMNS.map(|columns| vec![false; columns * ROWS]),
            lit: BLOCK_COLUMNS.map(|columns| vec![0.0; columns * ROWS]),
            fade: None,
            shown_digits: None,
            last_shuffle: Instant::now(),
            auto_hidden: false,
            shown_during_full_screen: false,
            settings,
        }
    }

    /// Updates the clock if anything is due, then sleeps until the next change.
    pub fn tick(&mut self) {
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
            let fade = self.settings.smooth_transitions
                && self.shown_digits.is_some()
                && self.is_visible();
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

    pub fn fade_step(&mut self) {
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
        self.draw();
        if self.backdrop {
            unsafe { InvalidateRect(self.window, null(), 0) };
        } else {
            self.canvas.show(self.window, None);
        }
    }

    fn draw(&mut self) {
        self.renderer.draw(
            self.canvas.pixels(),
            &self.settings,
            self.dark,
            self.backdrop,
            self.brightness,
            &self.lit,
        );
    }

    /// Makes a change that was asked for, and saves it.
    pub fn change(&mut self, change: impl FnOnce(&mut Settings)) {
        self.settings = Settings::update(&self.settings, change);
        self.refresh();
        self.save_position();
        link::tell_settings_window(link::CHANGED);
    }

    /// Picks up changes made in the settings window.
    pub fn reload(&mut self) {
        if let Some(settings) = Settings::load() {
            self.settings = settings;
            self.refresh();
            self.save_position();
        }
    }

    /// The settings window is a separate copy of the app, so the memory it needs is only used while it's open.
    pub fn open_settings(&mut self, about: bool) {
        if let Some(open) = &mut self.settings_window
            && matches!(open.try_wait(), Ok(None))
        {
            unsafe { AllowSetForegroundWindow(open.id()) };
            link::tell_settings_window(if about { link::SHOW_ABOUT } else { link::SHOW });
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let mut command = Command::new(exe);
        command
            .arg(link::SETTINGS_WINDOW_ARG)
            .arg(std::process::id().to_string());
        if about {
            command.arg(link::ABOUT_ARG);
        }
        self.settings_window = command.spawn().ok();
    }

    /// Applies any change of settings, theme or monitor, staying centred where the clock was.
    pub fn refresh(&mut self) {
        let old = window_rect(self.window);
        self.apply(|width, height| POINT {
            x: old.left + (old.right - old.left - width) / 2,
            y: old.top + (old.bottom - old.top - height) / 2,
        });
    }

    /// Puts the clock at its saved position, or in the top-right corner of the main screen.
    pub fn place(&mut self) {
        let scale = monitor_scale(self.window);
        let saved = self.settings.left.zip(self.settings.top);
        self.apply(|width, _| match saved {
            Some((left, top)) => POINT {
                x: (left * scale).round() as i32,
                y: (top * scale).round() as i32,
            },
            None => {
                let area = work_area(POINT { x: 0, y: 0 }, 1, 1);
                let margin = (24.0 * scale) as i32;
                POINT {
                    x: area.right - width - margin,
                    y: area.top + margin,
                }
            }
        });
    }

    /// Brings everything into line with the settings. `position` gets the clock's new size.
    fn apply(&mut self, position: impl FnOnce(i32, i32) -> POINT) {
        self.dark = is_dark(self.settings.theme);
        set_menu_theme(self.dark);
        self.tooltip
            .configure(self.settings.show_tooltip, self.dark);
        self.apply_window_type();

        let scale = self.settings.scale * monitor_scale(self.window);
        self.renderer = Renderer::new(&self.settings, scale);
        let (width, height) = (self.renderer.width, self.renderer.height);
        if (width, height) != (self.canvas.width, self.canvas.height) {
            self.canvas = Canvas::new(width, height);
        }
        self.draw();

        let (width, height) = (width as i32, height as i32);
        let POINT { x, y } = keep_on_screen(position(width, height), width, height);
        let order = if self.settings.always_on_top {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        unsafe {
            if self.backdrop {
                SetWindowPos(self.window, order, x, y, width, height, SWP_NOACTIVATE);
                InvalidateRect(self.window, null(), 0);
            } else {
                self.canvas.show(self.window, Some(POINT { x, y }));
                let only_order = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                SetWindowPos(self.window, order, 0, 0, 0, 0, only_order);
            }
            if self.settings.hide_when_full_screen {
                SetTimer(self.window, FULL_SCREEN_TIMER, 1000, None);
            } else {
                KillTimer(self.window, FULL_SCREEN_TIMER);
            }
        }
        self.check_full_screen();
        self.tick();
    }

    /// Switches between the transparent window and the Acrylic/Mica one, and turns click-through on or off.
    fn apply_window_type(&mut self) {
        let was_backdrop = std::mem::replace(&mut self.backdrop, backdrop::wanted(&self.settings));
        if was_backdrop && !self.backdrop {
            backdrop::remove(self.window);
        }
        unsafe {
            let old = GetWindowLongW(self.window, GWL_EXSTYLE) as u32;
            let mut new = old & !(WS_EX_LAYERED | WS_EX_TRANSPARENT);
            if !self.backdrop {
                new |= WS_EX_LAYERED;
            }
            if self.settings.click_through {
                new |= WS_EX_TRANSPARENT;
            }
            if new != old {
                // Windows only takes in a change to a transparent window properly while it's hidden.
                let visible = self.is_visible();
                ShowWindow(self.window, SW_HIDE);
                SetWindowLongW(self.window, GWL_EXSTYLE, new as i32);
                if visible {
                    ShowWindow(self.window, SW_SHOWNOACTIVATE);
                }
            }
        }
        if self.backdrop {
            backdrop::apply(self.window, self.settings.backdrop, self.dark);
        }
    }

    pub fn time_text(&self) -> String {
        time_text(&local_time(), self.settings.use24_hour)
    }

    pub fn tooltip_text(&self) -> String {
        let now = local_time();
        let time = time_text(&now, self.settings.use24_hour);
        if self.settings.show_date_in_tooltip {
            format!("{time}\r\n{}", date_text(&now))
        } else {
            time
        }
    }

    pub fn save_position(&mut self) {
        let rect = window_rect(self.window);
        let scale = monitor_scale(self.window);
        let left = Some(f64::from(rect.left) / scale);
        let top = Some(f64::from(rect.top) / scale);
        if (left, top) != (self.settings.left, self.settings.top) {
            self.settings = Settings::update(&self.settings, |settings| {
                (settings.left, settings.top) = (left, top);
            });
        }
    }

    pub fn is_visible(&self) -> bool {
        unsafe { IsWindowVisible(self.window) != 0 }
    }

    pub fn hide(&mut self) {
        self.auto_hidden = false;
        unsafe { ShowWindow(self.window, SW_HIDE) };
    }

    pub fn show(&mut self) {
        // Asked for explicitly, so stay visible even if a full-screen app is still running.
        if self.auto_hidden || full_screen::is_active(self.window) {
            self.shown_during_full_screen = true;
        }
        self.auto_hidden = false;
        unsafe { ShowWindow(self.window, SW_SHOWNOACTIVATE) };
    }

    pub fn toggle_visibility(&mut self) {
        if self.is_visible() {
            self.hide();
        } else {
            self.show();
        }
    }

    /// Hides the clock while a full-screen app is in front of it, and brings it back afterwards.
    pub fn check_full_screen(&mut self) {
        if self.settings.hide_when_full_screen && full_screen::is_active(self.window) {
            if self.is_visible() && !self.shown_during_full_screen {
                self.hide();
                self.auto_hidden = true;
            }
        } else {
            self.shown_during_full_screen = false;
            if self.auto_hidden {
                self.auto_hidden = false;
                unsafe { ShowWindow(self.window, SW_SHOWNOACTIVATE) };
            }
        }
    }
}
