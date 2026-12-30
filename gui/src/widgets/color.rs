use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::theme::style::SwatchStyle;
use crate::theme::{Control, Paint, Slot, Theme, stepped};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// the light key of a swatch's chosen edge
const CHOSEN: &str = "chosen";

impl<'f> Ui<'f> {
    // one colour to pick from a set, its edge lights while it is the chosen one
    pub fn swatch(&mut self, color: Color, chosen: bool) -> Response<'_, 'f> {
        let id: Id = self.makeId("swatch");
        let side: f32 = self.theme().sizes.control;
        let rect: Rect = self.place(Vec2::new(side, side));
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        self.add(state, Look::Ink { color, chosen })
    }
}

// a square of the colour over a checker when it is see through
pub(crate) fn paintSwatch(ui: &mut Ui<'_>, item: &Item, color: Color) {
    let state: &ItemState = &item.m_state;
    let rect: Rect = ui.painter().fixed(state.m_rect);
    let theme: Theme = *ui.theme();
    let look: SwatchStyle = theme.style.swatch;
    let edge: Color = theme.tinted(look.edge, Slot::WidgetPressed);
    if color.m_a < 1.0 {
        ui.checker(rect);
    }

    let painter: &mut Painter = ui.painter();
    let [top, foot]: [Color; 2] = [look.bevel, -look.bevel].map(|step| stepped(color, step));
    painter.blended(rect, 0.0, 0.0, [top, foot.faded(look.fade)], Color::CLEAR);
    painter.border(rect, 0.0, theme.sizes.border, edge);

    super::focusRing(ui, state);
}

pub(crate) fn paintInk(ui: &mut Ui<'_>, item: &Item, color: Color, chosen: bool) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let lit: f32 = ui.light(state.m_id.with(CHOSEN), chosen);
    let edge: Color = theme.palette.get(Slot::Accent).faded(lit);
    let body: Paint = super::chrome(ui, state, Control::Button);
    let inner: Rect = state.m_rect.inset(theme.spacing.xs);
    let painter: &mut Painter = ui.painter();
    super::frame(painter, &theme, state.m_rect, body.m_fill, edge);

    painter.rect(inner, color);

    super::outerRing(ui, state);
}
