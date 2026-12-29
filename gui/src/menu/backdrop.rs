use crate::context::Ui;
use crate::paint::Painter;
use crate::pictures::Source;
use crate::theme::Slot;
use crate::widgets::{Fit, fitRect};
use trellis_core::math::{Color, Rect};
use trellis_render::Sprite;

mod layout {
    pub const DIM: f32 = 0.35;
    pub const DARKEST: f32 = 0.85;
}

// picture behind whole window
#[derive(Clone, Debug)]
pub struct Backdrop {
    m_source: Source,
    m_fit: Fit,
    m_dim: f32,
    m_tint: Color,
}

impl Backdrop {
    pub fn new(source: impl Into<Source>) -> Self {
        Self { m_source: source.into(), m_fit: Fit::Cover, m_dim: layout::DIM, m_tint: Color::WHITE }
    }

    pub fn withFit(mut self, fit: Fit) -> Self {
        self.m_fit = fit;
        self
    }

    // share of black over picture
    pub fn withDim(mut self, share: f32) -> Self {
        self.m_dim = share.clamp(0.0, layout::DARKEST);
        self
    }

    // colour the picture is multiplied with
    pub fn withTint(mut self, tint: Color) -> Self {
        self.m_tint = tint;
        self
    }

    pub(crate) fn draw(&self, ui: &mut Ui<'_>, rect: Rect) {
        let sprite: Option<Sprite> = ui.sprite(self.m_source.clone());

        ui.painter().pushClip(rect);

        if let Some(sprite) = &sprite {
            ui.painter().sprite(sprite, fitRect(sprite.m_size, rect, self.m_fit), self.m_tint);
        }

        let veil: Color = ui.color(Slot::Veil);
        let painter: &mut Painter = ui.painter();
        painter.rect(rect, veil.withAlpha(self.m_dim));
        painter.popClip();
    }
}
