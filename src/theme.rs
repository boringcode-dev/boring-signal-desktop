use iced::Color;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeKey {
    #[default]
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DensityKey {
    #[default]
    Comfortable,
    Compact,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub bg: Color,
    pub card: Color,
    pub card_hover: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub border: Color,
}

/// One-time port of the web app's `--bg`, `--surface`, `--surface-raised`,
/// `--text`, `--muted`, `--accent`, and `--border` tokens.
pub fn palette(theme: ThemeKey) -> Palette {
    match theme {
        ThemeKey::Light => Palette {
            bg: rgb(0xf7, 0xf3, 0xec),
            card: rgb(0xff, 0xfd, 0xf8),
            card_hover: rgb(0xf3, 0xee, 0xe4),
            text: rgb(0x22, 0x1f, 0x1a),
            muted: rgb(0x6b, 0x62, 0x57),
            accent: rgb(0xb8, 0x43, 0x1a),
            border: rgb(0xde, 0xd5, 0xc6),
        },
        ThemeKey::Dark => Palette {
            bg: rgb(0x0e, 0x14, 0x1b),
            card: rgb(0x12, 0x1b, 0x24),
            card_hover: rgb(0x17, 0x21, 0x2c),
            text: rgb(0xe9, 0xee, 0xf4),
            muted: rgb(0x93, 0xa3, 0xb4),
            accent: rgb(0xfb, 0x92, 0x3c),
            border: rgb(0x29, 0x37, 0x46),
        },
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_light_and_dark_differ() {
        let light = palette(ThemeKey::Light);
        let dark = palette(ThemeKey::Dark);
        assert_ne!(light.bg, dark.bg);
        assert_ne!(light.text, dark.text);
        assert_ne!(light.accent, dark.accent);
    }
}
