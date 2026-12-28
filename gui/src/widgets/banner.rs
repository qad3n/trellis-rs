use super::Look;
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::Slot;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod pad {
    pub const X: f32 = 10.0;
    pub const Y: f32 = 7.0;
    pub const TITLE: f32 = 3.0;
    // stripe then pad
    pub const LEFT: f32 = 13.0;
}

mod dots {
    pub const COUNT: usize = 3;
    pub const SIZE: f32 = 5.0;
    pub const GAP: f32 = 4.0;
    pub const ALPHA: f32 = 0.6;
    pub const TEXT: f32 = 8.0;
}

const FADE: &str = "fade";
const LOADING: f32 = 20.0;
const WORKING: &str = "working";

impl<'f> Ui<'f> {
    // a tinted notice with a stripe, a title in its colour and a detail below
    pub fn banner(&mut self, title: &str, detail: &str, color: Color) -> Response<'_, 'f> {
        let id: Id = self.makeId(("banner", title));
        let width: f32 = self.available().w;
        let wrap: f32 = (width - pad::LEFT - pad::X).max(0.0);
        let (body, compact): (f32, f32) = (self.theme().fonts.body, self.theme().fonts.compact);
        let heading: Face = TextStyle::Strong.face();
        let top: f32 = self.fonts().measureWrapped(heading, body, title, wrap).y;
        let below: f32 = if detail.is_empty() {
            0.0
        } else {
            pad::TITLE + self.fonts().measureWrapped(Face::Sans, compact, detail, wrap).y
        };
        let rect: Rect = self.place(Vec2::new(width, pad::Y * 2.0 + top + below));
        let muted: Color = self.color(Slot::MutedText);
        let light: f32 = self.light(id.with(FADE), true);
        self.faded(light, |ui| {
            ui.rowAccent(rect, color);

            let at: Vec2 = Vec2::new(rect.x + pad::LEFT, rect.y + pad::Y);
            ui.painter().textWrapped(at, heading, body, wrap, title, color);
            if !detail.is_empty() {
                let under: Vec2 = at + Vec2::new(0.0, top + pad::TITLE);
                ui.painter().textWrapped(under, Face::Sans, compact, wrap, detail, muted);
            }
        });

        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::None).said(Role::Label, title, detail)
    }

    // three squares before a line of accent text, empty text reads working
    pub fn loadingLine(&mut self, text: &str) -> Response<'_, 'f> {
        let text: &str = if text.is_empty() { WORKING } else { text };
        let id: Id = self.makeId(("loading", text));
        let pitch: f32 = dots::SIZE + dots::GAP;
        let lead: f32 = pitch * dots::COUNT as f32 - dots::GAP + dots::TEXT;
        let width: f32 = self.available().w;
        let wrap: f32 = (width - lead).max(0.0);
        let size: f32 = self.theme().fonts.body;
        let tall: f32 = self.fonts().measureWrapped(Face::Sans, size, text, wrap).y;
        let rect: Rect = self.place(Vec2::new(width, tall.max(LOADING)));
        let accent: Color = self.color(Slot::Accent);
        let top: f32 = rect.y + (LOADING - dots::SIZE) * 0.5;
        for index in 0..dots::COUNT {
            let dot: Rect = Rect::new(rect.x + index as f32 * pitch, top, dots::SIZE, dots::SIZE);
            self.painter().rect(dot, accent.withAlpha(dots::ALPHA));
        }
        self.painter().textWrapped(Vec2::new(rect.x + lead, rect.y), Face::Sans, size, wrap, text, accent);

        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::None).said(Role::Label, text, "")
    }
}
