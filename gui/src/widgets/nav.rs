use super::scroll::Scroll;
use super::{Item, Look, glyph};
use crate::context::{Id, Ui};
use crate::layout::Stack;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::{Slot, Space, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_render::Sprite;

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
        painter.rect(rect, theme.palette.get(Slot::Panel));
        painter.vline(rect.right(), rect.y, rect.bottom(), theme.sizes.border, theme.palette.get(Slot::Border));

        let stack: Stack = Stack::vertical().withPadding(Space::Xs);
        self.stackAt("nav", rect, stack, |ui| {
            ui.fill().scroll(Scroll::Vertical, |ui| {
                ui.stack(Stack::vertical().withGap(Space::None), add);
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
        let theme: Theme = *self.theme();
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, theme.sizes.row));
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
    let chosen: f32 = ui.light(state.m_id.with(super::lights::ON), nav.m_active);
    let rest: Color = theme.palette.get(Slot::Panel).lerp(theme.palette.get(Slot::Selection), chosen);
    let fill: Color =
        super::fill(ui, state, (rest, theme.palette.get(Slot::WidgetHover), theme.palette.get(Slot::WidgetPressed)));
    let gap: f32 = theme.spacing.sm;
    let icon: Rect = glyph::slot(rect, rect.x + gap + theme.sizes.bar, theme.sizes.icon);
    let text: f32 = if nav.m_slot {
        icon.right() + gap
    } else {
        rect.x + theme.sizes.bar + gap
    };
    let size: f32 = theme.fonts.body;
    let small: f32 = theme.fonts.small;
    let badge: Vec2 = ui.fonts().measure(Face::Sans, small, &nav.m_badge);
    let pill: Vec2 = Vec2::new(badge.x + gap, badge.y);
    let room: f32 = (rect.right() - gap - pill.x - gap - text).max(0.0);
    let shown: String = ui.fit(Face::Sans, size, &nav.m_label, room);
    let height: f32 = ui.fonts().lineHeight(Face::Sans, size);
    let ink: Color = theme.palette.get(Slot::Text);
    let ring: f32 = super::ring(ui, state);
    let accent: Color = theme.palette.get(Slot::Accent);
    let target: Rect = Rect::new(rect.x, rect.y, theme.sizes.bar, rect.h);
    let bar: Option<Rect> = nav.m_active.then(|| ui.anchored(nav.m_group.with("accent"), nav.m_anchor, target, false));

    let painter: &mut Painter = ui.painter();
    painter.rect(rect, fill);
    if ring > 0.0 {
        painter.border(rect, 0.0, theme.sizes.border, accent.withAlpha(accent.m_a * ring));
    }

    if let Some(bar) = bar {
        painter.pushUnsnapped();
        painter.rect(bar, accent);
        painter.popUnsnapped();
    }

    if let Some(sprite) = &nav.m_icon {
        painter.sprite(sprite, icon, Color::WHITE);
    }
    painter.text(Vec2::new(text, rect.center().y - height * 0.5), Face::Sans, size, &shown, ink);

    if nav.m_badge.is_empty() {
        return;
    }

    let chip: Rect = Rect::new(rect.right() - gap - pill.x, rect.center().y - pill.y * 0.5, pill.x, pill.y);
    painter.roundRect(chip, pill.y * 0.5, theme.palette.get(Slot::Container));
    painter.text(chip.center() - badge * 0.5, Face::Sans, small, &nav.m_badge, theme.palette.get(Slot::MutedText));
}
