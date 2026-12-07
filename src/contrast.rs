use std::io::IsTerminal;
use std::sync::OnceLock;
use anstyle::RgbColor;
use terminal_colorsaurus::{QueryOptions, ThemeMode, color_palette};

/// Minimum WCAG contrast ratio between the usage box and the terminal background
const BOX_CONTRAST: f64 = 1.08;

/// Background color for the usage box, based on the terminal's own background.
///
/// This queries the terminal and may block (up to 1s on an unresponsive terminal), so it must
/// stay out of the data generation path. Assumes a black background when the terminal can't be
/// queried, or when stdout is redirected (querying can race with a pager for the tty).
///
/// The result is cached, so the terminal is queried at most once per process.
pub fn box_background() -> RgbColor {
    static BACKGROUND: OnceLock<RgbColor> = OnceLock::new();
    *BACKGROUND.get_or_init(query_box_background)
}

/// Does the work for `box_background`, without the caching
fn query_box_background() -> RgbColor {
    let palette = std::io::stdout()
        .is_terminal()
        .then(|| color_palette(QueryOptions::default()).ok())
        .flatten();

    match palette {
        Some(p) => {
            let (r, g, b) = p.background.scale_to_8bit();
            contrasting_shade(RgbColor(r, g, b), p.theme_mode())
        }
        None => contrasting_shade(RgbColor(0, 0, 0), ThemeMode::Dark),
    }
}

/// Blends `bg` towards white (dark themes) or black (light themes), stopping at the first shade
/// that reaches BOX_CONTRAST against `bg`. No background is darker than black or lighter than
/// white, so the result has at least that contrast against pure black / pure white as well.
fn contrasting_shade(bg: RgbColor, mode: ThemeMode) -> RgbColor {
    let target: u16 = match mode {
        ThemeMode::Dark  => 255,
        ThemeMode::Light => 0,
    };

    let blend = |channel: u8, step: u16| {
        ((channel as u32 * (255 - step) as u32 + target as u32 * step as u32) / 255) as u8
    };

    (1..=255)
        .map(|step| RgbColor(blend(bg.0, step), blend(bg.1, step), blend(bg.2, step)))
        .find(|shade| contrast_ratio(*shade, bg) >= BOX_CONTRAST)
        .unwrap_or(RgbColor(target as u8, target as u8, target as u8))
}

/// WCAG 2 contrast ratio, from 1.0 (identical) to 21.0 (black on white)
fn contrast_ratio(a: RgbColor, b: RgbColor) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// WCAG 2 relative luminance
fn luminance(color: RgbColor) -> f64 {
    let linear = |channel: u8| {
        let c = channel as f64 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };

    0.2126 * linear(color.0) + 0.7152 * linear(color.1) + 0.0722 * linear(color.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_contrasts_with_dark_backgrounds() {
        // black, VS Code dark, Dracula, Solarized dark
        for bg in [RgbColor(0, 0, 0), RgbColor(30, 30, 30), RgbColor(40, 42, 54), RgbColor(0, 43, 54)] {
            let shade = contrasting_shade(bg, ThemeMode::Dark);
            assert!(contrast_ratio(shade, bg) >= BOX_CONTRAST, "{bg:?} -> {shade:?}");
            assert!(contrast_ratio(shade, RgbColor(0, 0, 0)) >= BOX_CONTRAST, "{bg:?} -> {shade:?}");
        }
    }

    #[test]
    fn box_contrasts_with_light_backgrounds() {
        // white, GitHub light, Solarized light
        for bg in [RgbColor(255, 255, 255), RgbColor(246, 248, 250), RgbColor(253, 246, 227)] {
            let shade = contrasting_shade(bg, ThemeMode::Light);
            assert!(contrast_ratio(shade, bg) >= BOX_CONTRAST, "{bg:?} -> {shade:?}");
            assert!(contrast_ratio(shade, RgbColor(255, 255, 255)) >= BOX_CONTRAST, "{bg:?} -> {shade:?}");
        }
    }
}
