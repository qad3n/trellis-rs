use crate::context::Ui;
use crate::pictures::Source;
use crate::widgets::Fit;
use trellis_core::math::{Color, Rect};

mod dim {
    pub const DEFAULT: f32 = 0.35;
    pub const MOST: f32 = 0.85;
}

// a picture behind the whole window
#[derive(Clone, Debug)]
pub struct Backdrop {
    m_source: Source,
    m_fit: Fit,
    m_dim: f32,
}

impl Backdrop {
    pub fn new(source: impl Into<Source>) -> Self {
        Self { m_source: source.into(), m_fit: Fit::Cover, m_dim: dim::DEFAULT }
    }

    pub fn withFit(mut self, fit: Fit) -> Self {
        self.m_fit = fit;
        self
    }

    // the share of black over the picture
    pub fn withDim(mut self, share: f32) -> Self {
        self.m_dim = share.clamp(0.0, dim::MOST);
        self
    }

    pub(crate) fn draw(&self, ui: &mut Ui<'_>, rect: Rect) {
        ui.painter().pushClip(rect);

        ui.sealed(true, |ui| {
            ui.inside("backdrop", rect, |ui| {
                ui.image(self.m_source.clone(), rect.size(), self.m_fit);
            })
        });

        let painter: &mut crate::Painter = ui.painter();
        painter.rect(rect, Color::BLACK.withAlpha(self.m_dim));
        painter.popClip();
    }
}
