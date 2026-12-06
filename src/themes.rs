//! Built-in color themes.
//!
//! Only the base surfaces, text and accent colors live here. The Slint `Theme`
//! global derives washes, borders and gradients from them, so adding a theme
//! never means duplicating alpha tints or gradient stops.

/// One selectable palette. Colors are `0xAARRGGBB`, ready for
/// `slint::Color::from_argb_encoded`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeDef {
    pub name: &'static str,
    pub light: bool,
    pub background: u32,
    pub surface: u32,
    pub surface_elevated: u32,
    pub border: u32,
    pub text: u32,
    pub text_secondary: u32,
    pub accent: u32,
    pub accent_2: u32,
    pub success: u32,
    pub error: u32,
    pub field: u32,
    pub action_fill: u32,
    pub action_fill_hover: u32,
    pub border_hover: u32,
    pub shadow: u32,
}

pub const DEFAULT_THEME: &str = "Midnight";

pub const THEMES: &[ThemeDef] = &[
    ThemeDef {
        name: "Midnight",
        light: false,
        background: 0xFF0F0F12,
        surface: 0xFF1A1A21,
        surface_elevated: 0xFF22222B,
        border: 0xFF2A2A32,
        text: 0xFFE8E8ED,
        text_secondary: 0xFF8A8A96,
        accent: 0xFF00E5FF,
        accent_2: 0xFF9B51E0,
        success: 0xFF3DDC97,
        error: 0xFFFF5C7A,
        field: 0xFF121217,
        action_fill: 0xFF141419,
        action_fill_hover: 0xFF1B1B23,
        border_hover: 0xFF3A3A46,
        shadow: 0x66000000,
    },
    ThemeDef {
        name: "Graphite",
        light: false,
        background: 0xFF141619,
        surface: 0xFF1C1F24,
        surface_elevated: 0xFF24282F,
        border: 0xFF2E333B,
        text: 0xFFE6E9EF,
        text_secondary: 0xFF8B94A3,
        accent: 0xFF6EA8FE,
        accent_2: 0xFFA78BFA,
        success: 0xFF4ADE80,
        error: 0xFFF87171,
        field: 0xFF101215,
        action_fill: 0xFF131519,
        action_fill_hover: 0xFF1A1E24,
        border_hover: 0xFF3B424D,
        shadow: 0x66000000,
    },
    ThemeDef {
        name: "Ocean",
        light: false,
        background: 0xFF071018,
        surface: 0xFF0D1B26,
        surface_elevated: 0xFF132433,
        border: 0xFF1C3142,
        text: 0xFFE4F0F7,
        text_secondary: 0xFF7E97A8,
        accent: 0xFF22D3EE,
        accent_2: 0xFF3B82F6,
        success: 0xFF34D399,
        error: 0xFFFB7185,
        field: 0xFF08131C,
        action_fill: 0xFF0A1620,
        action_fill_hover: 0xFF102130,
        border_hover: 0xFF27455B,
        shadow: 0x73000000,
    },
    ThemeDef {
        name: "Aurora",
        light: false,
        background: 0xFF0A1210,
        surface: 0xFF111D19,
        surface_elevated: 0xFF172621,
        border: 0xFF203830,
        text: 0xFFE3F2EC,
        text_secondary: 0xFF7FA295,
        accent: 0xFF34D399,
        accent_2: 0xFFA3E635,
        success: 0xFF4ADE80,
        error: 0xFFF87171,
        field: 0xFF0C1512,
        action_fill: 0xFF0D1714,
        action_fill_hover: 0xFF14231E,
        border_hover: 0xFF2C4A40,
        shadow: 0x66000000,
    },
    ThemeDef {
        name: "Ember",
        light: false,
        background: 0xFF140F0B,
        surface: 0xFF1F1710,
        surface_elevated: 0xFF291F15,
        border: 0xFF3A2B1D,
        text: 0xFFF4E8DB,
        text_secondary: 0xFFA6907A,
        accent: 0xFFF59E0B,
        accent_2: 0xFFF43F5E,
        success: 0xFF84CC16,
        error: 0xFFEF4444,
        field: 0xFF160F0A,
        action_fill: 0xFF19120C,
        action_fill_hover: 0xFF241A11,
        border_hover: 0xFF4A3623,
        shadow: 0x73000000,
    },
    ThemeDef {
        name: "Rosewood",
        light: false,
        background: 0xFF150F14,
        surface: 0xFF201620,
        surface_elevated: 0xFF2A1D2A,
        border: 0xFF3A2A39,
        text: 0xFFF3E8F1,
        text_secondary: 0xFFA88AA3,
        accent: 0xFFF472B6,
        accent_2: 0xFFC084FC,
        success: 0xFF4ADE80,
        error: 0xFFFB7185,
        field: 0xFF170F16,
        action_fill: 0xFF1A1119,
        action_fill_hover: 0xFF251A24,
        border_hover: 0xFF4A3447,
        shadow: 0x73000000,
    },
    ThemeDef {
        name: "Nord",
        light: false,
        background: 0xFF12161C,
        surface: 0xFF1B222B,
        surface_elevated: 0xFF242D38,
        border: 0xFF2E3A47,
        text: 0xFFE5EAF0,
        text_secondary: 0xFF8B9AAB,
        accent: 0xFF88C0D0,
        accent_2: 0xFFB48EAD,
        success: 0xFFA3BE8C,
        error: 0xFFE07A85,
        field: 0xFF0F1318,
        action_fill: 0xFF11161C,
        action_fill_hover: 0xFF1A222B,
        border_hover: 0xFF3B4A5A,
        shadow: 0x66000000,
    },
    ThemeDef {
        name: "Paper",
        light: true,
        background: 0xFFF4F5F7,
        surface: 0xFFFFFFFF,
        surface_elevated: 0xFFF7F8FC,
        border: 0xFFE2E5EA,
        text: 0xFF1B1F24,
        text_secondary: 0xFF5F6B7A,
        accent: 0xFF4F46E5,
        accent_2: 0xFF0EA5E9,
        success: 0xFF047857,
        error: 0xFFDC2626,
        field: 0xFFFFFFFF,
        action_fill: 0xFFFFFFFF,
        action_fill_hover: 0xFFEEF1F6,
        border_hover: 0xFFC9D0DB,
        shadow: 0x24000000,
    },
    ThemeDef {
        name: "Sakura",
        light: true,
        background: 0xFFFBF5F4,
        surface: 0xFFFFFFFF,
        surface_elevated: 0xFFFDF7F7,
        border: 0xFFEEDFE0,
        text: 0xFF2B1D22,
        text_secondary: 0xFF7A6468,
        accent: 0xFFBE185D,
        accent_2: 0xFFF59E0B,
        success: 0xFF15803D,
        error: 0xFFDC2626,
        field: 0xFFFFFFFF,
        action_fill: 0xFFFFFFFF,
        action_fill_hover: 0xFFF7EBEC,
        border_hover: 0xFFDCC7CA,
        shadow: 0x1F000000,
    },
    ThemeDef {
        name: "Mint",
        light: true,
        background: 0xFFF2F7F5,
        surface: 0xFFFFFFFF,
        surface_elevated: 0xFFF5FAF8,
        border: 0xFFDCE8E3,
        text: 0xFF1C2A26,
        text_secondary: 0xFF5E736C,
        accent: 0xFF0F766E,
        accent_2: 0xFF6366F1,
        success: 0xFF15803D,
        error: 0xFFDC2626,
        field: 0xFFFFFFFF,
        action_fill: 0xFFFFFFFF,
        action_fill_hover: 0xFFE9F2EF,
        border_hover: 0xFFC3D6CF,
        shadow: 0x1F000000,
    },
];

/// Look up a theme by name, falling back to the default for unknown or empty
/// names (for example a settings file written by a future build).
pub fn theme_by_name(name: &str) -> &'static ThemeDef {
    THEMES
        .iter()
        .find(|theme| theme.name.eq_ignore_ascii_case(name))
        .unwrap_or(&THEMES[0])
}

/// Canonical name for storage and for matching the picker's selected card.
pub fn normalize_theme(name: &str) -> &'static str {
    theme_by_name(name).name
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(value: u32) -> f64 {
        let value = value as f64 / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }

    fn luminance(color: u32) -> f64 {
        let r = channel((color >> 16) & 0xFF);
        let g = channel((color >> 8) & 0xFF);
        let b = channel(color & 0xFF);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    fn contrast(a: u32, b: u32) -> f64 {
        let (lighter, darker) = {
            let (a, b) = (luminance(a), luminance(b));
            if a > b { (a, b) } else { (b, a) }
        };
        (lighter + 0.05) / (darker + 0.05)
    }

    #[test]
    fn palette_text_and_status_colors_stay_readable() {
        for theme in THEMES {
            let pairs = [
                ("text/background", theme.text, theme.background),
                ("text/surface", theme.text, theme.surface),
                ("text/surface-elevated", theme.text, theme.surface_elevated),
                ("text/field", theme.text, theme.field),
                ("text/action-fill", theme.text, theme.action_fill),
                ("secondary/background", theme.text_secondary, theme.background),
                ("secondary/surface", theme.text_secondary, theme.surface),
                ("accent/surface", theme.accent, theme.surface),
                ("success/surface", theme.success, theme.surface),
                ("error/surface", theme.error, theme.surface),
            ];
            for (label, foreground, background) in pairs {
                let ratio = contrast(foreground, background);
                assert!(
                    ratio >= 4.5,
                    "{}: {label} is {ratio:.2}:1, below WCAG AA 4.5:1",
                    theme.name
                );
            }
        }
    }

    #[test]
    fn catalog_has_ten_unique_named_themes() {
        assert_eq!(THEMES.len(), 10);
        for (index, theme) in THEMES.iter().enumerate() {
            assert!(!theme.name.is_empty());
            assert!(
                !THEMES[..index]
                    .iter()
                    .any(|other| other.name.eq_ignore_ascii_case(theme.name)),
                "duplicate theme name: {}",
                theme.name
            );
            assert_ne!(theme.background >> 24, 0, "{} is transparent", theme.name);
            assert_ne!(theme.surface >> 24, 0, "{} is transparent", theme.name);
        }
    }

    #[test]
    fn catalog_has_dark_and_light_palettes() {
        assert!(THEMES.iter().any(|theme| !theme.light));
        assert!(THEMES.iter().filter(|theme| theme.light).count() >= 3);
    }

    #[test]
    fn unknown_theme_falls_back_to_default() {
        assert_eq!(normalize_theme(""), DEFAULT_THEME);
        assert_eq!(normalize_theme("does not exist"), DEFAULT_THEME);
    }

    #[test]
    fn lookup_is_case_insensitive_and_canonical() {
        assert_eq!(normalize_theme("paper"), "Paper");
        assert_eq!(normalize_theme("MIDNIGHT"), "Midnight");
    }

    #[test]
    fn accents_differ_within_each_theme() {
        for theme in THEMES {
            assert_ne!(theme.accent, theme.accent_2, "{} has one accent color", theme.name);
        }
    }

    /// The literals in `ui/theme.slint` keep the design previews usable before
    /// Rust applies the saved theme. Keep them from drifting away from Midnight.
    #[test]
    fn slint_defaults_match_midnight() {
        let source = include_str!("../ui/theme.slint");
        let midnight = &THEMES[0];
        let fields = [
            ("background", midnight.background),
            ("surface", midnight.surface),
            ("surface-elevated", midnight.surface_elevated),
            ("border", midnight.border),
            ("border-hover", midnight.border_hover),
            ("text", midnight.text),
            ("text-secondary", midnight.text_secondary),
            ("accent", midnight.accent),
            ("accent-2", midnight.accent_2),
            ("success", midnight.success),
            ("error", midnight.error),
            ("field", midnight.field),
            ("action-fill", midnight.action_fill),
            ("action-fill-hover", midnight.action_fill_hover),
            ("shadow", midnight.shadow),
        ];

        for (name, expected) in fields {
            let needle = format!("in-out property <color> {name}:");
            let line = source
                .lines()
                .find(|line| line.trim_start().starts_with(&needle))
                .unwrap_or_else(|| panic!("missing Theme.{name} in ui/theme.slint"));
            let literal = line
                .split('#')
                .nth(1)
                .unwrap_or_else(|| panic!("Theme.{name} has no color literal"))
                .trim()
                .trim_end_matches(';');

            // Slint writes opaque colors as #RRGGBB and translucent ones as
            // #RRGGBBAA, while ThemeDef stores 0xAARRGGBB.
            let actual = match literal.len() {
                6 => 0xFF00_0000 | u32::from_str_radix(literal, 16).expect("six-digit color"),
                8 => {
                    let rgba = u32::from_str_radix(literal, 16).expect("eight-digit color");
                    (rgba >> 8) | ((rgba & 0xFF) << 24)
                }
                _ => panic!("unexpected color literal #{literal} for Theme.{name}"),
            };
            assert_eq!(actual, expected, "Theme.{name} drifted from Midnight");
        }
    }
}
