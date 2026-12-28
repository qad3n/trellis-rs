use super::Look;
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::response::{ItemState, Response, Sense};
use crate::text::Face;
use crate::theme::{Fonts, Slot, Style};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod layout {
    pub mod dots {
        pub const COUNT: usize = 3;
    }
}

const FADE: &str = "fade";
const WORKING: &str = "working";

impl<'f> Ui<'f> {
    // a tinted notice with a stripe, a title in its colour and a detail below
    pub fn banner(&mut self, title: &str, detail: &str, color: Color) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let id: Id = self.makeId(("banner", title));
        let width: f32 = self.available().w;
        let wrap: f32 = (width - skin.banner.left - skin.banner.x).max(0.0);
        let fonts: Fonts = self.theme().fonts;
        let (body, compact): (f32, f32) = (skin.banner.title.size(&fonts), skin.banner.detail.size(&fonts));
        let (heading, plain): (Face, Face) = (skin.banner.title.face(), skin.banner.detail.face());
        let top: f32 = self.fonts().measureWrapped(heading, body, title, wrap).y;
        let below: f32 = if detail.is_empty() {
            0.0
        } else {
            skin.banner.gap + self.fonts().measureWrapped(plain, compact, detail, wrap).y
        };
        let rect: Rect = self.place(Vec2::new(width, skin.banner.y * 2.0 + top + below));
        let muted: Color = self.color(Slot::MutedText);
        let light: f32 = self.light(id.with(FADE), true);
        self.faded(light, |ui| {
            ui.rowAccent(rect, color);

            let at: Vec2 = Vec2::new(rect.x + skin.banner.left, rect.y + skin.banner.y);
            ui.painter().textWrapped(at, heading, body, wrap, title, color);
            if !detail.is_empty() {
                let under: Vec2 = at + Vec2::new(0.0, top + skin.banner.gap);
                ui.painter().textWrapped(under, plain, compact, wrap, detail, muted);
            }
        });

        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::None).said(Role::Label, title, detail)
    }

    // three squares before a line of accent text, empty text reads working
    pub fn loadingLine(&mut self, text: &str) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let text: &str = if text.is_empty() { WORKING } else { text };
        let id: Id = self.makeId(("loading", text));
        let pitch: f32 = skin.loading.dot_size + skin.loading.dot_gap;
        let lead: f32 = pitch * layout::dots::COUNT as f32 - skin.loading.dot_gap + skin.loading.split;
        let width: f32 = self.available().w;
        let wrap: f32 = (width - lead).max(0.0);
        let (face, size): (Face, f32) = (skin.loading.text.face(), skin.loading.text.size(&self.theme().fonts));
        let tall: f32 = self.fonts().measureWrapped(face, size, text, wrap).y;
        let rect: Rect = self.place(Vec2::new(width, tall.max(skin.loading.row)));
        let accent: Color = self.color(Slot::Accent);
        let top: f32 = rect.y + (skin.loading.row - skin.loading.dot_size) * 0.5;
        for index in 0..layout::dots::COUNT {
            let dot: Rect = Rect::new(rect.x + index as f32 * pitch, top, skin.loading.dot_size, skin.loading.dot_size);
            self.painter().rect(dot, accent.withAlpha(skin.loading.dot_alpha));
        }
        self.painter().textWrapped(Vec2::new(rect.x + lead, rect.y), face, size, wrap, text, accent);

        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::None).said(Role::Label, text, "")
    }
}
