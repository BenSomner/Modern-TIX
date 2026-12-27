//! Reads the same settings file as the .NET app. The prototype never writes to it, so changes made from
//! its menu last until it closes and can't affect the real app.

use std::path::PathBuf;

use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub enum ThemeChoice {
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub enum LedShape {
    Square,
    Round,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub u8, pub u8, pub u8);

const DEFAULT_COLOURS: [&str; 4] = ["#E53935", "#43A047", "#1E88E5", "#E53935"];

/// The clock's share of the settings; anything else in the file is ignored.
#[derive(Clone, Debug, Deserialize)]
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
    pub glow: Option<bool>,
    pub shape: LedShape,
    pub smooth_transitions: bool,
    pub always_on_top: bool,
    pub lock_position: bool,
    pub theme: ThemeChoice,
    pub background_opacity: f64,
    pub night_dimming: bool,
    pub night_start: String,
    pub night_end: String,
    pub night_brightness: f64,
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
            always_on_top: true,
            lock_position: false,
            theme: ThemeChoice::System,
            background_opacity: 1.0,
            night_dimming: false,
            night_start: "22:00".into(),
            night_end: "07:00".into(),
            night_brightness: 0.35,
            left: None,
            top: None,
        }
    }
}

impl Settings {
    /// Loads the portable file next to the exe if there is one, otherwise the one in %APPDATA%.
    pub fn load() -> Self {
        let portable = std::env::current_exe()
            .ok()
            .map(|exe| exe.with_file_name("ModernTIX.settings.json"))
            .filter(|path| path.exists());
        let app_data = std::env::var_os("APPDATA").map(|folder| {
            PathBuf::from(folder)
                .join("ModernTIX")
                .join("settings.json")
        });

        portable
            .or(app_data)
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    fn parse(text: &str) -> Self {
        let mut settings: Self =
            serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_default();
        if settings.glow == Some(false) {
            settings.glow_strength = 0.0;
        }
        settings.update_interval_seconds = settings.update_interval_seconds.clamp(1, 3600);
        settings.brightness = settings.brightness.clamp(0.2, 1.0);
        settings.night_brightness = settings.night_brightness.clamp(0.05, 1.0);
        settings.background_opacity = settings.background_opacity.clamp(0.0, 1.0);
        settings.glow_strength = settings.glow_strength.clamp(0.0, 1.0);
        settings.scale = settings.scale.clamp(0.5, 3.0);
        settings.rotation = (settings.rotation.rem_euclid(360) + 45) / 90 * 90 % 360;
        settings
    }

    pub fn block_colours(&self) -> [Rgb; 4] {
        let chosen = [
            &self.hour_tens_colour,
            &self.hour_units_colour,
            &self.minute_tens_colour,
            &self.minute_units_colour,
        ];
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

fn parse_colour(hex: &str) -> Option<Rgb> {
    let digits = hex.trim().strip_prefix('#').filter(|d| d.len() == 6)?;
    let value = u32::from_str_radix(digits, 16).ok()?;
    Some(Rgb((value >> 16) as u8, (value >> 8) as u8, value as u8))
}

/// Minutes since midnight for an "HH:mm" time.
fn parse_time(text: &str) -> Option<u16> {
    let (hour, minute) = text.split_once(':')?;
    let (hour, minute): (u16, u16) = (hour.parse().ok()?, minute.parse().ok()?);
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_file_written_by_the_dotnet_app() {
        let settings = Settings::parse(
            r##"{
              "HourTensColour": "#FFB300", "OffColour": null, "UpdateIntervalSeconds": 1, "Use24Hour": true,
              "Brightness": 1, "Scale": 0.7, "Rotation": 90, "GlowStrength": 0.25, "Shape": "Round",
              "SmoothTransitions": true, "Theme": "Dark", "Backdrop": "Acrylic", "BackgroundOpacity": 0.5,
              "SettingsTab": 5, "Left": -70, "Top": 867.5
            }"##,
        );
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
        let settings = Settings::parse(r#"{ "Scale": 99, "Rotation": -90, "Glow": false }"#);
        assert_eq!(
            (settings.scale, settings.rotation, settings.glow_strength),
            (3.0, 270, 0.0)
        );
        assert_eq!(Settings::parse("not json").scale, 1.0);
    }

    #[test]
    fn night_can_cross_midnight() {
        let settings = Settings::parse(r#"{ "NightDimming": true, "NightBrightness": 0.2 }"#);
        assert_eq!(settings.effective_brightness(21, 59), 1.0);
        assert_eq!(settings.effective_brightness(22, 0), 0.2);
        assert_eq!(settings.effective_brightness(3, 0), 0.2);
        assert_eq!(settings.effective_brightness(7, 0), 1.0);
    }
}
