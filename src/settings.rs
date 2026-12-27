//! User preferences, kept in the same file and format as version 1 so people keep theirs when they update.

use std::path::{Path, PathBuf};
use std::ptr::null;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows_sys::core::w;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum ThemeChoice {
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum LedShape {
    Square,
    Round,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum BackdropChoice {
    Acrylic,
    Mica,
    Solid,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.0, self.1, self.2)
    }
}

pub const DEFAULT_COLOURS: [&str; 4] = ["#E53935", "#43A047", "#1E88E5", "#E53935"];

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Settings {
    pub hour_tens_colour: String,
    pub hour_units_colour: String,
    pub minute_tens_colour: String,
    pub minute_units_colour: String,
    /// Colour of unlit squares; none follows the theme.
    pub off_colour: Option<String>,
    pub update_interval_seconds: u32,
    pub use24_hour: bool,
    pub brightness: f64,
    pub scale: f64,
    /// Clockwise rotation in degrees: 0, 90, 180 or 270.
    pub rotation: i32,
    pub glow_strength: f64,
    /// Early builds stored the glow as on/off; "off" carries over as 0%.
    #[serde(skip_serializing)]
    pub glow: Option<bool>,
    pub shape: LedShape,
    pub smooth_transitions: bool,
    pub show_tooltip: bool,
    pub show_date_in_tooltip: bool,
    pub always_on_top: bool,
    pub lock_position: bool,
    pub click_through: bool,
    pub hide_when_full_screen: bool,
    pub theme: ThemeChoice,
    pub backdrop: BackdropChoice,
    /// Opacity of the solid background; 0 leaves just the LEDs floating on the desktop.
    pub background_opacity: f64,
    pub night_dimming: bool,
    pub night_start: String,
    pub night_end: String,
    pub night_brightness: f64,
    /// The settings window reopens on the tab used last.
    pub settings_tab: i32,
    pub left: Option<f64>,
    pub top: Option<f64>,
}

impl Default for Settings {
    fn default() -> Self {
        let [hour_tens, hour_units, minute_tens, minute_units] = DEFAULT_COLOURS.map(String::from);
        Self {
            hour_tens_colour: hour_tens,
            hour_units_colour: hour_units,
            minute_tens_colour: minute_tens,
            minute_units_colour: minute_units,
            off_colour: None,
            update_interval_seconds: 4,
            use24_hour: false,
            brightness: 1.0,
            scale: 1.0,
            rotation: 0,
            glow_strength: 0.7,
            glow: None,
            shape: LedShape::Square,
            smooth_transitions: false,
            show_tooltip: true,
            show_date_in_tooltip: true,
            always_on_top: true,
            lock_position: false,
            click_through: false,
            hide_when_full_screen: true,
            theme: ThemeChoice::System,
            // Until Acrylic has been seen working on more PCs
            backdrop: BackdropChoice::Solid,
            background_opacity: 1.0,
            night_dimming: false,
            night_start: "22:00".into(),
            night_end: "07:00".into(),
            night_brightness: 0.35,
            settings_tab: 0,
            left: None,
            top: None,
        }
    }
}

impl Settings {
    /// Reads the settings, or gives none if the file is missing or can't be read.
    pub fn load() -> Option<Self> {
        let _lock = FileLock::take();
        Self::read(&path())
    }

    fn read(path: &Path) -> Option<Self> {
        Self::parse(&std::fs::read_to_string(path).ok()?)
    }

    /// Changes part of the settings and saves them. The clock and the settings window both do this, so the
    /// file is read again first to keep whatever the other one has changed. `current` is used if it can't
    /// be read, rather than losing everything over a passing problem.
    pub fn update(current: &Self, change: impl FnOnce(&mut Self)) -> Self {
        let _lock = FileLock::take();
        let path = path();
        let mut settings = Self::read(&path).unwrap_or_else(|| current.clone());
        change(&mut settings);
        // Failing to save isn't worth interrupting anyone over; the next change will try again.
        let _ = settings.write(&path);
        settings
    }

    fn write(&self, path: &Path) -> std::io::Result<()> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self)?)
    }

    /// Moves the settings next to the exe, or back to %APPDATA%. If the new place can't be written to,
    /// such as Program Files, nothing changes.
    pub fn set_portable(&self, portable: bool) -> std::io::Result<()> {
        let _lock = FileLock::take();
        if portable {
            // The %APPDATA% copy is left alone; it's simply not read any more.
            self.write(&portable_path())
        } else {
            self.write(&app_data_path())?;
            // This file is what switches portable mode on, so it has to go.
            std::fs::remove_file(portable_path())
        }
    }
    fn parse(text: &str) -> Option<Self> {
        let mut settings: Self = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        if settings.glow == Some(false) {
            settings.glow_strength = 0.0;
        }
        settings.glow = None;
        settings.update_interval_seconds = settings.update_interval_seconds.clamp(1, 3600);
        settings.brightness = settings.brightness.clamp(0.2, 1.0);
        settings.night_brightness = settings.night_brightness.clamp(0.05, 1.0);
        settings.background_opacity = settings.background_opacity.clamp(0.0, 1.0);
        settings.glow_strength = settings.glow_strength.clamp(0.0, 1.0);
        settings.scale = settings.scale.clamp(0.5, 3.0);
        settings.rotation = (settings.rotation.rem_euclid(360) + 45) / 90 * 90 % 360;
        Some(settings)
    }

    pub fn colours(&self) -> [&str; 4] {
        [
            &self.hour_tens_colour,
            &self.hour_units_colour,
            &self.minute_tens_colour,
            &self.minute_units_colour,
        ]
    }

    pub fn set_colours(&mut self, [hour_tens, hour_units, minute_tens, minute_units]: [String; 4]) {
        self.hour_tens_colour = hour_tens;
        self.hour_units_colour = hour_units;
        self.minute_tens_colour = minute_tens;
        self.minute_units_colour = minute_units;
    }

    pub fn block_colours(&self) -> [Rgb; 4] {
        let chosen = self.colours();
        std::array::from_fn(|block| {
            parse_colour(chosen[block])
                .or_else(|| parse_colour(DEFAULT_COLOURS[block]))
                .unwrap_or(Rgb(255, 255, 255))
        })
    }

    /// Colour and opacity of the unlit squares.
    pub fn off_colour(&self, dark: bool) -> (Rgb, f32) {
        match self.off_colour.as_deref() {
            Some(hex) => (parse_colour(hex).unwrap_or(Rgb(0x40, 0x40, 0x40)), 1.0),
            None if dark => (Rgb(255, 255, 255), 48.0 / 255.0),
            None => (Rgb(0, 0, 0), 28.0 / 255.0),
        }
    }

    /// Brightness at a time of day, allowing for night dimming.
    pub fn effective_brightness(&self, hour: u16, minute: u16) -> f64 {
        if self.night_dimming && self.is_night(hour * 60 + minute) {
            self.night_brightness
        } else {
            self.brightness
        }
    }

    /// True between the night times, including periods that cross midnight.
    fn is_night(&self, now: u16) -> bool {
        let start = parse_time(&self.night_start).unwrap_or(22 * 60);
        let end = parse_time(&self.night_end).unwrap_or(7 * 60);
        if start <= end {
            now >= start && now < end
        } else {
            now >= start || now < end
        }
    }
}

/// The portable file next to the exe if there is one, otherwise the one in %APPDATA%.
pub fn path() -> PathBuf {
    if is_portable() {
        portable_path()
    } else {
        app_data_path()
    }
}

/// The app is portable if there's a settings file next to the exe.
pub fn is_portable() -> bool {
    portable_path().exists()
}

fn portable_path() -> PathBuf {
    std::env::current_exe()
        .unwrap_or_default()
        .with_file_name("ModernTIX.settings.json")
}

fn app_data_path() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default())
        .join("ModernTIX")
        .join("settings.json")
}

/// Held while using the settings file, so the clock and the settings window take turns.
struct FileLock(HANDLE);

impl FileLock {
    fn take() -> Self {
        unsafe {
            let mutex = CreateMutexW(null(), 0, w!("Local\\ModernTIX.SettingsFile"));
            // Only ever held for a moment, so don't let a problem with it freeze the clock.
            WaitForSingleObject(mutex, 1000);
            Self(mutex)
        }
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

pub fn parse_colour(hex: &str) -> Option<Rgb> {
    let digits = hex.trim().strip_prefix('#').filter(|d| d.len() == 6)?;
    let value = u32::from_str_radix(digits, 16).ok()?;
    Some(Rgb((value >> 16) as u8, (value >> 8) as u8, value as u8))
}

/// Minutes since midnight for an "HH:mm" time.
pub fn parse_time(text: &str) -> Option<u16> {
    let (hour, minute) = text.split_once(':')?;
    let (hour, minute): (u16, u16) = (hour.parse().ok()?, minute.parse().ok()?);
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_file_written_by_version_1() {
        let settings = Settings::parse(
            r##"{
              "HourTensColour": "#FFB300", "OffColour": null, "UpdateIntervalSeconds": 1, "Use24Hour": true,
              "Brightness": 1, "Scale": 0.7, "Rotation": 90, "GlowStrength": 0.25, "Shape": "Round",
              "SmoothTransitions": true, "Theme": "Dark", "Backdrop": "Acrylic", "BackgroundOpacity": 0.5,
              "SettingsTab": 5, "Left": -70, "Top": 867.5
            }"##,
        ).unwrap();
        assert_eq!(settings.block_colours()[0], Rgb(0xFF, 0xB3, 0x00));
        assert_eq!(settings.block_colours()[1], Rgb(0x43, 0xA0, 0x47));
        assert!(settings.use24_hour && settings.smooth_transitions);
        assert_eq!(
            (settings.scale, settings.rotation, settings.shape),
            (0.7, 90, LedShape::Round)
        );
        assert_eq!((settings.left, settings.top), (Some(-70.0), Some(867.5)));
    }

    #[test]
    fn bad_values_are_corrected() {
        let settings =
            Settings::parse(r#"{ "Scale": 99, "Rotation": -90, "Glow": false }"#).unwrap();
        assert_eq!(
            (settings.scale, settings.rotation, settings.glow_strength),
            (3.0, 270, 0.0)
        );
        assert_eq!(Settings::parse("not json"), None);
    }

    #[test]
    fn saving_and_loading_keeps_everything() {
        let settings = Settings {
            off_colour: Some("#123456".into()),
            backdrop: BackdropChoice::Mica,
            click_through: true,
            hide_when_full_screen: false,
            settings_tab: 4,
            left: Some(-70.5),
            ..Settings::default()
        };
        let folder = std::env::temp_dir().join(format!("modern-tix-test-{}", std::process::id()));
        let path = folder.join("new folder").join("settings.json");
        settings.write(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
        assert_eq!(Settings::parse(&text), Some(settings));
        // The old on/off glow would override the slider if it were written out.
        assert!(!text.contains("\"Glow\""));
    }

    #[test]
    fn night_can_cross_midnight() {
        let settings =
            Settings::parse(r#"{ "NightDimming": true, "NightBrightness": 0.2 }"#).unwrap();
        assert_eq!(settings.effective_brightness(21, 59), 1.0);
        assert_eq!(settings.effective_brightness(22, 0), 0.2);
        assert_eq!(settings.effective_brightness(3, 0), 0.2);
        assert_eq!(settings.effective_brightness(7, 0), 1.0);
    }
}
