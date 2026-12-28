use super::{Item, Look, glyph};
use crate::context::{Id, Ui};
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::Face;
use crate::theme::{Slot, Theme};
use std::hash::Hash;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// whether a section was opened or shut by the user, none keeps the default
#[derive(Clone, Copy, Debug, Default)]
struct Folded(Option<bool>);

impl<'f> Ui<'f> {
    // a header that opens and shuts the content below it, open sets how it starts
    pub fn section(&mut self, title: &str, open: bool, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        self.sectionKeyed(title, title, open, add)
    }

    // the same with its open state kept under a key, for a title that changes while it is shown
    pub fn sectionKeyed(
        &mut self,
        key: impl Hash,
        title: &str,
        open: bool,
        add: impl FnOnce(&mut Self),
    ) -> Response<'_, 'f> {
        let (state, amount): (ItemState, f32) = self.id(("section", key), |ui| {
            let id: Id = ui.makeId("header");
            let theme: Theme = *ui.theme();
            let width: f32 = ui.available().w;
            let rect: Rect = ui.place(Vec2::new(width, theme.sizes.row));
            let state: ItemState = ui.interact(id, rect, Sense::click().focusable());
            let mut shown: bool = ui.kept::<Folded>(id).0.unwrap_or(open);
            if state.m_clicked {
                shown = !shown;
                ui.kept::<Folded>(id).0 = Some(shown);
            }

            let amount: f32 = ui.glide(id.with(super::lights::ON), shown, theme.sizes.icon);

            ui.reveal(shown, add);
            (state, amount)
        });
        self.add(state, Look::Section { title: title.to_string(), open: amount })
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, title: &str, open: f32) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let container: Color = theme.palette.get(Slot::Container);
    let fill: Color = super::fill(ui, state, (container, theme.palette.get(Slot::WidgetHover), container));
    let edge: Color = super::edge(ui, state);
    let icon: f32 = theme.sizes.icon;
    let arrow: Rect = glyph::slot(rect, rect.x + theme.spacing.xs, icon);
    let size: f32 = theme.fonts.body;
    let height: f32 = ui.fonts().lineHeight(Face::Sans, size);
    let ink: Color = theme.palette.get(Slot::Text);

    let painter: &mut Painter = ui.painter();
    super::frame(painter, &theme, rect, fill, edge);

    glyph::turned(painter, arrow.center(), icon, open, theme.sizes.border * 2.0, ink);

    let origin: Vec2 = Vec2::new(arrow.right() + theme.spacing.sm, rect.center().y - height * 0.5);
    painter.text(origin, Face::Sans, size, title, ink);
}
