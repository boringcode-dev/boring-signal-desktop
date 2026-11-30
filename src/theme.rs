use iced::Color;
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeKey {
    #[default]
    Auto,
    Ink,
    Paper,
    Sepia,
    Terminal,
    Glacier,
    Ember,
}

impl ThemeKey {
    pub fn parse(raw: &str) -> Option<ThemeKey> {
        Some(match raw {
            "auto" => ThemeKey::Auto,
            "ink" | "dark" => ThemeKey::Ink,
            "paper" | "light" => ThemeKey::Paper,
            "sepia" => ThemeKey::Sepia,
            "terminal" => ThemeKey::Terminal,
            "glacier" => ThemeKey::Glacier,
            "ember" => ThemeKey::Ember,
            _ => return None,
        })
    }

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            ThemeKey::Auto => "Auto",
            ThemeKey::Ink => "Ink",
            ThemeKey::Paper => "Paper",
            ThemeKey::Sepia => "Sepia",
            ThemeKey::Terminal => "Terminal",
            ThemeKey::Glacier => "Glacier",
            ThemeKey::Ember => "Ember",
        }
    }

    #[allow(dead_code)]
    pub fn description(self) -> &'static str {
        match self {
            ThemeKey::Auto => "Follows device",
            ThemeKey::Ink => "Dark",
            ThemeKey::Paper => "Light",
            ThemeKey::Sepia => "Warm",
            ThemeKey::Terminal => "High contrast",
            ThemeKey::Glacier => "Cool light",
            ThemeKey::Ember => "Warm dark",
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, ThemeKey::Ink | ThemeKey::Terminal | ThemeKey::Ember)
    }
}

impl<'de> Deserialize<'de> for ThemeKey {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        ThemeKey::parse(&raw).ok_or_else(|| {
            serde::de::Error::unknown_variant(
                &raw,
                &[
                    "auto", "ink", "paper", "sepia", "terminal", "glacier", "ember",
                ],
            )
        })
    }
}

pub fn display_font() -> iced::Font {
    iced::Font {
        family: iced::font::Family::Serif,
        weight: iced::font::Weight::Semibold,
        ..iced::Font::DEFAULT
    }
}

pub fn resolve(preference: ThemeKey, system_dark: bool) -> ThemeKey {
    match preference {
        ThemeKey::Auto => {
            if system_dark {
                ThemeKey::Ink
            } else {
                ThemeKey::Paper
            }
        }
        other => other,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DensityKey {
    #[default]
    Comfortable,
    Compact,
}

impl DensityKey {
    pub fn parse(raw: &str) -> Option<DensityKey> {
        Some(match raw {
            "comfortable" | "current" => DensityKey::Comfortable,
            "compact" => DensityKey::Compact,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub bg: Color,
    pub bg_top: Color,
    pub surface: Color,
    pub surface_raised: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub danger: Color,
    pub warning: Color,
}

/// Ported from the web app's CSS custom properties.
pub fn palette(theme: ThemeKey) -> Palette {
    match resolve(theme, false) {
        ThemeKey::Ink | ThemeKey::Auto => Palette {
            bg: rgb(0x0e141b),
            bg_top: rgb(0x121a23),
            surface: rgb(0x121b24),
            surface_raised: rgb(0x17212c),
            border: rgb(0x293746),
            border_strong: rgb(0x3b4d5f),
            text: rgb(0xe9eef4),
            muted: rgb(0x93a3b4),
            accent: rgb(0xfb923c),
            accent_soft: rgba(251, 146, 60, 0.13),
            danger: rgb(0xf87171),
            warning: rgb(0xfbbf24),
        },
        ThemeKey::Paper => Palette {
            bg: rgb(0xf7f3ec),
            bg_top: rgb(0xfbf8f2),
            surface: rgb(0xfffdf8),
            surface_raised: rgb(0xf3eee4),
            border: rgb(0xded5c6),
            border_strong: rgb(0xc8bcaa),
            text: rgb(0x221f1a),
            muted: rgb(0x6b6257),
            accent: rgb(0xb8431a),
            accent_soft: rgba(184, 67, 26, 0.1),
            danger: rgb(0xb42318),
            warning: rgb(0x9a6700),
        },
        ThemeKey::Sepia => Palette {
            bg: rgb(0xefe4d0),
            bg_top: rgb(0xf5ecdc),
            surface: rgb(0xf8efdd),
            surface_raised: rgb(0xeadfc9),
            border: rgb(0xd6c7ac),
            border_strong: rgb(0xbfae8f),
            text: rgb(0x2e2418),
            muted: rgb(0x6f5f49),
            accent: rgb(0x4f623a),
            accent_soft: rgba(79, 98, 58, 0.12),
            danger: rgb(0x9f2d20),
            warning: rgb(0x8a5a00),
        },
        ThemeKey::Terminal => Palette {
            bg: rgb(0x050b07),
            bg_top: rgb(0x07110b),
            surface: rgb(0x0a130d),
            surface_raised: rgb(0x0f1c14),
            border: rgb(0x1d3325),
            border_strong: rgb(0x2a4a35),
            text: rgb(0xd7ffe3),
            muted: rgb(0x7fae8e),
            accent: rgb(0x34d399),
            accent_soft: rgba(52, 211, 153, 0.12),
            danger: rgb(0xff7b72),
            warning: rgb(0xe3b341),
        },
        ThemeKey::Glacier => Palette {
            bg: rgb(0xe8f0f4),
            bg_top: rgb(0xf1f7fa),
            surface: rgb(0xf9fcfd),
            surface_raised: rgb(0xeaf2f5),
            border: rgb(0xc9dce3),
            border_strong: rgb(0xa9c4ce),
            text: rgb(0x15262e),
            muted: rgb(0x516a75),
            accent: rgb(0x0f766e),
            accent_soft: rgba(15, 118, 110, 0.1),
            danger: rgb(0xb42318),
            warning: rgb(0x9a6700),
        },
        ThemeKey::Ember => Palette {
            bg: rgb(0x17100d),
            bg_top: rgb(0x1c1410),
            surface: rgb(0x201612),
            surface_raised: rgb(0x291c16),
            border: rgb(0x3a2a22),
            border_strong: rgb(0x523c30),
            text: rgb(0xf5e9e2),
            muted: rgb(0xb09a8e),
            accent: rgb(0xfbbf24),
            accent_soft: rgba(251, 191, 36, 0.12),
            danger: rgb(0xff8a80),
            warning: rgb(0xfbbf24),
        },
    }
}

fn rgb(hex: u32) -> Color {
    Color::from_rgb(
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
    )
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_resolves_with_the_system() {
        assert_eq!(resolve(ThemeKey::Auto, true), ThemeKey::Ink);
        assert_eq!(resolve(ThemeKey::Auto, false), ThemeKey::Paper);
        assert_eq!(resolve(ThemeKey::Sepia, true), ThemeKey::Sepia);
    }

    #[test]
    fn every_theme_has_a_distinct_background() {
        let keys = [
            ThemeKey::Ink,
            ThemeKey::Paper,
            ThemeKey::Sepia,
            ThemeKey::Terminal,
            ThemeKey::Glacier,
            ThemeKey::Ember,
        ];
        let backgrounds: std::collections::HashSet<String> = keys
            .iter()
            .map(|key| format!("{:?}", palette(*key).bg))
            .collect();
        assert_eq!(backgrounds.len(), keys.len());
    }

    #[test]
    fn old_theme_values_still_parse() {
        assert_eq!(
            serde_json::from_str::<ThemeKey>("\"light\"").unwrap(),
            ThemeKey::Paper
        );
        assert_eq!(
            serde_json::from_str::<ThemeKey>("\"dark\"").unwrap(),
            ThemeKey::Ink
        );
        assert_eq!(
            serde_json::from_str::<ThemeKey>("\"sepia\"").unwrap(),
            ThemeKey::Sepia
        );
        assert!(serde_json::from_str::<ThemeKey>("\"banana\"").is_err());
    }
}
