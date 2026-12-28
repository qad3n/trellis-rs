use crate::context::Ui;
use crate::headless::Role;
use crate::layout::{Align, aligned};
use crate::paint::Painter;
use crate::response::ItemState;
use crate::text::{Face, Fitted, TextStyle};
use crate::theme::{Chrome, Control, Paint, Slot, Theme};
pub use badge::Status;
pub use board::{Board, View as BoardView};
pub use buttons::Action;
pub use chart::Scale;
pub use check::Choice;
pub(crate) use chips::Chip;
pub use chips::Tag;
pub use chord::KeyChord;
pub use entry::Rolled;
pub(crate) use field::Field;
pub use files::{FilePicker, PickMode};
pub use image::Fit;
pub(crate) use inline::Flag;
pub(crate) use keybind::Pick;
pub(crate) use label::Text;
pub(crate) use labelled::Track;
pub use list::{FileTag, List, Marks, RowAction};
pub(crate) use menu::Row;
pub(crate) use multi::Entry;
pub use multi::{Choices, Hint};
pub(crate) use nav::Nav;
pub use number::Number;
pub use scroll::Scroll;
pub use select::{Picked, SelectItem, SelectStyle};
pub use selection::Selection;
pub use shell::{Shell, ShellAction};
pub(crate) use slider::Slide;
pub use table::{Cell, Column, Sort, Table};
pub(crate) use tabs::{Shift, crossRect, keyedTip};
pub use tabs::{Tab, TabBar};
pub use toast::Level;
pub(crate) use toast::{Toast, drawToasts};
pub use tree::{Place, Reorder, Tree};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
pub use unit::Unit;
pub(crate) use window::{closeMark, closeRect};

mod badge;
mod banner;
mod board;
mod button;
mod buttons;
mod card;
mod chart;
mod check;
mod chips;
mod chord;
mod color;
mod dropdown;
mod empty;
mod entry;
mod field;
mod files;
mod glyph;
mod image;
mod inline;
mod input;
mod keybind;
mod label;
mod labelled;
mod list;
mod menu;
mod modal;
mod multi;
mod nav;
mod number;
mod panel;
mod paths;
pub(crate) mod popup;
mod progress;
mod rows;
mod scroll;
mod section;
mod select;
mod selection;
mod shell;
mod slider;
mod table;
mod tabs;
mod toast;
mod toggle;
mod tree;
mod unit;
mod values;
mod window;

// the colour family a button or similar widget draws in
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tone {
    #[default]
    Normal,
    Primary,
    Danger,
}

impl Tone {
    pub(crate) fn control(self) -> Control {
        match self {
            Self::Normal => Control::Button,
            Self::Primary => Control::Primary,
            Self::Danger => Control::Danger,
        }
    }
}

// what a queued widget paints once its modifiers are in
#[derive(Clone, Debug)]
pub(crate) enum Look {
    None,
    Text(Text),
    Button { text: String, icon: Option<trellis_render::Sprite> },
    Link(String),
    Toggle { text: String, on: bool },
    Check { text: String, on: bool, mark: Choice },
    Field(Field),
    Value { text: String, editing: bool },
    Slide(Slide),
    Dropdown { text: String, open: bool },
    Section { title: String, open: f32 },
    Header { text: String, trailing: String },
    Badge { text: String, status: Status, press: bool },
    Progress(Option<f32>),
    Image { sprite: Option<trellis_render::Sprite>, fit: Fit },
    Swatch(Color),
    Ink { color: Color, chosen: bool },
    Row(Row),
    Nav(Nav),
    Segments(values::Segments),
    Chip(Chip),
    Track(Track),
    Pick(Pick),
    Entry(Entry),
    Flag(Flag),
}

#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub(crate) m_state: ItemState,
    pub(crate) m_look: Look,
    pub(crate) m_tone: Tone,
    pub(crate) m_tip: Option<String>,
    pub(crate) m_note: Option<Note>,
    // the row around the widget when hovering all of it shows the tip
    pub(crate) m_host: Option<ItemState>,
}

// what a widget with no look of its own says about itself in a recorded tree
#[derive(Clone, Debug)]
pub(crate) struct Note {
    pub(crate) m_role: Role,
    pub(crate) m_label: String,
    pub(crate) m_value: String,
    pub(crate) m_selected: bool,
}

impl Note {
    pub(crate) fn new(role: Role, label: &str, value: &str, selected: bool) -> Self {
        Self { m_role: role, m_label: label.to_string(), m_value: value.to_string(), m_selected: selected }
    }
}

// role, label, value and selected state of a queued widget, None when it says nothing
pub(crate) fn describe(item: &Item) -> Option<Note> {
    if let Some(note) = &item.m_note {
        return Some(note.clone());
    }

    let described: Note = match &item.m_look {
        Look::None => return None,
        Look::Text(text) => Note::new(Role::Label, &text.m_text, "", false),
        Look::Button { text, .. } => Note::new(Role::Button, text, "", false),
        Look::Link(text) => Note::new(Role::Link, text, "", false),
        Look::Toggle { text, on } => Note::new(Role::Toggle, text, onOff(*on), *on),
        Look::Check { text, on, mark: Choice::Check } => Note::new(Role::Check, text, onOff(*on), *on),
        Look::Check { text, on, mark: Choice::Radio } => Note::new(Role::Radio, text, onOff(*on), *on),
        Look::Field(field) => Note::new(Role::Field, &field.m_hint, &field.m_text, false),
        Look::Value { text, .. } => Note::new(Role::Number, "", text, false),
        Look::Slide(slide) => Note::new(Role::Slider, "", &slide.m_text, false),
        Look::Dropdown { text, open } => Note::new(Role::Dropdown, "", text, *open),
        Look::Section { title, open } => Note::new(Role::Section, title, "", *open > 0.0),
        Look::Header { text, trailing } => Note::new(Role::Header, text, trailing, false),
        Look::Badge { text, .. } => Note::new(Role::Badge, text, "", false),
        Look::Progress(amount) => Note::new(Role::Progress, "", &amount.map_or(String::new(), percent), false),
        Look::Image { .. } => Note::new(Role::Image, "", "", false),
        Look::Swatch(color) => Note::new(Role::Swatch, "", &format!("{color:?}"), false),
        Look::Ink { color, chosen } => Note::new(Role::Swatch, "", &format!("{color:?}"), *chosen),
        Look::Row(row) => Note::new(Role::MenuItem, &row.m_text, &row.m_shortcut, row.m_check.unwrap_or(false)),
        Look::Nav(nav) => Note::new(Role::Nav, &nav.m_label, &nav.m_badge, nav.m_active),
        Look::Segments(segments) => {
            let chosen: &str = segments.m_options.get(segments.m_chosen).map_or("", String::as_str);
            Note::new(Role::Radio, "", chosen, false)
        }

        Look::Chip(chip) => Note::new(Role::Badge, &chip.m_text, "", false),
        Look::Track(track) => Note::new(Role::Slider, "", &track.m_text, false),
        Look::Pick(pick) => Note::new(Role::Button, "", &pick.m_text, false),
        Look::Entry(entry) => Note::new(Role::MenuItem, &entry.m_text, &entry.m_note, entry.m_tick.unwrap_or(false)),
        Look::Flag(flag) => Note::new(Role::Toggle, &flag.m_text, onOff(flag.m_on), flag.m_on),
    };
    Some(described)
}

fn onOff(on: bool) -> &'static str { if on { "on" } else { "off" } }

fn percent(share: f32) -> String {
    let whole: f32 = share * 100.0;
    format!("{whole:.0}%")
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item) {
    match &item.m_look {
        Look::None => {}
        Look::Text(text) => label::paint(ui, item, text),
        Look::Button { text, icon } => button::paint(ui, item, text, icon.as_ref()),
        Look::Link(text) => label::paintLink(ui, item, text),
        Look::Toggle { text, on } => check::paint(ui, item, text, *on, Choice::Check),
        Look::Check { text, on, mark } => check::paint(ui, item, text, *on, *mark),
        Look::Field(field) => field::paint(ui, item, field),
        Look::Value { text, editing } => number::paint(ui, item, text, *editing),
        Look::Slide(slide) => slider::paint(ui, item, slide),
        Look::Dropdown { text, open } => dropdown::paint(ui, item, text, *open),
        Look::Section { title, open } => section::paint(ui, item, title, *open),
        Look::Header { text, trailing } => section::paintHeader(ui, item, text, trailing),
        Look::Badge { text, status, press } => badge::paint(ui, item, text, *status, *press),
        Look::Progress(amount) => progress::paint(ui, item, *amount),
        Look::Image { sprite, fit } => image::paint(ui, item, sprite.as_ref(), *fit),
        Look::Swatch(color) => color::paintSwatch(ui, item, *color),
        Look::Ink { color, chosen } => color::paintInk(ui, item, *color, *chosen),
        Look::Row(row) => menu::paint(ui, item, row),
        Look::Nav(nav) => nav::paint(ui, item, nav),
        Look::Segments(segments) => values::paint(ui, item, segments),
        Look::Chip(chip) => chips::paint(ui, item, chip),
        Look::Track(track) => labelled::paint(ui, item, track),
        Look::Pick(pick) => keybind::paint(ui, item, pick),
        Look::Entry(entry) => multi::paint(ui, item, entry),
        Look::Flag(flag) => inline::paint(ui, item, flag),
    }
}

// what each light of a widget is kept under beside its id
pub(crate) mod lights {
    pub const HOVER: &str = "hover";
    pub const PRESS: &str = "press";
    pub const FOCUS: &str = "focus";
    pub const ON: &str = "on";
}

// caps sit low in the line box so labels rise a pixel
const LIFT: f32 = 1.0;

pub(crate) fn held(state: &ItemState) -> bool { state.m_enabled && state.m_pressed && state.m_hovered }

// the control's box with its hover light, the held state shows at once
pub(crate) fn chrome(ui: &mut Ui<'_>, state: &ItemState, control: Control) -> Paint {
    let held: bool = held(state);
    let lit: bool = state.m_hovered && state.m_enabled && !held;
    let hover: f32 = ui.light(state.m_id.with(lights::HOVER), lit);
    ui.theme().chrome(control).paint(hover, held)
}

impl Ui<'_> {
    // one line of text in a rect, shrunk or cut when it does not fit
    pub fn caption(&mut self, rect: Rect, text: &str, style: TextStyle, align: Align, color: Color) {
        if rect.w <= 0.0 || text.is_empty() {
            return;
        }

        let (face, size): (Face, f32) = (style.face(), style.size(&self.theme().fonts));
        let fitted: Fitted = self.fonts().fitted(face, size, text, rect.size());
        if fitted.m_text.len() != text.len() {
            self.m_cut = Some(text.to_string());
        }

        let left: f32 = rect.x + aligned(align, rect.w, fitted.m_measured.x);
        let top: f32 = rect.y + (rect.h - fitted.m_measured.y) * 0.5 - LIFT;
        let at: Vec2 = Vec2::new(left, top);
        match fitted.m_wrap {
            Some(width) => {
                self.m_gui.m_painter.textWrapped(at, face, fitted.m_size, width, &fitted.m_text, color);
            }

            None => self.m_gui.m_painter.text(at, face, fitted.m_size, &fitted.m_text, color),
        }
    }

    // the text cut with an ellipsis to the width, a cut text shows in full as the painted widget's tip
    pub fn fit(&mut self, face: Face, size: f32, text: &str, width: f32) -> String {
        let shown: String = self.fonts().ellipsize(face, size, text, width).into_owned();
        if shown.len() != text.len() {
            self.m_cut = Some(text.to_string());
        }
        shown
    }

    // the hover and selection fills of a row as their lights have them, drawn in that order
    pub fn rowFills(&mut self, state: &ItemState, selected: bool) -> [Color; 2] {
        let chosen: f32 = self.light(state.m_id.with(lights::ON), selected);
        let lit: f32 = hovered(self, state);
        let chrome: Chrome = self.theme().chrome(Control::Item);
        [chrome.m_hover.m_fill.faded(lit), self.theme().faint().faded(chosen)]
    }
}

// the hover light of an enabled widget
pub(crate) fn hovered(ui: &mut Ui<'_>, state: &ItemState) -> f32 {
    ui.light(state.m_id.with(lights::HOVER), state.m_hovered && state.m_enabled)
}

// the accent ring over a control the keyboard focused
pub(crate) fn focusRing(ui: &mut Ui<'_>, state: &ItemState) {
    let lit: f32 = ring(ui, state);
    let theme: Theme = *ui.theme();
    let accent: Color = theme.palette.get(Slot::Accent).faded(lit);
    ui.m_gui.m_painter.border(state.m_rect, theme.rounding.widget, theme.sizes.border, accent);
}

// the focus ring's light, on while the keyboard put focus here
pub(crate) fn ring(ui: &mut Ui<'_>, state: &ItemState) -> f32 {
    let shown: bool = state.m_focused && ui.m_gui.m_focus.m_visible;
    ui.light(state.m_id.with(lights::FOCUS), shown)
}

// a widget box with the theme rounding and border
pub(crate) fn frame(painter: &mut Painter, theme: &Theme, rect: Rect, fill: Color, edge: Color) {
    let radius: f32 = theme.rounding.widget;
    painter.roundRect(rect, radius, fill);
    painter.border(rect, radius, theme.sizes.border, edge);
}

// a one pixel shade at the foot of a floating box
pub(crate) fn footShade(painter: &mut Painter, theme: &Theme, rect: Rect, surface: Color) {
    const SHADE: f32 = 0.7;
    let line: f32 = theme.sizes.border;
    let y: f32 = rect.bottom() - line * 2.0;
    painter.stroke(Rect::new(rect.x + line, y, rect.w - line * 2.0, line), surface.scaled(SHADE));
}

// the sheet behind menus and dropdowns
pub(crate) fn sheet(painter: &mut Painter, theme: &Theme, rect: Rect) {
    let window: Color = theme.palette.get(Slot::Window);
    painter.roundRect(rect, theme.rounding.popup, window);
    painter.border(rect, theme.rounding.popup, theme.sizes.border, theme.palette.get(Slot::Border));

    footShade(painter, theme, rect, window);
}

// the box behind tooltips
pub(crate) fn tipBox(painter: &mut Painter, theme: &Theme, rect: Rect) {
    let fill: Color = theme.palette.get(Slot::Widget);
    painter.roundRect(rect, theme.rounding.popup, fill);
    painter.border(rect, theme.rounding.popup, theme.sizes.border, theme.palette.get(Slot::WidgetPressed));

    footShade(painter, theme, rect, fill);
}

// a title band with its accent rule and the shade under it
pub(crate) fn titleBand(painter: &mut Painter, theme: &Theme, band: Rect, rule: Color) {
    let fill: Color = theme.sidebarFill();
    let (border, bar): (f32, f32) = (theme.sizes.border, theme.sizes.bar);
    let under: Rect = Rect::new(band.x, band.bottom() - bar, band.w, bar);

    painter.rect(band, fill);
    painter.stroke(under, rule);
    painter.stroke(Rect::new(band.x, band.bottom(), band.w, border), fill.scaled(0.7));
}

// the item's rect with text padding taken off both sides
pub(crate) fn padded(theme: &Theme, rect: Rect) -> Rect {
    let pad: f32 = theme.spacing.sm;
    Rect::new(rect.x + pad, rect.y, (rect.w - pad * 2.0).max(0.0), rect.h)
}
