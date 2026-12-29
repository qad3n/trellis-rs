use super::glyph::Facing;
use super::{Look, glyph};
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::host::PointerButton;
use crate::input::Key;
use crate::menu::{parted, shelf};
use crate::motion::Part;
use crate::paint::{Mark, Painter};
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::shape::RailMark;
use crate::theme::{Control, Paint, Slot, Style, Theme};
use std::borrow::Cow;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_render::Sprite;

// one tab, dirty shows a dot for unsaved changes and closable adds a cross
#[derive(Clone, Copy, Debug)]
pub struct Tab<'a> {
    pub m_label: &'a str,
    pub m_tip: &'a str,
    pub m_icon: Option<Sprite>,
    pub m_dirty: bool,
    pub m_closable: bool,
}

impl<'a> Tab<'a> {
    pub const fn new(label: &'a str, tip: &'a str) -> Self {
        Self { m_label: label, m_tip: tip, m_icon: None, m_dirty: false, m_closable: false }
    }

    pub const fn withIcon(mut self, icon: Option<Sprite>) -> Self {
        self.m_icon = icon;
        self
    }

    pub const fn withDirty(mut self, dirty: bool) -> Self {
        self.m_dirty = dirty;
        self
    }

    pub const fn withClose(mut self) -> Self {
        self.m_closable = true;
        self
    }
}

// the selected tab and a close the user asked for
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TabBar {
    pub m_selected: usize,
    m_closed: Option<usize>,
}

impl TabBar {
    pub fn new() -> Self { Self::default() }

    // the tab whose cross or middle click asked to close since the last call
    pub fn closed(&mut self) -> Option<usize> { self.m_closed.take() }
}

// how far a strip with more tabs than room has slid left, and the tab it last brought into view
#[derive(Clone, Copy, Debug, Default)]
struct Slid {
    m_offset: f32,
    m_front: Option<usize>,
}

// where the tabs of a strip go: the room left for them and how far they slid out of it to the left
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shift {
    pub(crate) m_offset: f32,
    pub(crate) m_room: Rect,
}

// one arrow at an end of a strip with more tabs than room
struct ArrowRow {
    m_key: &'static str,
    m_tip: &'static str,
    m_facing: Facing,
    m_step: f32,
}

// what a tab's tip adds for the keys of its strip
const KEYS: &str = "Left and Right switch tabs";

// the share of the room one arrow click slides by
const ARROW_STEP: f32 = 0.5;

const ARROWS: [ArrowRow; 2] = [
    ArrowRow { m_key: "earlier", m_tip: "Show the tabs before these", m_facing: Facing::Left, m_step: -ARROW_STEP },
    ArrowRow { m_key: "later", m_tip: "Show the tabs after these", m_facing: Facing::Right, m_step: ARROW_STEP },
];

impl<'f> Ui<'f> {
    // a strip too narrow for its tabs gains an arrow at each end: a newly picked tab comes whole into view, the
    // arrows and the wheel move the rest
    pub(crate) fn tabSlide(&mut self, id: Id, widths: &[f32], active: usize, rect: Rect) -> Shift {
        let total: f32 = widths.iter().sum();
        if total <= rect.w {
            *self.kept::<Slid>(id) = Slid::default();
            return Shift { m_offset: 0.0, m_room: rect };
        }

        let theme: Theme = *self.theme();
        let arrow: f32 = theme.sizes.icon + theme.spacing.sm * 2.0;
        let room: Rect = Rect::new(rect.x + arrow, rect.y, (rect.w - arrow * 2.0).max(0.0), rect.h);
        let most: f32 = (total - room.w).max(0.0);
        let mut slid: Slid = *self.kept::<Slid>(id);
        if slid.m_front != Some(active) {
            let left: f32 = widths.iter().take(active).sum();
            let right: f32 = left + widths.get(active).copied().unwrap_or(0.0);
            slid.m_offset = slid.m_offset.max(right - room.w).min(left);
            slid.m_front = Some(active);
        }

        if self.events().pointer().is_some_and(|pointer| rect.contains(pointer)) {
            let wheel: Vec2 = self.eventsMut().takeWheel();
            slid.m_offset -= wheel.x + wheel.y;
        }

        for (row, x) in ARROWS.iter().zip([rect.x, room.right()]) {
            let cell: Rect = Rect::new(x, rect.y, arrow, rect.h);
            let more: bool = if row.m_step < 0.0 {
                slid.m_offset > 0.0
            } else {
                slid.m_offset < most
            };
            if self.tabArrow(id.with(row.m_key), cell, row, more) {
                slid.m_offset += room.w * row.m_step;
            }
        }

        slid.m_offset = slid.m_offset.clamp(0.0, most);
        *self.kept::<Slid>(id) = slid;
        Shift { m_offset: slid.m_offset, m_room: room }
    }

    // an arrow of a sliding strip, dim with nothing left on its side, true when it was clicked
    fn tabArrow(&mut self, id: Id, cell: Rect, row: &ArrowRow, more: bool) -> bool {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let state: ItemState = self.enabled(more).interact(id, cell, Sense::click());
        let lit: f32 = super::hovered(self, &state);
        let hover: Color = theme.palette.get(Slot::WidgetHover);
        let rest: Color = theme.palette.get(Slot::Text);
        let ink: Color = if more {
            rest
        } else {
            rest.withAlpha(rest.m_a * theme.disabled)
        };
        let painter: &mut Painter = self.painter();
        painter.rect(cell, hover.withAlpha(hover.m_a * lit));

        glyph::chevron(
            painter,
            cell.center(),
            theme.sizes.icon,
            row.m_facing,
            theme.sizes.border * skin.glyph.stroke,
            ink,
            &skin,
        );

        let clicked: bool = state.m_clicked;

        self.add(state, Look::None).tip(row.m_tip);
        clicked
    }

    // the tab the arrow keys moved to while the selected tab of a strip holds keyboard focus
    pub(crate) fn tabKeys(&mut self, ids: &[Id], active: usize) -> Option<usize> {
        let held: bool = ids.get(active).is_some_and(|id| self.m_gui.m_focus.m_id == Some(*id));
        if !held {
            return None;
        }

        let last: f64 = ids.len().saturating_sub(1) as f64;
        let next: usize = (active as f64 + self.keySteps(Key::Right, Key::Left)).clamp(0.0, last) as usize;
        if next == active {
            return None;
        }

        self.m_gui.m_focus.set(Some(ids[next]), true);

        self.repaint();
        Some(next)
    }

    // only the selected tab is a stop of the tab key, a press on another one still moves focus to it
    pub(crate) fn tabSense(&mut self, id: Id, cell: Rect, selected: bool, sense: Sense) -> ItemState {
        let sense: Sense = if selected { sense.focusable() } else { sense };
        let state: ItemState = self.interact(id, cell, sense);
        if !selected && (state.m_clicked || state.m_dragStarted) {
            self.m_gui.m_focus.set(Some(id), false);
        }

        state
    }

    // the body under a row of tabs: each tab's body keeps its own ids so what it scrolled and folded stays apart
    // from its peers, and a switch fades the body it left out below the new one
    pub fn tabBody<R>(&mut self, selected: usize, add: impl FnOnce(&mut Self) -> R) -> R {
        let id: Id = self.makeId("tab body");
        self.page(id, selected, |ui| ui.id(("tab", selected), add))
    }

    // a row of tabs, changed when the selection moves
    pub fn tabs(&mut self, bar: &mut TabBar, tabs: &[Tab<'_>]) -> Response<'_, 'f> {
        let id: Id = self.makeId("tabs");
        let theme: Theme = *self.theme();
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, theme.style.tabs.band(theme.sizes.title_band)));

        bar.m_selected = bar.m_selected.min(tabs.len().saturating_sub(1));

        let before: usize = bar.m_selected;
        let ids: Vec<Id> = (0..tabs.len()).map(|index| self.makeId(("tab", index))).collect();
        if let Some(next) = self.tabKeys(&ids, bar.m_selected) {
            bar.m_selected = next;
        }
        let joint: Option<Mark> = self.tabStrip(rect);

        let middle: bool = self.events().button(PointerButton::Middle).m_pressed;
        let widths: Vec<f32> = tabs.iter().map(|tab| self.tabWidth(tab)).collect();
        let shift: Shift = self.tabSlide(id.with("slide"), &widths, bar.m_selected, rect);
        self.painter().pushClip(shift.m_room);

        let mut x: f32 = shift.m_room.x - shift.m_offset;
        let mut chosen: Option<Rect> = None;
        for (index, tab) in tabs.iter().enumerate() {
            let cell: Rect = Rect::new(x, rect.y, widths[index], rect.h);
            let tabId: Id = ids[index];
            let cross: Rect = crossRect(&theme, cell);
            let close: Option<ItemState> =
                tab.m_closable.then(|| self.interact(tabId.with("close"), cross, Sense::click()));
            let state: ItemState = self.tabSense(tabId, cell, bar.m_selected == index, Sense::click());
            if state.m_clicked {
                bar.m_selected = index;
            }

            let closing: bool =
                close.is_some_and(|close| close.m_clicked) || (tab.m_closable && middle && state.m_hovered);
            if closing {
                bar.m_closed = Some(index);
            }

            if bar.m_selected == index {
                chosen = Some(cell);
            }

            self.paintTab(&state, tab, bar.m_selected == index, close.as_ref());

            let tip: Cow<'_, str> = keyedTip(&state, tab.m_tip, KEYS);
            self.add(state, Look::None).note(Role::Tab, tab.m_label, bar.m_selected == index).tip(&tip);

            x = cell.right();
        }

        if let Some(cell) = chosen {
            self.tabMarker(id, rect.pos(), cell);
        }
        self.painter().popClip();

        self.tabJoint(id, joint, rect, chosen);

        let mut state: ItemState = self.interact(id, rect, Sense::hover());
        state.m_changed = bar.m_selected != before;
        self.add(state, Look::None)
    }

    // tabs cover line at strip foot, a joined strip is painted once its open tab is known
    pub(crate) fn tabStrip(&mut self, rect: Rect) -> Option<Mark> {
        let theme: Theme = *self.theme();
        let painter: &mut Painter = self.painter();
        if theme.style.tabs.strip == RailMark::Join {
            return Some(painter.reserve());
        }

        painter.rect(rect, theme.palette.get(Slot::TitleBar));
        painter.underline(rect, theme.sizes.border, theme.palette.get(Slot::Border));
        None
    }

    // the strip parted around its open tab
    pub(crate) fn tabJoint(&mut self, id: Id, joint: Option<Mark>, strip: Rect, open: Option<Rect>) {
        let Some(mark) = joint else {
            return;
        };

        let theme: Theme = *self.theme();
        let cell: Option<Rect> = open.map(|cell| cell.intersection(&strip)).filter(|cell| cell.w > 0.0);
        let gap: Option<Rect> = cell.map(|cell| self.anchored(id.with("gap"), strip.pos(), cell, false));
        self.painter().fillMark(mark, |painter| match gap {
            Some(gap) => parted(painter, &theme, strip, gap),
            None => shelf(painter, &theme, strip),
        });
    }

    pub(crate) fn tabWidth(&mut self, tab: &Tab<'_>) -> f32 {
        let theme: Theme = *self.theme();
        let mut width: f32 = self.measure(TextStyle::CompactStrong, tab.m_label).x + theme.spacing.md * 2.0;
        if tab.m_icon.is_some() {
            width += theme.sizes.icon + theme.spacing.sm;
        }

        if tab.m_dirty {
            width += theme.sizes.dot + theme.spacing.sm;
        }

        if tab.m_closable {
            width += theme.sizes.icon + theme.spacing.sm;
        }
        width
    }

    // the accent band under the selected tab, gliding when the selection moves and riding with the strip
    pub(crate) fn tabMarker(&mut self, id: Id, strip: Vec2, cell: Rect) {
        let theme: Theme = *self.theme();
        if let Some(target) = theme.style.tabs.mark.bar(cell, theme.sizes.bar) {
            self.accent(id.with("marker"), strip, target, true);
        }
    }

    pub(crate) fn paintTab(&mut self, state: &ItemState, tab: &Tab<'_>, selected: bool, close: Option<&ItemState>) {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let cell: Rect = state.m_rect;
        let style: TextStyle = if selected {
            TextStyle::CompactStrong
        } else {
            TextStyle::Compact
        };
        let size: f32 = theme.fonts.compact;
        let label: Vec2 = self.measure(style, tab.m_label);
        let chosen: f32 = self.toggled(state.m_id.with(super::lights::ON), selected);
        let lit: f32 = super::hovered(self, state);
        let icon: Option<(Sprite, Rect)> =
            tab.m_icon.map(|sprite| (sprite, glyph::slot(cell, cell.x + theme.spacing.md, theme.sizes.icon)));
        let left: f32 = icon.map_or(cell.x + theme.spacing.md, |(_, slot)| slot.right() + theme.spacing.sm);
        let shown: f32 = chosen.max(lit);
        let danger: f32 = close
            .map_or(0.0, |close| self.lightOf(Part::Hover, close.m_id.with(super::lights::HOVER), close.m_hovered));
        let accent: Color = theme.palette.get(Slot::Accent);
        let ring: f32 = super::ring(self, state);
        let joined: bool = skin.tabs.strip == RailMark::Join;
        let control: Control = match (joined, selected) {
            (true, true) => Control::ActiveTab,
            (true, false) => Control::Tab,
            (false, true) => Control::ActiveSub,
            (false, false) => Control::SubTab,
        };
        let paint: Paint = theme.chrome(control).paint(lit, super::held(state));
        let (rest, open): (Color, Color) = (theme.palette.get(Slot::MutedText), theme.palette.get(Slot::Text));
        let ink: Color = if joined {
            paint.ink(if selected { open } else { rest })
        } else {
            rest.lerp(open, chosen)
        };

        let painter: &mut Painter = self.painter();
        painter.blended(cell, 0.0, theme.sizes.border, [paint.m_fill, paint.m_foot], paint.m_border);
        painter.border(cell, 0.0, theme.sizes.border, accent.withAlpha(accent.m_a * ring));
        if let Some((sprite, slot)) = icon {
            painter.sprite(sprite, slot, Color::WHITE);
        }
        painter.text(
            Vec2::new(left, cell.center().y - label.y * 0.5 - skin.touch.lift),
            style.face(),
            size,
            tab.m_label,
            ink,
        );
        if tab.m_dirty {
            let center: Vec2 = Vec2::new(left + label.x + theme.spacing.sm + theme.sizes.dot * 0.5, cell.center().y);
            painter.disc(center, theme.sizes.dot * 0.5, ink);
        }

        let Some(close) = close.filter(|_| shown > 0.0) else {
            return;
        };

        let red: Color = theme.palette.get(Slot::Danger);
        painter.rect(close.m_rect, red.withAlpha(red.m_a * danger));
        glyph::cross(
            painter,
            close.m_rect.center(),
            skin.tabs.cross.unwrap_or(close.m_rect.w),
            theme.sizes.border * skin.tabs.stroke.unwrap_or(skin.glyph.stroke),
            ink.withAlpha(ink.m_a * shown),
            &skin,
        );
    }
}

// a tab's tip with the keys of its strip, joined only while the tip can show
pub(crate) fn keyedTip<'a>(state: &ItemState, tip: &'a str, keys: &str) -> Cow<'a, str> {
    match (state.m_hovered || state.m_focused, tip.is_empty()) {
        (false, _) => Cow::Borrowed(tip),
        (true, true) => Cow::Owned(keys.to_owned()),
        (true, false) => Cow::Owned(format!("{tip}. {keys}")),
    }
}

// where the close cross sits in a tab cell
pub(crate) fn crossRect(theme: &Theme, cell: Rect) -> Rect {
    glyph::slot(cell, cell.right() - theme.spacing.sm - theme.sizes.icon, theme.sizes.icon)
}
