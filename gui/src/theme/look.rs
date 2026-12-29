use super::within;
use crate::error::GuiError;
use serde::{Deserialize, Serialize};
use trellis_core::math::Color;

mod tint {
    pub const CAST_SATURATION: f32 = 0.35;
    pub const BLEND: f32 = 4.0;
    pub const TEXT_SHARE: f32 = 0.5;
}

// how strongly the palette is tinted, spread and lit
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    pub surface_tint: f32,
    pub surface_contrast: f32,
    pub brightness: f32,
    pub border_strength: f32,
    pub accent_intensity: f32,
    pub text_brightness: f32,
    pub menu_opacity: f32,
    pub panel_opacity: f32,
    pub block_opacity: f32,
    pub tactical_headers: bool,
    // the accent tints surfaces while none is set
    pub tint: Option<Color>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            surface_tint: 0.0,
            surface_contrast: 0.85,
            brightness: 1.0,
            border_strength: 1.0,
            accent_intensity: 1.0,
            text_brightness: 1.0,
            menu_opacity: 1.0,
            panel_opacity: 0.92,
            block_opacity: 0.92,
            tactical_headers: false,
            tint: None,
        }
    }
}

impl Look {
    pub(super) fn validate(&self) -> Result<(), GuiError> {
        within("look.surface_tint", self.surface_tint, 0.0, 0.12)?;
        within("look.surface_contrast", self.surface_contrast, 0.0, 1.8)?;
        within("look.brightness", self.brightness, 0.7, 1.35)?;
        within("look.border_strength", self.border_strength, 0.0, 1.5)?;
        within("look.accent_intensity", self.accent_intensity, 0.3, 1.5)?;
        within("look.text_brightness", self.text_brightness, 0.8, 1.15)?;
        within("look.menu_opacity", self.menu_opacity, 0.3, 1.0)?;
        within("look.panel_opacity", self.panel_opacity, 0.55, 1.0)?;
        within("look.block_opacity", self.block_opacity, 0.55, 1.0)
    }

    // false while every knob that changes a colour rests
    pub(super) fn recolors(&self) -> bool {
        self.surface_tint > 0.0 || self.surface_contrast != 1.0 || self.brightness != 1.0 || self.text_brightness != 1.0
    }

    // an accent alpha scaled by the intensity
    pub fn accentAlpha(&self, alpha: f32) -> f32 { (alpha * self.accent_intensity).clamp(0.0, 1.0) }

    pub(super) fn surface(&self, color: Color, accent: Color) -> Color {
        self.stylized(color, accent, self.surface_tint, self.brightness)
    }

    pub(super) fn text(&self, color: Color, accent: Color) -> Color {
        self.stylized(color, accent, self.surface_tint * tint::TEXT_SHARE, self.text_brightness)
    }

    pub(super) fn contrasted(&self, surface: Color, window: Color) -> Color {
        if self.surface_contrast == 1.0 {
            return surface;
        }

        window.lerpUnclamped(surface, self.surface_contrast)
    }

    pub(super) fn edge(&self, border: Color, beside: Color) -> Color {
        if self.border_strength <= 1.0 {
            return beside.lerp(border, self.border_strength);
        }

        border.scaled(1.0 / self.border_strength)
    }

    fn stylized(&self, color: Color, accent: Color, amount: f32, brightness: f32) -> Color {
        let mut color: Color = color;
        if brightness != 1.0 {
            let scaled: Color = color.scaled(brightness);
            color = Color::rgba(scaled.m_r.min(1.0), scaled.m_g.min(1.0), scaled.m_b.min(1.0), 1.0);
        }

        let (hue, saturation, _): (f32, f32, f32) = self.tint.unwrap_or(accent).toHsv();
        let cast: f32 = tint::CAST_SATURATION * saturation.clamp(0.0, 1.0);
        if amount <= 0.0 || cast <= 0.0 {
            return color;
        }

        let value: f32 = color.m_r.max(color.m_g.max(color.m_b)).clamp(0.0, 1.0);
        color.lerp(Color::fromHsv(hue, cast, value, 1.0), amount * tint::BLEND)
    }
}
