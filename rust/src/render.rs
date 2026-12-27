//! Draws the clock into a bitmap in plain code. It's 27 squares every few seconds, so there's nothing for a
//! graphics card to speed up, and not loading a graphics driver keeps memory use very low.

use crate::settings::{LedShape, Rgb, Settings};
use crate::tix_time::{BLOCK_COLUMNS, ROWS};

// Sizes at 100%, matching the .NET app.
const CELL: f64 = 18.0;
const CELL_GAP: f64 = 4.0;
const BLOCK_GAP: f64 = 14.0;
const PADDING: f64 = 14.0;
const CELL_CORNER: f64 = 4.0;
const WINDOW_CORNER: f64 = 8.0;
const GLOW_RADIUS: f64 = 12.0;

pub const DARK_BACKGROUND: Rgb = Rgb(0x20, 0x20, 0x20);
pub const LIGHT_BACKGROUND: Rgb = Rgb(0xF3, 0xF3, 0xF3);

/// How lit each square is, from 0 to 1, by block.
pub type Lit = [Vec<f32>; 4];

/// Everything that depends on size and shape, worked out once and reused for each redraw.
pub struct Renderer {
    pub width: usize,
    pub height: usize,
    /// Top-left corner of each square, by block, with rotation applied.
    cells: [Vec<(usize, usize)>; 4],
    cell_size: usize,
    /// How much of each pixel a square covers.
    cell_mask: Vec<f32>,
    /// The same square blurred, with `glow_margin` extra pixels on every side.
    glow_mask: Vec<f32>,
    glow_margin: usize,
    corner: f64,
}

impl Renderer {
    /// `scale` is the size setting multiplied by the monitor's scaling.
    pub fn new(settings: &Settings, scale: f64) -> Self {
        // Whole pixels keep the squares sharp and evenly spaced at every size.
        let pixels = |length: f64| (length * scale).round().max(1.0) as usize;
        let (cell, gap, block_gap, padding) = (
            pixels(CELL),
            pixels(CELL_GAP),
            pixels(BLOCK_GAP),
            pixels(PADDING),
        );

        let mut cells: [Vec<(usize, usize)>; 4] = Default::default();
        let mut left = padding;
        for (block, columns) in BLOCK_COLUMNS.into_iter().enumerate() {
            for i in 0..columns * ROWS {
                let (row, column) = (i / columns, i % columns);
                cells[block].push((left + column * (cell + gap), padding + row * (cell + gap)));
            }
            left += columns * (cell + gap) - gap + block_gap;
        }
        let width = left - block_gap + padding;
        let height = 2 * padding + ROWS * (cell + gap) - gap;

        for (x, y) in cells.iter_mut().flatten() {
            (*x, *y) = match settings.rotation {
                90 => (height - *y - cell, *x),
                180 => (width - *x - cell, height - *y - cell),
                270 => (*y, width - *x - cell),
                _ => (*x, *y),
            };
        }
        let sideways = settings.rotation % 180 != 0;

        let corner = match settings.shape {
            LedShape::Square => CELL_CORNER * scale,
            LedShape::Round => cell as f64 / 2.0,
        };
        let cell_mask: Vec<f32> = (0..cell * cell)
            .map(|i| coverage(i % cell, i / cell, cell, cell, corner))
            .collect();
        let glow_margin = pixels(GLOW_RADIUS);
        let glow_mask = blur(&cell_mask, cell, glow_margin);

        Self {
            width: if sideways { height } else { width },
            height: if sideways { width } else { height },
            cells,
            cell_size: cell,
            cell_mask,
            glow_mask,
            glow_margin,
            corner: WINDOW_CORNER * scale,
        }
    }

    /// Redraws the whole clock. Pixels are premultiplied BGRA, as Windows wants for a transparent window.
    /// With a backdrop, the background is left clear for Windows to fill with Acrylic or Mica.
    pub fn draw(
        &self,
        pixels: &mut [u32],
        settings: &Settings,
        dark: bool,
        backdrop: bool,
        brightness: f64,
        lit: &Lit,
    ) {
        let background = if dark {
            DARK_BACKGROUND
        } else {
            LIGHT_BACKGROUND
        };
        // Clicks fall through fully transparent pixels, so keep a trace of alpha at 0% opacity
        // to keep the whole clock draggable.
        let opacity = if backdrop {
            0.0
        } else {
            settings.background_opacity.max(1.0 / 255.0) as f32
        };
        for y in 0..self.height {
            for x in 0..self.width {
                let pixel = &mut pixels[y * self.width + x];
                *pixel = 0;
                blend(
                    pixel,
                    background,
                    opacity * coverage(x, y, self.width, self.height, self.corner),
                );
            }
        }

        let (off_colour, off_opacity) = settings.off_colour(dark);
        let colours = settings.block_colours();
        let brightness = brightness as f32;
        // The glow is cast by the lit square, so dimming the square dims its glow twice over.
        let glow = settings.glow_strength as f32 * brightness * brightness;

        for block in 0..4 {
            for (&(left, top), &level) in self.cells[block].iter().zip(&lit[block]) {
                for (i, covered) in self.cell_mask.iter().enumerate() {
                    let (x, y) = (left + i % self.cell_size, top + i / self.cell_size);
                    blend(
                        &mut pixels[y * self.width + x],
                        off_colour,
                        off_opacity * covered,
                    );
                }
                if level > 0.0 {
                    self.draw_lit(pixels, (left, top), colours[block], brightness, glow, level);
                }
            }
        }
    }

    /// One lit square over its own glow, combined first so they fade in and out as one.
    fn draw_lit(
        &self,
        pixels: &mut [u32],
        (left, top): (usize, usize),
        colour: Rgb,
        brightness: f32,
        glow: f32,
        level: f32,
    ) {
        let margin = self.glow_margin;
        let size = self.cell_size + 2 * margin;
        let glow_colour = glow_colour(colour);
        for (i, blurred) in self.glow_mask.iter().enumerate() {
            let (dx, dy) = (i % size, i / size);
            // The glow is cut off at the clock's edge.
            let (Some(x), Some(y)) = (
                (left + dx).checked_sub(margin),
                (top + dy).checked_sub(margin),
            ) else {
                continue;
            };
            if x >= self.width || y >= self.height {
                continue;
            }
            let square = match (dx.checked_sub(margin), dy.checked_sub(margin)) {
                (Some(cx), Some(cy)) if cx < self.cell_size && cy < self.cell_size => {
                    self.cell_mask[cy * self.cell_size + cx] * brightness
                }
                _ => 0.0,
            };
            let glowing = glow * blurred * (1.0 - square);
            let alpha = square + glowing;
            if alpha > 0.0 {
                let colour = mix(glow_colour, colour, square / alpha);
                blend(&mut pixels[y * self.width + x], colour, alpha * level);
            }
        }
    }
}

/// How much of a pixel falls inside a rounded rectangle, which gives smooth edges.
fn coverage(x: usize, y: usize, width: usize, height: usize, radius: f64) -> f32 {
    let from_centre = |position: usize, size: usize| {
        (position as f64 + 0.5 - size as f64 / 2.0).abs() - (size as f64 / 2.0 - radius)
    };
    let (dx, dy) = (from_centre(x, width), from_centre(y, height));
    let distance = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
    (0.5 - distance).clamp(0.0, 1.0) as f32
}

/// Gaussian blur of a square mask, growing it by `margin` on each side.
fn blur(mask: &[f32], size: usize, margin: usize) -> Vec<f32> {
    let sigma = margin as f32 / 3.0;
    let mut kernel: Vec<f32> = (0..=2 * margin)
        .map(|i| (-(i as f32 - margin as f32).powi(2) / (2.0 * sigma * sigma)).exp())
        .collect();
    let total: f32 = kernel.iter().sum();
    kernel.iter_mut().for_each(|weight| *weight /= total);

    // Across, then down: much less work than doing both at once.
    let grown = size + 2 * margin;
    let mut across = vec![0.0; grown * size];
    for y in 0..size {
        for x in 0..size {
            for (k, weight) in kernel.iter().enumerate() {
                across[y * grown + x + k] += mask[y * size + x] * weight;
            }
        }
    }
    let mut blurred = vec![0.0; grown * grown];
    for y in 0..size {
        for x in 0..grown {
            for (k, weight) in kernel.iter().enumerate() {
                blurred[(y + k) * grown + x] += across[y * grown + x] * weight;
            }
        }
    }
    blurred
}

/// The .NET app's glow is deeper than the square itself, because WPF hands its glow effect linear-light
/// colours that are then drawn as if they were ordinary ones. This does the same conversion to match it.
fn glow_colour(Rgb(r, g, b): Rgb) -> Rgb {
    let to_linear = |channel: u8| {
        let value = f32::from(channel) / 255.0;
        let linear = if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        };
        (linear * 255.0).round() as u8
    };
    Rgb(to_linear(r), to_linear(g), to_linear(b))
}

/// A colour part-way between two others: `from` at 0, `to` at 1.
fn mix(from: Rgb, to: Rgb, amount: f32) -> Rgb {
    let channel = |from: u8, to: u8| {
        (f32::from(from) + (f32::from(to) - f32::from(from)) * amount).round() as u8
    };
    Rgb(
        channel(from.0, to.0),
        channel(from.1, to.1),
        channel(from.2, to.2),
    )
}

/// Paints a colour over a premultiplied BGRA pixel.
fn blend(pixel: &mut u32, Rgb(r, g, b): Rgb, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let mix = |channel: u8, below: u8| {
        (f32::from(channel) * alpha + f32::from(below) * (1.0 - alpha) + 0.5) as u32
    };
    let [below_b, below_g, below_r, below_a] = pixel.to_le_bytes();
    *pixel =
        mix(255, below_a) << 24 | mix(r, below_r) << 16 | mix(g, below_g) << 8 | mix(b, below_b);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unlit() -> Lit {
        BLOCK_COLUMNS.map(|columns| vec![0.0; columns * ROWS])
    }

    #[test]
    fn size_matches_the_dotnet_app() {
        let mut settings = Settings::default();
        let normal = Renderer::new(&settings, 1.0);
        assert_eq!((normal.width, normal.height), (252, 90));
        settings.rotation = 90;
        let sideways = Renderer::new(&settings, 1.0);
        assert_eq!((sideways.width, sideways.height), (90, 252));
    }

    /// Draws at every size and rotation with everything lit, which would panic if anything left the bitmap.
    #[test]
    fn stays_inside_the_bitmap() {
        let lit = unlit().map(|block| vec![1.0; block.len()]);
        for rotation in [0, 90, 180, 270] {
            for tenths in 5..=30 {
                let settings = Settings {
                    rotation,
                    ..Settings::default()
                };
                let renderer = Renderer::new(&settings, f64::from(tenths) / 10.0);
                let mut pixels = vec![0; renderer.width * renderer.height];
                renderer.draw(&mut pixels, &settings, true, false, 1.0, &lit);
            }
        }
    }

    #[test]
    fn rotation_moves_the_hour_tens() {
        let centre_of_first = |rotation| {
            let settings = Settings {
                rotation,
                ..Settings::default()
            };
            let renderer = Renderer::new(&settings, 1.0);
            renderer.cells[0][0]
        };
        assert_eq!(centre_of_first(0), (14, 14)); // top left
        assert_eq!(centre_of_first(90), (58, 14)); // top right
        assert_eq!(centre_of_first(180), (220, 58)); // bottom right
        assert_eq!(centre_of_first(270), (14, 220)); // bottom left
    }

    #[test]
    fn a_lit_square_is_its_full_colour() {
        let settings = Settings::default();
        let renderer = Renderer::new(&settings, 1.0);
        let mut lit = unlit();
        lit[0][0] = 1.0;
        let mut pixels = vec![0; renderer.width * renderer.height];
        renderer.draw(&mut pixels, &settings, true, false, 1.0, &lit);
        assert_eq!(pixels[23 * renderer.width + 23], 0xFFE53935);
    }

    #[test]
    fn floating_leds_leave_a_trace_to_grab() {
        let settings = Settings {
            background_opacity: 0.0,
            ..Settings::default()
        };
        let renderer = Renderer::new(&settings, 1.0);
        let mut pixels = vec![0; renderer.width * renderer.height];
        renderer.draw(&mut pixels, &settings, true, false, 1.0, &unlit());
        assert_eq!(pixels[45 * renderer.width + 5] >> 24, 1);
    }
}
