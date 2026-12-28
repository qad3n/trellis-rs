use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::paint::Painter;
use crate::pictures::Source;
use crate::response::{ItemState, Response, Sense};
use crate::theme::Slot;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_render::Sprite;

// how a picture fills its box
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Fit {
    // the whole picture shows, keeping its shape
    #[default]
    Contain,
    // the box is filled, keeping the shape and cutting what spills over
    Cover,
    // the box is filled and the shape bends
    Stretch,
    // the largest whole multiple that fits, for pixel art, shrunk to contain when even one is too big
    Pixel,
}

// where a picture of a source size lands in a box, centred
pub(crate) fn fitRect(source: Vec2, area: Rect, fit: Fit) -> Rect {
    if source.x <= 0.0 || source.y <= 0.0 {
        return area;
    }

    let ratio: Vec2 = area.size() / source;
    let scale: f32 = match fit {
        Fit::Stretch => return area,
        Fit::Contain => ratio.x.min(ratio.y),
        Fit::Cover => ratio.x.max(ratio.y),
        Fit::Pixel => wholeScale(ratio.x.min(ratio.y)),
    };
    Rect::centered(area.center(), source * scale)
}

fn wholeScale(scale: f32) -> f32 { if scale >= 1.0 { scale.floor() } else { scale } }

impl<'f> Ui<'f> {
    // a sprite, or a picture file by path relative to the project root, drawn in a box of the given size
    pub fn image(&mut self, source: impl Into<Source>, size: Vec2, fit: Fit) -> Response<'_, 'f> {
        let sprite: Option<Sprite> = self.sprite(source);
        let id: Id = self.makeId("image");
        let rect: Rect = self.place(size);
        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::Image { sprite, fit })
    }
}

impl Ui<'_> {
    // the sprite a source names, a picture file loads through the cache
    pub(crate) fn sprite(&mut self, source: impl Into<Source>) -> Option<Sprite> {
        match source.into() {
            Source::Sprite(sprite) => Some(sprite),
            Source::Picture(picture) => self.picture(&picture),
        }
    }
}

// a picture that failed to load shows as an empty frame
pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, sprite: Option<&Sprite>, fit: Fit) {
    let area: Rect = item.m_state.m_rect;
    let Some(sprite) = sprite else {
        let (border, ink): (f32, Color) = (ui.theme().sizes.border, ui.color(Slot::Border));
        ui.painter().border(area, 0.0, border, ink);
        return;
    };

    let placed: Rect = fitRect(sprite.m_size, area, fit);
    let painter: &mut Painter = ui.painter();
    painter.pushClip(area);
    painter.sprite(sprite, placed, Color::WHITE);
    painter.popClip();
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0.0, 0.0, 40.0, 20.0);

    #[test]
    fn fitsKeepShapeOrFillAsAsked() {
        let source: Vec2 = Vec2::new(10.0, 10.0);
        assert_eq!(fitRect(source, AREA, Fit::Contain), Rect::new(10.0, 0.0, 20.0, 20.0));
        assert_eq!(fitRect(source, AREA, Fit::Cover), Rect::new(0.0, -10.0, 40.0, 40.0));
        assert_eq!(fitRect(source, AREA, Fit::Stretch), AREA);
        assert_eq!(fitRect(Vec2::new(8.0, 8.0), AREA, Fit::Pixel).size(), Vec2::new(16.0, 16.0));
        assert_eq!(fitRect(Vec2::new(40.0, 40.0), AREA, Fit::Pixel).size(), Vec2::new(20.0, 20.0));
    }
}
