use super::scroll::Scroll;
use super::{Item, Look, glyph};
use crate::context::{Id, Ui};
use crate::layout::{Align, Stack};
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Control, Paint, Slot, Space, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_render::Sprite;

mod layout {
    pub const HEIGHT: f32 = 32.0;
    pub const PAD: f32 = 14.0;
    // accent bar width and end gap
    pub const BAR: f32 = 3.0;
    pub const INSET: f32 = 4.0;
}

// what a queued nav entry paints
#[derive(Clone, Debug)]
pub(crate) struct Nav {
    pub(crate) m_label: String,
    m_icon: Option<Sprite>,
    // false for an entry of a list with no icons, whose label starts at the accent bar
    m_slot: bool,
    pub(crate) m_badge: String,
    pub(crate) m_active: bool,
    // the stack its entries share, whose accent bar glides to the active one
    m_group: Id,
    // where that stack starts so the bar rides along when the stack moves
    m_anchor: Vec2,
}

impl<'f> Ui<'f> {
    // a fixed width column of nav entries along the left edge that scrolls when long
    pub fn sidebar(&mut self, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        let id: Id = self.makeId("sidebar");
        let theme: Theme = *self.theme();
        let height: f32 = self.available().h;
        let rect: Rect = self.place(Vec2::new(theme.sizes.sidebar, height));
        let painter: &mut Painter = self.painter();
        painter.roundRect(rect, theme.rounding.panel, theme.sidebarFill());

        let stack: Stack = Stack::vertical().withPadding(Space::Xs);
        self.stackAt("nav", rect, stack, |ui| {
            ui.fill().scroll(Scroll::Vertical, |ui| {
                ui.stack(Stack::vertical().withGap(Space::Hair), add);
            });
        });
        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::None)
    }

    // a small grey group title between nav entries
    pub fn navHeader(&mut self, text: &str) -> Response<'_, 'f> {
        self.space(Space::Sm);
        self.text(text, TextStyle::Small, Slot::MutedText)
    }

    // one nav entry with an icon slot, a label and a badge such as a count, active shows the accent bar
    pub fn navItem(&mut self, label: &str, active: bool, icon: Option<&Sprite>, badge: &str) -> Response<'_, 'f> {
        self.navEntry(label, active, icon, true, badge)
    }

    // a nav entry of a list that has no icons, its label sits by the accent bar
    pub fn navRow(&mut self, label: &str, active: bool, badge: &str) -> Response<'_, 'f> {
        self.navEntry(label, active, None, false, badge)
    }

    fn navEntry(
        &mut self,
        label: &str,
        active: bool,
        icon: Option<&Sprite>,
        slot: bool,
        badge: &str,
    ) -> Response<'_, 'f> {
        let id: Id = self.makeId(("nav", label));
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, layout::HEIGHT));
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        let (region, anchor): (Id, Vec2) = (self.region().m_id, self.region().m_rect.pos());
        let group: Id = self.m_flows.last().map_or(region, |(flow, _)| *flow);
        let nav: Nav = Nav {
            m_label: label.to_string(),
            m_icon: icon.copied(),
            m_slot: slot,
            m_badge: badge.to_string(),
            m_active: active,
            m_group: group,
            m_anchor: anchor,
        };
        self.add(state, Look::Nav(nav))
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, nav: &Nav) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let control: Control = if nav.m_active {
        Control::ActiveTab
    } else {
        Control::Tab
    };
    let body: Paint = super::chrome(ui, state, control);
    super::frame(ui.painter(), &theme, rect, body.m_fill, body.m_border);

    let gap: f32 = theme.spacing.sm;
    let held: bool = super::held(state);
    let shift: f32 = if held { 1.0 } else { 0.0 };
    let icon: Rect = glyph::slot(rect, rect.x + layout::PAD, theme.sizes.icon);
    if let Some(sprite) = &nav.m_icon {
        ui.painter().sprite(sprite, icon, Color::WHITE);
    }

    let left: f32 = if nav.m_slot && nav.m_icon.is_some() {
        icon.right() + gap
    } else {
        rect.x + layout::PAD
    };
    let badge: f32 = ui.measure(TextStyle::Small, &nav.m_badge).x;
    let label: Rect = Rect::new(left, rect.y + shift, rect.right() - gap - badge - gap - left, rect.h);
    let (style, slot): (TextStyle, Slot) = if nav.m_active {
        (TextStyle::CompactStrong, Slot::Text)
    } else {
        (TextStyle::Compact, Slot::MutedText)
    };
    ui.caption(label, &nav.m_label, style, Align::Start, theme.palette.get(slot));

    let end: Rect = Rect::new(rect.x, rect.y, rect.w - gap, rect.h);
    ui.caption(end, &nav.m_badge, TextStyle::Small, Align::End, theme.palette.get(Slot::MutedText));

    super::pressTint(ui, rect, state.m_id, held);

    if nav.m_active {
        let bar: Rect = Rect::new(rect.x, rect.y + layout::INSET, layout::BAR, rect.h - layout::INSET * 2.0);
        ui.accent(nav.m_group.with("accent"), nav.m_anchor, bar, false);
    }
    super::focusRing(ui, state);
}
