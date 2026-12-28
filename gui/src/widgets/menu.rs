use super::glyph::{self, Facing};
use super::popup::{self, PopupState, Side};
use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::host::PointerButton;
use crate::input::Button;
use crate::layout::Stack;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::{Slot, Space, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// which top menu of a bar is open
#[derive(Clone, Copy, Debug, Default)]
struct BarState {
    m_open: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowKind {
    Bar,
    Item,
    Sub,
}

// what a queued menu row paints
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub(crate) m_text: String,
    pub(crate) m_shortcut: String,
    pub(crate) m_check: Option<bool>,
    m_kind: RowKind,
    m_open: bool,
}

impl Row {
    pub(crate) fn item(text: &str, shortcut: &str, check: Option<bool>) -> Self {
        Self {
            m_text: text.to_string(),
            m_shortcut: shortcut.to_string(),
            m_check: check,
            m_kind: RowKind::Item,
            m_open: false,
        }
    }

    fn with(text: &str, kind: RowKind, open: bool) -> Self {
        Self { m_text: text.to_string(), m_shortcut: String::new(), m_check: None, m_kind: kind, m_open: open }
    }
}

impl<'f> Ui<'f> {
    // the strip of top menus along a window edge
    pub fn menuBar(&mut self, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        let id: Id = self.makeId("menubar");
        let theme: Theme = *self.theme();
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, theme.sizes.control + theme.spacing.xs * 2.0));
        let state: ItemState = self.interact(id, rect, Sense::hover());
        let painter: &mut Painter = self.painter();
        painter.rect(rect, theme.palette.get(Slot::TitleBar));
        painter.hline(rect.x, rect.right(), rect.bottom(), theme.sizes.border, theme.palette.get(Slot::Border));

        let outer: Option<Id> = self.m_popups.m_bar.replace(id);
        let stack: Stack = Stack::horizontal().withGap(Space::None).withPadding(Space::Xs);
        self.stackAt("bar", rect, stack, add);

        self.m_popups.m_bar = outer;
        self.add(state, Look::None)
    }

    // a menu that opens below its title in a bar, or to the right as a submenu inside another menu
    pub fn menu(&mut self, text: &str, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        let id: Id = self.makeId(("menu", text));
        match popup::current(self) {
            Some(parent) => self.submenu(id, parent, text, add),
            None => self.topMenu(id, text, add),
        }
    }

    // one action in a menu with its shortcut shown on the right, picking it closes the menus
    pub fn menuItem(&mut self, text: &str, shortcut: &str) -> Response<'_, 'f> {
        let state: ItemState = self.action(text, shortcut, false);
        self.add(state, Look::Row(Row::item(text, shortcut, None)))
    }

    // a menu action with a tick that flips the value
    pub fn menuCheck(&mut self, value: &mut bool, text: &str, shortcut: &str) -> Response<'_, 'f> {
        let mut state: ItemState = self.action(text, shortcut, true);
        if state.m_clicked {
            *value = !*value;
            state.m_changed = true;
        }
        self.add(state, Look::Row(Row::item(text, shortcut, Some(*value))))
    }

    fn topMenu(&mut self, id: Id, text: &str, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        let theme: Theme = *self.theme();
        let width: f32 = self.measure(TextStyle::Body, text).x + theme.spacing.md * 2.0;
        let rect: Rect = self.place(Vec2::new(width, theme.sizes.control));
        let state: ItemState = self.interact(id, rect, Sense::click());
        let mut open: bool = popup::opened(self, id);
        let bar: Option<Id> = self.m_popups.m_bar;
        if let Some(bar) = bar {
            let mut shown: Option<Id> = self.state::<BarState>(bar).m_open;
            let switch: bool = state.m_hovered && shown.is_some_and(|other| other != id);
            if state.m_clicked {
                shown = if shown == Some(id) { None } else { Some(id) };
            } else if switch {
                shown = Some(id);
            }
            open = shown == Some(id);
            self.state::<BarState>(bar).m_open = shown;
        } else if state.m_clicked {
            open = !open;
        }

        popup::set(self, id, open);

        let still: bool = popup::show(self, id, rect, Side::Below, theme.sizes.field, add);
        if let Some(bar) = bar.filter(|_| open && !still) {
            self.state::<BarState>(bar).m_open = None;
        }
        self.add(state, Look::Row(Row::with(text, RowKind::Bar, still)))
    }

    fn submenu(&mut self, id: Id, parent: Id, text: &str, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        let theme: Theme = *self.theme();
        let rect: Rect = self.rowRect(text, "", true);
        let state: ItemState = self.interact(id, rect, Sense::click());
        if state.m_hovered && state.m_enabled {
            self.state::<PopupState>(parent).m_child = Some(id);
        }

        let open: bool = self.state::<PopupState>(parent).m_child == Some(id);
        popup::set(self, id, open);

        let still: bool = popup::show(self, id, rect, Side::Right, theme.sizes.field, add);
        if open && !still {
            self.state::<PopupState>(parent).m_child = None;
        }
        self.add(state, Look::Row(Row::with(text, RowKind::Sub, still)))
    }

    fn action(&mut self, text: &str, shortcut: &str, checkable: bool) -> ItemState {
        let id: Id = self.makeId(("item", text, checkable));
        let rect: Rect = self.rowRect(text, shortcut, false);
        let state: ItemState = self.interact(id, rect, Sense::click());
        if let Some(parent) = popup::current(self).filter(|_| state.m_hovered) {
            self.state::<PopupState>(parent).m_child = None;
        }

        if state.m_clicked {
            self.m_popups.m_close = true;
        }
        state
    }

    // a full width menu row that asks its popup for room for the text, shortcut and arrow
    pub(crate) fn rowRect(&mut self, text: &str, shortcut: &str, sub: bool) -> Rect {
        let theme: Theme = *self.theme();
        let gap: f32 = theme.spacing.sm;
        let mut width: f32 = gap * 2.0 + theme.sizes.icon + gap + self.measure(TextStyle::Body, text).x;
        if !shortcut.is_empty() {
            width += theme.spacing.xl + self.measure(TextStyle::Small, shortcut).x;
        }

        if sub {
            width += gap + theme.sizes.icon;
        }
        popup::want(self, width);
        self.place(Vec2::new(width, theme.sizes.control))
    }
}

impl<'f> Response<'_, 'f> {
    // a menu opened at the pointer by a right click on this item, chain it last
    pub fn contextMenu(mut self, add: impl FnOnce(&mut Ui<'f>)) -> Self {
        let secondary: bool = self.ui().events().button(PointerButton::Secondary).m_pressed;
        self.menuWhen(secondary, add)
    }

    // the same opened only when the right button lets go without a drag, for canvases the right button pans
    pub fn clickMenu(mut self, add: impl FnOnce(&mut Ui<'f>)) -> Self {
        let button: Button = *self.ui().events().button(PointerButton::Secondary);
        self.menuWhen(button.m_released && !button.m_dragEnded, add)
    }

    fn menuWhen(mut self, open: bool, add: impl FnOnce(&mut Ui<'f>)) -> Self {
        let state: ItemState = self.state();
        let id: Id = state.m_id.with("context");
        let ui: &mut Ui<'f> = self.ui();
        let pointer: Option<Vec2> = ui.events().pointer().filter(|_| open && state.m_hovered);
        if let Some(pointer) = pointer {
            let popup: &mut PopupState = ui.state::<PopupState>(id);
            popup.m_open = true;
            popup.m_at = pointer;
        }

        let at: Vec2 = ui.state::<PopupState>(id).m_at;
        let width: f32 = ui.theme().sizes.field;
        popup::show(ui, id, Rect::fromPosSize(at, Vec2::ZERO), Side::Below, width, add);

        // the right press that opens the menu lands outside it and would close it at once
        if pointer.is_some() {
            ui.state::<PopupState>(id).m_open = true;
        }
        self
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, row: &Row) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let lit: f32 = ui.light(state.m_id.with(super::lights::HOVER), (state.m_hovered && state.m_enabled) || row.m_open);
    let ticked: f32 = ui.light(state.m_id.with(super::lights::ON), row.m_check == Some(true));
    let hover: Color = theme.palette.get(Slot::WidgetHover);
    let gap: f32 = theme.spacing.sm;
    let body: f32 = theme.fonts.body;
    let small: f32 = theme.fonts.small;
    let text: Vec2 = ui.fonts().measure(Face::Sans, body, &row.m_text);
    let shortcut: Vec2 = ui.fonts().measure(Face::Sans, small, &row.m_shortcut);
    let ink: Color = theme.palette.get(Slot::Text);
    let thin: f32 = theme.sizes.border * 2.0;

    let painter: &mut Painter = ui.painter();
    painter.rect(rect, hover.withAlpha(hover.m_a * lit));

    if row.m_kind == RowKind::Bar {
        painter.text(rect.center() - text * 0.5, Face::Sans, body, &row.m_text, ink);
        return;
    }

    let icon: Rect = glyph::slot(rect, rect.x + gap, theme.sizes.icon);
    if ticked > 0.0 {
        glyph::tick(painter, icon, thin, ink.withAlpha(ink.m_a * ticked));
    }

    let middle: f32 = rect.center().y;
    painter.text(Vec2::new(icon.right() + gap, middle - text.y * 0.5), Face::Sans, body, &row.m_text, ink);
    if !row.m_shortcut.is_empty() {
        let at: Vec2 = Vec2::new(rect.right() - gap - shortcut.x, middle - shortcut.y * 0.5);
        painter.text(at, Face::Sans, small, &row.m_shortcut, theme.palette.get(Slot::MutedText));
    }

    if row.m_kind == RowKind::Sub {
        let arrow: Rect = glyph::slot(rect, rect.right() - gap - theme.sizes.icon, theme.sizes.icon);
        glyph::chevron(painter, arrow.center(), theme.sizes.icon, Facing::Right, thin, ink);
    }
}
