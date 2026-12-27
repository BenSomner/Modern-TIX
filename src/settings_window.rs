//! The settings window. Every change is saved and applied to the clock straight away.

use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr::null;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel, Weak};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use crate::backdrop::{self, Support};
use crate::render::{DARK_BACKGROUND, LIGHT_BACKGROUND};
use crate::settings::{self, BackdropChoice, LedShape, Rgb, Settings, ThemeChoice};
use crate::system::is_dark;
use crate::{link, presets, startup};

slint::include_modules!();

const ABOUT_TAB: i32 = 5;
const OFF_COLOUR: i32 = 4;

thread_local! {
    /// The settings as last seen in the file.
    static CURRENT: RefCell<Settings> = RefCell::default();
}

fn current() -> Settings {
    CURRENT.with_borrow(Settings::clone)
}

/// Runs until the window is closed. The arguments are the clock's process number, then perhaps `--about`.
pub fn run(arguments: &[String]) {
    let Ok(ui) = SettingsWindow::new() else {
        return;
    };
    let names = presets::NAMES.into_iter().chain(["Custom"]);
    ui.set_presets(model(names.map(SharedString::from)));
    ui.set_times(model((0..48).map(|time| time_name(time).into())));
    ui.set_version(env!("CARGO_PKG_VERSION").into());

    refresh(&ui);
    let about = arguments.iter().any(|argument| argument == link::ABOUT_ARG);
    ui.set_tab(if about {
        ABOUT_TAB
    } else {
        current().settings_tab.clamp(0, ABOUT_TAB)
    });
    connect(&ui);

    let clock = arguments.first().and_then(|id| id.parse().ok());
    listen(ui.as_weak(), clock);
    let weak = ui.as_weak();
    // The title bar can only be coloured once the window exists.
    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
        if let Some(ui) = weak.upgrade() {
            colour_title_bar(ui.get_dark());
        }
    });
    let _ = ui.run();
}

/// Links up everything that can be clicked.
fn connect(ui: &SettingsWindow) {
    // Each one needs its own handle on the window.
    let on = |action: fn(&SettingsWindow)| {
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                action(&ui);
            }
        }
    };

    ui.on_edited(on(|ui| save(ui, |settings| read(ui, settings))));
    ui.on_tab_changed(on(|ui| {
        save(ui, |settings| settings.settings_tab = ui.get_tab());
    }));
    ui.on_preset_chosen(on(|ui| {
        // The last one is "Custom", which leaves the colours alone.
        let preset = ui.get_preset() as usize;
        save(ui, |settings| {
            if preset < presets::NAMES.len() {
                settings.set_colours(presets::colours(preset, ui.get_dark()));
            }
        });
    }));
    ui.on_off_matches_theme_edited(on(|ui| {
        save(ui, |settings| {
            // Unticking starts the custom colour from what the theme's looks like.
            settings.off_colour = if ui.get_off_matches_theme() {
                None
            } else {
                Some(off_colour(settings).to_hex())
            };
        });
    }));
    ui.on_reset_colours(on(|ui| {
        save(ui, |settings| {
            settings.set_colours(settings::DEFAULT_COLOURS.map(String::from));
            settings.off_colour = None;
        });
    }));
    ui.on_start_with_windows_edited(on(|ui| {
        let result = startup::set_enabled(ui.get_start_with_windows());
        ui.set_problem(problem("Couldn't change the startup setting", result));
        ui.set_start_with_windows(startup::is_enabled());
    }));
    ui.on_portable_edited(on(|ui| {
        let what = if ui.get_portable() {
            "Portable mode needs the app to be in a folder you can write to, rather than Program Files"
        } else {
            "Couldn't move the settings back from the app's folder"
        };
        let result = current().set_portable(ui.get_portable());
        ui.set_problem(problem(what, result));
        refresh(ui);
        link::tell_clock_to_reload();
    }));
    ui.on_close_clicked(on(|ui| {
        let _ = ui.hide();
    }));

    let weak = ui.as_weak();
    ui.on_pick_colour(move |which| pick_colour(weak.clone(), which));
}

/// Saves a change, tells the clock, and shows the result.
fn save(ui: &SettingsWindow, change: impl FnOnce(&mut Settings)) {
    let settings = Settings::update(&current(), change);
    link::tell_clock_to_reload();
    show(ui, &settings);
    CURRENT.set(settings);
}

/// Shows what's in the settings file now.
fn refresh(ui: &SettingsWindow) {
    if let Some(settings) = Settings::load() {
        CURRENT.set(settings);
    }
    show(ui, &current());
}
/// Takes everything from the controls.
fn read(ui: &SettingsWindow, settings: &mut Settings) {
    // The controls hold less exact numbers, so this also stops 0.7 being saved as 0.69999998.
    let round = |value: f32, step: f64| {
        let steps = (f64::from(value) / step).round();
        (steps * step * 100.0).round() / 100.0
    };

    settings.use24_hour = ui.get_use_24_hour();
    settings.update_interval_seconds = [1, 4, 60][ui.get_interval().clamp(0, 2) as usize];
    settings.show_tooltip = ui.get_show_tooltip();
    settings.show_date_in_tooltip = ui.get_show_date();

    settings.scale = round(ui.get_scale(), 0.1);
    settings.rotation = ui.get_rotation().clamp(0, 3) * 90;
    settings.brightness = round(ui.get_brightness(), 0.05);
    settings.glow_strength = round(ui.get_glow(), 0.05);
    settings.shape = match ui.get_shape() {
        1 => LedShape::Round,
        _ => LedShape::Square,
    };
    settings.smooth_transitions = ui.get_smooth();

    settings.theme = match ui.get_theme() {
        1 => ThemeChoice::Light,
        2 => ThemeChoice::Dark,
        _ => ThemeChoice::System,
    };
    // While it's not available the list says "Solid", which isn't necessarily what was chosen.
    if ui.get_backdrop_available() {
        settings.backdrop = match ui.get_backdrop() {
            0 => BackdropChoice::Acrylic,
            1 => BackdropChoice::Mica,
            _ => BackdropChoice::Solid,
        };
    }
    settings.background_opacity = round(ui.get_background_opacity(), 0.05);

    settings.night_dimming = ui.get_night();
    settings.night_start = time_name(ui.get_night_start());
    settings.night_end = time_name(ui.get_night_end());
    settings.night_brightness = round(ui.get_night_brightness(), 0.05);

    settings.always_on_top = ui.get_keep_on_top();
    settings.lock_position = ui.get_lock_position();
    settings.click_through = ui.get_click_through();
    settings.hide_when_full_screen = ui.get_hide_full_screen();
}

/// Sets every control to match the settings.
fn show(ui: &SettingsWindow, settings: &Settings) {
    let dark = is_dark(settings.theme);
    if dark != ui.get_dark() {
        ui.set_dark(dark);
        colour_title_bar(dark);
    }

    ui.set_use_24_hour(settings.use24_hour);
    ui.set_interval(match settings.update_interval_seconds {
        1 => 0,
        60 => 2,
        _ => 1,
    });
    ui.set_show_tooltip(settings.show_tooltip);
    ui.set_show_date(settings.show_date_in_tooltip);

    ui.set_scale(settings.scale as f32);
    ui.set_rotation(settings.rotation / 90);
    ui.set_brightness(settings.brightness as f32);
    ui.set_glow(settings.glow_strength as f32);
    ui.set_shape(settings.shape as i32);
    ui.set_smooth(settings.smooth_transitions);

    ui.set_theme(settings.theme as i32);
    let support = backdrop::support();
    let available = support != Support::NeedsNewerWindows;
    ui.set_backdrop_available(available);
    ui.set_backdrop(if available {
        settings.backdrop as i32
    } else {
        BackdropChoice::Solid as i32
    });
    ui.set_backdrop_note(
        match support {
            Support::Ready if settings.click_through => {
                "A solid background is used while click-through is on."
            }
            Support::Ready => "",
            Support::NeedsNewerWindows => {
                "Acrylic and Mica need Windows 11 version 22H2 or later, so a solid background is used here."
            }
            Support::EffectsOff => {
                "Acrylic and Mica need transparency effects, which are off in Windows or not available in a \
                 remote session, so a solid background is used for now."
            }
        }
        .into(),
    );
    ui.set_solid_background(!backdrop::wanted(settings));
    ui.set_background_opacity(settings.background_opacity as f32);

    let preset = presets::matching(settings, dark).unwrap_or(presets::NAMES.len());
    ui.set_preset(preset as i32);
    ui.set_colours(model(settings.block_colours().into_iter().map(to_slint)));
    ui.set_off_colour(to_slint(off_colour(settings)));
    ui.set_off_matches_theme(settings.off_colour.is_none());

    ui.set_night(settings.night_dimming);
    ui.set_night_start(time_index(&settings.night_start, 44));
    ui.set_night_end(time_index(&settings.night_end, 14));
    ui.set_night_brightness(settings.night_brightness as f32);

    ui.set_keep_on_top(settings.always_on_top);
    ui.set_lock_position(settings.lock_position);
    ui.set_click_through(settings.click_through);
    ui.set_hide_full_screen(settings.hide_when_full_screen);
    ui.set_start_with_windows(startup::is_enabled());
    ui.set_portable(settings::is_portable());
    ui.set_settings_path(settings::path().display().to_string().into());
}

/// Waits for word from the clock on another thread, and closes the window when the clock closes.
fn listen(ui: Weak<SettingsWindow>, clock: Option<u32>) {
    std::thread::spawn(move || unsafe {
        let mut handles = [link::CHANGED, link::SHOW, link::SHOW_ABOUT]
            .map(link::event)
            .to_vec();
        if let Some(clock) = clock {
            let clock = OpenProcess(PROCESS_SYNCHRONIZE, 0, clock);
            if !clock.is_null() {
                handles.push(clock);
            }
        }
        loop {
            let count = handles.len() as u32;
            let which = WaitForMultipleObjects(count, handles.as_ptr(), 0, INFINITE);
            let ui = ui.clone();
            let result = match which - WAIT_OBJECT_0 {
                0 => ui.upgrade_in_event_loop(|ui| refresh(&ui)),
                about @ (1 | 2) => ui.upgrade_in_event_loop(move |ui| {
                    if about == 2 {
                        ui.set_tab(ABOUT_TAB);
                    }
                    ui.invoke_take_focus();
                    bring_to_front();
                }),
                _ => {
                    let _ = slint::quit_event_loop();
                    return;
                }
            };
            if result.is_err() {
                return;
            }
        }
    });
}

/// Shows the Windows colour picker. It has its own thread because it runs until it's closed, and the
/// window has to keep drawing behind it.
fn pick_colour(ui: Weak<SettingsWindow>, which: i32) {
    let settings = current();
    let before = if which == OFF_COLOUR {
        off_colour(&settings)
    } else {
        settings.block_colours()[which as usize]
    };
    std::thread::spawn(move || {
        let Some(chosen) = choose_colour(before) else {
            return;
        };
        let _ = ui.upgrade_in_event_loop(move |ui| {
            save(&ui, |settings| {
                if which == OFF_COLOUR {
                    settings.off_colour = Some(chosen.to_hex());
                } else {
                    let mut colours = settings.colours().map(String::from);
                    colours[which as usize] = chosen.to_hex();
                    settings.set_colours(colours);
                }
            });
        });
    });
}
fn choose_colour(Rgb(r, g, b): Rgb) -> Option<Rgb> {
    // Windows keeps colours here as 0x00BBGGRR.
    let mut custom = [0x00FF_FFFFu32; 16];
    unsafe {
        let mut dialog = CHOOSECOLORW {
            lStructSize: size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: window(),
            rgbResult: u32::from_le_bytes([r, g, b, 0]),
            lpCustColors: custom.as_mut_ptr(),
            Flags: CC_RGBINIT | CC_FULLOPEN | CC_ANYCOLOR,
            ..zeroed()
        };
        if ChooseColorW(&mut dialog) == 0 {
            return None;
        }
        let [r, g, b, _] = dialog.rgbResult.to_le_bytes();
        Some(Rgb(r, g, b))
    }
}

/// This window, once it's open.
fn window() -> HWND {
    unsafe { FindWindowW(null(), w!("Modern TIX settings")) }
}

fn bring_to_front() {
    unsafe {
        if IsIconic(window()) != 0 {
            ShowWindow(window(), SW_RESTORE);
        }
        SetForegroundWindow(window());
    }
}

fn colour_title_bar(dark: bool) {
    let dark = i32::from(dark);
    let attribute = DWMWA_USE_IMMERSIVE_DARK_MODE as u32;
    let size = size_of::<i32>() as u32;
    unsafe { DwmSetWindowAttribute(window(), attribute, (&raw const dark).cast(), size) };
}

/// The colour unlit squares appear, as a solid colour even when it's the theme's part-transparent one.
fn off_colour(settings: &Settings) -> Rgb {
    let dark = is_dark(settings.theme);
    let below = if dark {
        DARK_BACKGROUND
    } else {
        LIGHT_BACKGROUND
    };
    let (Rgb(r, g, b), opacity) = settings.off_colour(dark);
    let mix = |over: u8, under: u8| {
        (f32::from(over) * opacity + f32::from(under) * (1.0 - opacity)).round() as u8
    };
    Rgb(mix(r, below.0), mix(g, below.1), mix(b, below.2))
}

/// Times are chosen in half-hour steps, counted from midnight.
fn time_name(half_hours: i32) -> String {
    let half_hours = half_hours.clamp(0, 47);
    format!("{:02}:{:02}", half_hours / 2, half_hours % 2 * 30)
}

fn time_index(time: &str, fallback: i32) -> i32 {
    settings::parse_time(time).map_or(fallback, |minutes| {
        ((i32::from(minutes) + 15) / 30).rem_euclid(48)
    })
}

/// Text to show if something went wrong, or nothing if it didn't.
fn problem(what: &str, result: std::io::Result<()>) -> SharedString {
    result
        .map_or_else(|error| format!("{what}. ({error})"), |()| String::new())
        .into()
}

fn to_slint(Rgb(r, g, b): Rgb) -> slint::Color {
    slint::Color::from_rgb_u8(r, g, b)
}

fn model<T: Clone + 'static>(items: impl Iterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items.collect::<Vec<_>>()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_convert_both_ways() {
        assert_eq!(time_name(44), "22:00");
        assert_eq!(time_name(15), "07:30");
        for time in 0..48 {
            assert_eq!(time_index(&time_name(time), 0), time);
        }
        assert_eq!(time_index("23:50", 0), 0);
        assert_eq!(time_index("nonsense", 44), 44);
    }
}
