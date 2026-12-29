use super::scroll::Scroll;
use super::{Item, Look, glyph};
use crate::context::{Id, Ui};
use crate::layout::{Align, Stack};
use crate::menu::closedRail;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::shape::RailMark;
use crate::theme::{Control, Paint, Slot, Space, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_render::Sprite;

// what a queued nav entry paints
#[derive(Clone, Debug)]
pub(crate) struct Nav {
    pub(crate) m_label: String,
    m_icon: Option<Sprite>,
    // false for entry of list with no icons
    m_slot: bool,
    pub(crate) m_badge: String,
    pub(crate) m_active: bool,
}

impl<'f> Ui<'f> {
    // a fixed width column of nav entries along the left edge that scrolls when long
    pub fn sidebar(&mut self, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        let id: Id = self.makeId("sidebar");
        let theme: Theme = *self.theme();
        let height: f32 = self.available().h;
        let rect: Rect = self.place(Vec2::new(theme.sizes.sidebar, height));
        let painter: &mut Painter = self.painter();
        if theme.style.nav.mark == RailMark::Join {
            closedRail(painter, &theme, rect);
        } else {
            painter.roundRect(rect, theme.rounding.panel, theme.sidebarFill());
        }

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

    // one nav entry with an icon slot, a label and a badge such as a count
    pub fn navItem(&mut self, label: &str, active: bool, icon: Option<&Sprite>, badge: &str) -> Response<'_, 'f> {
        self.navEntry(label, active, icon, true, badge)
    }

    // a nav entry of a list that has no icons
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
        let skin: Style = self.theme().style;
        let id: Id = self.makeId(("nav", label));
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, skin.nav.height));
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        let nav: Nav = Nav {
            m_label: label.to_string(),
            m_icon: icon.copied(),
            m_slot: slot,
            m_badge: badge.to_string(),
            m_active: active,
        };
        self.add(state, Look::Nav(nav))
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, nav: &Nav) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let control: Control = if nav.m_active {
        Control::ActiveTab
    } else {
        Control::Tab
    };
    let body: Paint = super::chrome(ui, state, control);
    super::body(ui.painter(), &theme, rect, &body);

    let gap: f32 = theme.spacing.sm;
    let held: bool = super::held(state);
    let shift: f32 = super::sink(held, &skin);
    let icon: Rect = glyph::slot(rect, rect.x + skin.nav.pad, theme.sizes.icon);
    if let Some(sprite) = &nav.m_icon {
        ui.painter().sprite(sprite, icon, Color::WHITE);
    }

    let left: f32 = if nav.m_slot && nav.m_icon.is_some() {
        icon.right() + gap
    } else {
        rect.x + skin.nav.pad
    };
    let badge: f32 = ui.measure(TextStyle::Small, &nav.m_badge).x;
    let label: Rect = Rect::new(left, rect.y + shift, rect.right() - gap - badge - gap - left, rect.h);
    let (style, slot): (TextStyle, Slot) = if nav.m_active {
        (skin.nav.open, Slot::Text)
    } else {
        (skin.nav.text, Slot::MutedText)
    };
    ui.caption(label, &nav.m_label, style, Align::Start, body.ink(theme.palette.get(slot)));

    let end: Rect = Rect::new(rect.x, rect.y, rect.w - gap, rect.h);
    ui.caption(end, &nav.m_badge, TextStyle::Small, Align::End, theme.palette.get(Slot::MutedText));

    super::pressTint(ui, rect, state.m_id, held);

    super::focusRing(ui, state);
}
