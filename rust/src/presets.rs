//! Ready-made colour schemes for the four blocks.

use std::ptr::null_mut;

use windows_sys::Win32::System::Registry::*;
use windows_sys::core::w;

use crate::settings::{DEFAULT_COLOURS, Rgb, Settings};

pub const NAMES: [&str; 6] = [
    "Classic TIX",
    "Windows accent colour",
    "Monochrome",
    "Warm night",
    "Ocean",
    "Neon",
];

/// A preset's colours, which can depend on whether the theme is dark.
pub fn colours(preset: usize, dark: bool) -> [String; 4] {
    match preset {
        0 => DEFAULT_COLOURS,
        1 => return std::array::from_fn(|_| accent_colour().to_hex()),
        2 if dark => ["#F2F2F2"; 4],
        2 => ["#2B2B2B"; 4],
        3 => ["#FFB300", "#FB8C00", "#F4511E", "#FFB300"],
        4 => ["#26C6DA", "#29B6F6", "#5C6BC0", "#26C6DA"],
        _ => ["#FF1744", "#00E676", "#2979FF", "#FFEA00"],
    }
    .map(String::from)
}

/// The preset the current colours match, if they haven't been customised.
pub fn matching(settings: &Settings, dark: bool) -> Option<usize> {
    let current = settings.colours();
    (0..NAMES.len()).find(|preset| {
        let preset = colours(*preset, dark);
        preset
            .iter()
            .zip(current)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
    })
}

fn accent_colour() -> Rgb {
    // Stored as 0xAABBGGRR. The fallback is Windows' own default blue.
    let mut colour: u32 = 0xFFD47800;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\DWM"),
            w!("AccentColor"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut colour).cast(),
            &mut size,
        );
    }
    let [r, g, b, _] = colour.to_le_bytes();
    Rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_is_recognised_once_applied() {
        for dark in [false, true] {
            for preset in 0..NAMES.len() {
                let mut settings = Settings::default();
                settings.set_colours(colours(preset, dark));
                assert_eq!(matching(&settings, dark), Some(preset));
            }
        }
    }

    #[test]
    fn changed_colours_are_custom() {
        let settings = Settings {
            minute_tens_colour: "#010203".into(),
            ..Settings::default()
        };
        assert_eq!(matching(&settings, true), None);
    }
}
