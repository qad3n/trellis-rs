use crate::context::Ui;
use crate::paint::Painter;
use crate::pictures::Source;
use crate::theme::Slot;
use crate::widgets::Fit;
use trellis_core::math::{Color, Rect};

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
}

impl Backdrop {
    pub fn new(source: impl Into<Source>) -> Self {
        Self { m_source: source.into(), m_fit: Fit::Cover, m_dim: layout::DIM }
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

    pub(crate) fn draw(&self, ui: &mut Ui<'_>, rect: Rect) {
        ui.painter().pushClip(rect);

        ui.sealed(true, |ui| {
            ui.inside("backdrop", rect, |ui| {
                ui.image(self.m_source.clone(), rect.size(), self.m_fit);
            })
        });

        let veil: Color = ui.color(Slot::Veil);
        let painter: &mut Painter = ui.painter();
        painter.rect(rect, veil.withAlpha(self.m_dim));
        painter.popClip();
    }
}
