use super::{Look, Tone, casing};
use crate::context::{Id, Ui};
use crate::layout::Align;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// boxes of the theme a caller places itself
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backing {
    Block,
    Sunk,
    Sheet,
    Dialog,
    // a picked row
    Plate,
    // a row under the pointer
    Hover,
    // a tint and an outline in the given colour
    Status,
}

impl<'f> Ui<'f> {
    pub fn backingAt(&mut self, rect: Rect, backing: Backing, color: Color) {
        let theme: Theme = *self.theme();
        let painter: &mut Painter = self.painter();
        match backing {
            Backing::Block => super::block(painter, &theme, rect),

            Backing::Sunk => casing::casing(painter, &theme, rect, |painter, radius| {
                painter.framed(rect, radius, theme.sizes.border, theme.insetFill(), theme.blockEdge());
            }),

            Backing::Sheet => super::sheet(painter, &theme, rect),
            Backing::Dialog => super::dialogBox(painter, &theme, rect),
            Backing::Plate => super::plate(painter, &theme, rect, 1.0),
            Backing::Hover => super::rowBack(painter, &theme, rect, (1.0, 0.0)),
            Backing::Status => super::status(painter, &theme, rect, theme.rounding.widget, color),
        }
    }

    // a push button at a rect of the caller
    pub fn buttonAt(&mut self, rect: Rect, text: &str, tone: Tone) -> Response<'_, 'f> {
        let id: Id = self.makeId(("button at", text));
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        self.add(state, Look::Button { text: text.to_string(), icon: None });

        self.tone(tone);
        Response::new(self, state)
    }

    // a tick box at a rect, the caller keeps the value
    pub fn checkAt(&mut self, rect: Rect, on: bool, hovered: bool) {
        self.flushItem();

        let id: Id = self.makeId("check at");
        super::check::mark(self, id, rect, on, hovered);
    }

    // a tag in its own colour, paint only
    pub fn tagAt(&mut self, rect: Rect, text: &str, color: Color) {
        self.flushItem();

        super::chips::fill(self, rect, color);

        let ink: Color = self.color(Slot::Text);
        let style: TextStyle = self.theme().style.chip.text;
        self.caption(rect, text, style, Align::Center, ink);
    }

    // width and height of a tag
    pub fn tagSize(&mut self, text: &str) -> Vec2 {
        let height: f32 = self.theme().style.chip.height;
        Vec2::new(self.tagWidth(text), height)
    }

    // the pointer is on the rect with nothing above it
    pub fn over(&self, rect: Rect) -> bool {
        self.events().pointer().is_some_and(|pointer: Vec2| self.reaches(rect, pointer))
    }

    // a hover text for something the caller painted
    pub fn tipAt(&mut self, rect: Rect, text: &str) {
        let id: Id = self.makeId(("tip at", text));
        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.offerTip(&state, text);
    }
}
