use crate::context::Ui;
use crate::paint::Painter;
use crate::pictures::Source;
use crate::theme::Slot;
use crate::widgets::{Fit, fitRect};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_render::Sprite;

mod layout {
    pub const DIM: f32 = 0.35;
    pub const DARKEST: f32 = 0.85;
}

// alpha per layer for one shared weight
fn shares(weight: f32, dim: f32, page: f32) -> [f32; 3] {
    let under: f32 = weight * (1.0 - page);
    let picture: f32 = under * (1.0 - dim);
    let below = |share: f32, above: f32| share / (1.0 - above).max(f32::EPSILON);
    [picture, below(under * dim, picture), below(weight * page, under)]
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

    // fill window inside outline
    pub(crate) fn behind(&self, ui: &mut Ui<'_>, window: Rect) {
        let border: f32 = ui.theme().sizes.border;
        self.draw(ui, window.inset(border));
    }

    // fade rows into picture and page fill
    pub(crate) fn blend(&self, ui: &mut Ui<'_>, window: Rect, rows: &[(Rect, f32)], fill: Color) {
        let sprite: Option<Sprite> = ui.sprite(self.m_source.clone());
        let room: Rect = window.inset(ui.theme().sizes.border);
        let (veil, plain): (Color, Color) = (ui.color(Slot::Veil), ui.color(Slot::Window));
        let painter: &mut Painter = ui.painter();
        for (row, weight) in rows {
            let [picture, dim, page]: [f32; 3] = shares(*weight, self.m_dim, fill.m_a);
            let row: Rect = row.intersection(&room);

            painter.rect(row, fill.withAlpha(page));
            painter.rect(row, veil.withAlpha(dim));

            let Some(sprite) = &sprite else {
                // window colour while picture is missing
                painter.rect(row, plain.faded(picture));
                continue;
            };

            let shown: Rect = painter.snap(fitRect(sprite.m_size, room, self.m_fit));
            let texels: Vec2 = sprite.m_size / shown.size();
            let part: Rect = Rect::fromPosSize((row.pos() - shown.pos()) * texels, row.size() * texels);
            painter.sprite(sprite.sub(part), row, self.m_tint.faded(picture));
        }
    }

    pub fn draw(&self, ui: &mut Ui<'_>, rect: Rect) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aBlendWeighsEveryPartAsTheWindowDoes() {
        for (weight, dim, page) in [(0.5, 0.35, 0.0), (0.2, 0.0, 0.6), (0.9, 0.85, 0.3), (1.0, 0.35, 1.0)] {
            let [picture, veil, fill]: [f32; 3] = shares(weight, dim, page);
            let clear = |alpha: f32| 1.0 - alpha;
            let near = |value: f32, want: f32| assert!((value - want).abs() < 0.0001, "{value} {want}");

            near(picture, weight * clear(page) * clear(dim));
            near(veil * clear(picture), weight * clear(page) * dim);
            near(fill * clear(veil) * clear(picture), weight * page);
        }
    }
}
