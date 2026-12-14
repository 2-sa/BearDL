use beardl_core::models::ThemeMode;
use gpui::{Rgba, WindowAppearance, rgb, rgba};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub bg: Rgba,
    pub sidebar_bg: Rgba,
    pub card_bg: Rgba,
    pub elevated_bg: Rgba,
    pub surface_alt: Rgba,
    pub input_bg: Rgba,
    pub border: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub accent_pressed: Rgba,
    pub accent_border: Rgba,
    pub accent_fg: Rgba,
    pub accent_subtle: Rgba,
    pub accent_subtle_border: Rgba,
    pub subtle_hover: Rgba,
    pub thumbnail_bg: Rgba,
    pub success: Rgba,
    pub warning: Rgba,
    pub error: Rgba,
    pub track_bg: Rgba,
    pub status_running_bg: Rgba,
    pub status_running_fg: Rgba,
    pub status_success_bg: Rgba,
    pub status_success_fg: Rgba,
    pub status_warning_bg: Rgba,
    pub status_warning_fg: Rgba,
    pub status_error_bg: Rgba,
    pub status_error_fg: Rgba,
    pub pill_neutral_bg: Rgba,
    pub pill_neutral_fg: Rgba,
    pub popup_bg: Rgba,
    pub popup_border: Rgba,
    pub control_bg: Rgba,
    pub control_hover_bg: Rgba,
    pub control_pressed_bg: Rgba,
    pub control_border: Rgba,
    pub footer_bg: Rgba,
    pub divider: Rgba,
}

impl ThemePalette {
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            bg: rgb(0x202020),
            sidebar_bg: rgb(0x202020),
            card_bg: rgba(0x242429b3),
            elevated_bg: rgba(0x2b2b32d9),
            surface_alt: rgb(0x1b1b1f),
            input_bg: rgba(0x141418cc),
            border: rgba(0xffffff1f),
            text: rgb(0xfafafa),
            muted: rgb(0xa1a1aa),
            accent: rgb(0xe04f44),
            accent_hover: rgb(0xeb6358),
            accent_pressed: rgb(0xc93f35),
            accent_border: rgba(0xff8a8040),
            accent_fg: rgb(0xff8a80),
            accent_subtle: rgba(0xe04f4424),
            accent_subtle_border: rgba(0xe04f4459),
            subtle_hover: rgba(0xffffff14),
            thumbnail_bg: rgb(0x18181c),
            success: rgb(0x3fb950),
            warning: rgb(0xe5a93c),
            error: rgb(0xf85149),
            track_bg: rgb(0x3f3f46),
            status_running_bg: rgba(0x3b82f626),
            status_running_fg: rgb(0x60a5fa),
            status_success_bg: rgba(0x3fb95024),
            status_success_fg: rgb(0x3fb950),
            status_warning_bg: rgba(0xe5a93c26),
            status_warning_fg: rgb(0xe5a93c),
            status_error_bg: rgba(0xf8514926),
            status_error_fg: rgb(0xf85149),
            pill_neutral_bg: rgba(0xffffff14),
            pill_neutral_fg: rgba(0xffffffc7),
            popup_bg: rgb(0x2c2c34),
            popup_border: rgba(0xffffff26),
            control_bg: rgba(0xffffff0f),
            control_hover_bg: rgba(0xffffff19),
            control_pressed_bg: rgba(0xffffff0a),
            control_border: rgba(0xffffff1c),
            footer_bg: rgb(0x1f1f24),
            divider: rgba(0xffffff14),
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            bg: rgb(0xf3f3f3),
            sidebar_bg: rgb(0xf3f3f3),
            card_bg: rgba(0xffffffcc),
            elevated_bg: rgba(0xffffffeb),
            surface_alt: rgb(0xeaecef),
            input_bg: rgb(0xfafafa),
            border: rgba(0x00000017),
            text: rgb(0x18181b),
            muted: rgb(0x52525b),
            accent: rgb(0xc93b31),
            accent_hover: rgb(0xb53228),
            accent_pressed: rgb(0x9e2a21),
            accent_border: rgba(0x9e2a2133),
            accent_fg: rgb(0xb32d24),
            accent_subtle: rgba(0xc93b3118),
            accent_subtle_border: rgba(0xc93b3145),
            subtle_hover: rgba(0x0000000d),
            thumbnail_bg: rgb(0xeaecef),
            success: rgb(0x157f3d),
            warning: rgb(0xb45309),
            error: rgb(0xcf222e),
            track_bg: rgb(0xd4d4d8),
            status_running_bg: rgba(0x2563eb1a),
            status_running_fg: rgb(0x1d4ed8),
            status_success_bg: rgba(0x1a7f371a),
            status_success_fg: rgb(0x157f3d),
            status_warning_bg: rgba(0xb453091a),
            status_warning_fg: rgb(0xb45309),
            status_error_bg: rgba(0xcf222e1a),
            status_error_fg: rgb(0xcf222e),
            pill_neutral_bg: rgba(0x0000000d),
            pill_neutral_fg: rgba(0x000000b3),
            popup_bg: rgb(0xfcfcfc),
            popup_border: rgba(0x0000001f),
            control_bg: rgba(0xffffffd9),
            control_hover_bg: rgba(0xf3f4f6ff),
            control_pressed_bg: rgba(0x00000014),
            control_border: rgba(0x0000001c),
            footer_bg: rgb(0xf3f3f5),
            divider: rgba(0x00000012),
        }
    }

    pub fn resolve(mode: ThemeMode, appearance: WindowAppearance) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
            ThemeMode::System => {
                if matches!(
                    appearance,
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                ) {
                    Self::dark()
                } else {
                    Self::light()
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_light_and_dark_override_system_appearance() {
        let light = ThemePalette::resolve(ThemeMode::Light, WindowAppearance::Dark);
        assert!(!light.is_dark);
        assert_eq!(light.bg, rgb(0xf3f3f3));
        assert_eq!(light.sidebar_bg, rgb(0xf3f3f3));
        assert_eq!(light.card_bg, rgba(0xffffffcc));
        assert_eq!(light.elevated_bg, rgba(0xffffffeb));
        assert_eq!(light.accent, rgb(0xc93b31));
        assert_eq!(light.accent_hover, rgb(0xb53228));
        assert_eq!(light.accent_pressed, rgb(0x9e2a21));
        assert_eq!(light.accent_border, rgba(0x9e2a2133));
        assert_eq!(light.accent_fg, rgb(0xb32d24));
        assert_eq!(light.status_running_fg, rgb(0x1d4ed8));
        assert_eq!(light.status_success_fg, rgb(0x157f3d));
        assert_eq!(light.status_warning_fg, rgb(0xb45309));
        assert_eq!(light.status_error_fg, rgb(0xcf222e));

        let dark = ThemePalette::resolve(ThemeMode::Dark, WindowAppearance::Light);
        assert!(dark.is_dark);
        assert_eq!(dark.bg, rgb(0x202020));
        assert_eq!(dark.sidebar_bg, rgb(0x202020));
        assert_eq!(dark.card_bg, rgba(0x242429b3));
        assert_eq!(dark.elevated_bg, rgba(0x2b2b32d9));
        assert_eq!(dark.accent, rgb(0xe04f44));
        assert_eq!(dark.accent_pressed, rgb(0xc93f35));
        assert_eq!(dark.accent_border, rgba(0xff8a8040));
        assert_eq!(dark.accent_fg, rgb(0xff8a80));
        assert_eq!(dark.status_running_fg, rgb(0x60a5fa));
        assert_eq!(dark.status_success_fg, rgb(0x3fb950));
        assert_eq!(dark.status_warning_fg, rgb(0xe5a93c));
        assert_eq!(dark.status_error_fg, rgb(0xf85149));
    }

    #[test]
    fn system_mode_tracks_window_appearance() {
        let sys_dark = ThemePalette::resolve(ThemeMode::System, WindowAppearance::Dark);
        assert!(sys_dark.is_dark);
        assert_eq!(sys_dark, ThemePalette::dark());

        let sys_vibrant_dark =
            ThemePalette::resolve(ThemeMode::System, WindowAppearance::VibrantDark);
        assert!(sys_vibrant_dark.is_dark);
        assert_eq!(sys_vibrant_dark, ThemePalette::dark());

        let sys_light = ThemePalette::resolve(ThemeMode::System, WindowAppearance::Light);
        assert!(!sys_light.is_dark);
        assert_eq!(sys_light, ThemePalette::light());

        let sys_vibrant_light =
            ThemePalette::resolve(ThemeMode::System, WindowAppearance::VibrantLight);
        assert!(!sys_vibrant_light.is_dark);
        assert_eq!(sys_vibrant_light, ThemePalette::light());
    }

    #[test]
    fn rgba_tokens_encode_alpha_channel_correctly() {
        let light = ThemePalette::light();
        assert!((light.accent_subtle.a - (0x18 as f32 / 255.0)).abs() < 0.001);
        assert!((light.subtle_hover.a - (0x0d as f32 / 255.0)).abs() < 0.001);

        let dark = ThemePalette::dark();
        assert!((dark.accent_subtle.a - (0x24 as f32 / 255.0)).abs() < 0.001);
        assert!((dark.subtle_hover.a - (0x14 as f32 / 255.0)).abs() < 0.001);
    }
}
