use super::glyph::{self, Facing};
use super::popup::{self, PopupState, Side};
use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::host::PointerButton;
use crate::input::{Button, Key, Shortcut};
use crate::layout::{Align, Stack};
use crate::motion::Part;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::shape::Chosen;
use crate::theme::{Control, Paint, Slot, Space, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod row {
    pub const INDENT: &str = "  ";
}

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
    // text start in place of the usual one
    pub(crate) m_left: Option<f32>,
    m_kind: RowKind,
    m_open: bool,
}

impl Row {
    pub(crate) fn item(text: &str, shortcut: &str, check: Option<bool>) -> Self {
        Self {
            m_text: text.to_string(),
            m_shortcut: shortcut.to_string(),
            m_check: check,
            m_left: None,
            m_kind: RowKind::Item,
            m_open: false,
        }
    }

    fn with(text: &str, kind: RowKind, open: bool) -> Self {
        Self {
            m_text: text.to_string(),
            m_shortcut: String::new(),
            m_check: None,
            m_left: None,
            m_kind: kind,
            m_open: open,
        }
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
        painter.underline(rect, theme.sizes.border, theme.palette.get(Slot::Border));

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

    // a push button that opens a menu below it
    pub fn menuButton(&mut self, text: &str, tip: &str, add: impl FnOnce(&mut Self)) {
        let response: Response<'_, 'f> = self.button(text).tip(tip);
        let (id, anchor, clicked): (Id, Rect, bool) = (response.id().with("menu"), response.rect(), response.clicked());
        if clicked {
            let open: bool = popup::opened(self, id);
            popup::set(self, id, !open);
        }

        let width: f32 = self.theme().sizes.field;
        popup::show(self, id, anchor, Side::Below, width, add);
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
        let width: f32 = self.measure(TextStyle::Compact, text).x + theme.spacing.md * 2.0;
        let rect: Rect = self.place(Vec2::new(width, theme.sizes.row));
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
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        let keyed: bool = state.m_focused && self.eventsMut().take(Shortcut::plain(Key::Right));
        if (state.m_hovered || state.m_clicked || keyed) && state.m_enabled {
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
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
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
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let gap: f32 = theme.spacing.sm;
        let written: f32 = self.measure(TextStyle::Compact, text).x;
        let mut width: f32 = indent(self) + written + skin.item.right + skin.item.slack;
        if !shortcut.is_empty() {
            width += theme.spacing.xl + self.measure(TextStyle::Small, shortcut).x;
        }

        if sub {
            width += gap + theme.sizes.icon;
        }
        popup::want(self, width);

        let height: f32 = rowHeight(&theme);
        self.place(Vec2::new(width, height))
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

pub(crate) fn rowHeight(theme: &Theme) -> f32 { theme.style.item.height.unwrap_or(theme.sizes.row) }

// where a row's text starts
fn indent(ui: &mut Ui<'_>) -> f32 {
    let skin: Style = ui.theme().style;
    skin.item.left + ui.measure(TextStyle::Compact, row::INDENT).x
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, row: &Row) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let hovered: bool = (state.m_hovered && state.m_enabled) || row.m_open;
    let lit: f32 = ui.lightOf(Part::Hover, state.m_id.with(super::lights::HOVER), hovered);
    let chosen: f32 = ui.toggled(state.m_id.with(super::lights::ON), row.m_check == Some(true));
    let hover: Paint = theme.chrome(Control::Item).paint(lit, false);
    let inked: bool = skin.item.chosen == Chosen::Ink;
    let ink: Color = if inked && row.m_check == Some(true) {
        theme.palette.get(Slot::Accent)
    } else {
        hover.ink(theme.palette.get(Slot::Text))
    };
    let bold: bool = inked && (hovered || row.m_check == Some(true));
    let style: TextStyle = if bold {
        TextStyle::CompactStrong
    } else {
        TextStyle::Compact
    };
    let bar: f32 = if inked { 0.0 } else { chosen };
    let mark: Rect = Rect::new(rect.x, rect.y, theme.sizes.bar, rect.h);

    let painter: &mut Painter = ui.painter();
    painter.rect(rect, theme.faint().faded(bar));

    super::body(painter, &theme, rect, &hover);

    painter.stroke(mark, theme.palette.get(Slot::Accent).faded(bar));

    if row.m_kind == RowKind::Bar {
        ui.caption(rect, &row.m_text, TextStyle::Compact, Align::Center, ink);
        return;
    }

    let gap: f32 = theme.spacing.sm;
    let left: f32 = rect.x + row.m_left.unwrap_or_else(|| indent(ui));
    let label: Rect = Rect::new(left, rect.y, (rect.right() - skin.item.right - left).max(0.0), rect.h);
    ui.caption(label, &row.m_text, style, Align::Start, ink);
    if !row.m_shortcut.is_empty() {
        ui.caption(label, &row.m_shortcut, TextStyle::Small, Align::End, theme.palette.get(Slot::MutedText));
    }

    if row.m_kind == RowKind::Sub {
        let arrow: Rect = glyph::slot(rect, rect.right() - gap - theme.sizes.icon, theme.sizes.icon);
        let painter: &mut Painter = ui.painter();
        glyph::chevron(
            painter,
            arrow.center(),
            theme.sizes.icon,
            Facing::Right,
            theme.sizes.border * skin.glyph.stroke,
            ink,
            &skin,
        );
    }

    super::focusRing(ui, state);
}
