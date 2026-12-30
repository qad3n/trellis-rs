use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::layout::{Align, Stack};
use crate::paint::{Mark, Painter};
use crate::response::{ItemState, Sense};
use crate::theme::style::FieldsetStyle;
use crate::theme::{Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

impl Ui<'_> {
    // named part of form in line box with legend on its top line
    pub fn fieldset<R>(&mut self, legend: &str, add: impl FnOnce(&mut Self) -> R) -> R {
        self.flushItem();

        let theme: Theme = *self.theme();
        let look: FieldsetStyle = theme.style.fieldset;
        let mark: Mark = self.painter().reserve();
        let pad: Vec2 = Vec2::new(look.pad_x, look.pad_y);
        let (result, taken, _): (R, Rect, Vec2) = self.id(("fieldset", legend), |ui| {
            ui.scopePadded(Stack::vertical(), pad, None, None, |ui| {
                let frame: Rect = ui.available().insetBy(-pad);

                ui.region().indent(theme.style.rows.indent);
                ui.region().advance(look.lift);

                ui.legend(frame, legend);
                add(ui)
            })
        });

        let rect: Rect = taken.splitTop(look.lift).1;
        let written: f32 = self.measure(look.text, legend).x;
        let gap: Rect = Rect::new(rect.x + look.left - look.gap, rect.y, written + look.gap * 2.0, rect.h);
        self.painter().fillMark(mark, |painter| outline(painter, &theme, rect, gap));
        result
    }

    fn legend(&mut self, frame: Rect, text: &str) {
        let look: FieldsetStyle = self.theme().style.fieldset;
        let width: f32 = self.available().w;
        self.place(Vec2::new(width, 0.0));

        self.region().abut();

        let rect: Rect = Rect::new(frame.x + look.left, frame.y, frame.w - look.left * 2.0, look.lift * 2.0);
        let id: Id = self.makeId("legend");
        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::Legend(text.to_string()));
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, text: &str) {
    let theme: Theme = *ui.theme();
    let look: FieldsetStyle = theme.style.fieldset;
    let ink: Color = theme.tinted(look.ink, Slot::MutedText);
    let rect: Rect = item.m_state.m_rect;
    // text taller than its rect shrinks
    let tall: f32 = rect.h.max(theme.sizes.header);
    let room: Rect = Rect::new(rect.x, rect.center().y - tall * 0.5, rect.w, tall);
    ui.captionEdged(room, text, look.text, Align::Start, ink, look.relief);
}

// box line left open around legend
fn outline(painter: &mut Painter, theme: &Theme, rect: Rect, gap: Rect) {
    let edge: Color = theme.tinted(theme.style.fieldset.edge, Slot::WidgetBorder);
    let (left, rest): (Rect, Rect) = rect.splitLeft(gap.x - rect.x);
    let (under, right): (Rect, Rect) = rest.splitLeft(gap.w);
    for part in [left, under.splitTop(under.h * 0.5).1, right] {
        painter.pushClip(part);

        painter.border(rect, theme.rounding.widget, theme.sizes.border, edge);

        painter.popClip();
    }
}
