use crate::context::Ui;
use crate::headless::Role;
use crate::paint::Painter;
use crate::response::ItemState;
use crate::text::Face;
use crate::theme::{Palette, Shade, Slot, Theme, shade};
pub use badge::Status;
pub use board::{Board, View as BoardView};
pub use chart::Scale;
pub use check::Choice;
pub(crate) use field::Field;
pub use files::{FilePicker, PickMode};
pub use image::Fit;
pub(crate) use label::Text;
pub use list::{FileTag, List, Marks, RowAction};
pub(crate) use menu::Row;
pub(crate) use nav::Nav;
pub use number::Number;
pub use scroll::Scroll;
pub use selection::Selection;
pub(crate) use slider::Slide;
pub use table::{Cell, Column, Sort, Table};
pub(crate) use tabs::{Shift, crossRect, keyedTip};
pub use tabs::{Tab, TabBar};
pub use toast::Level;
pub(crate) use toast::{Toast, drawToasts};
pub use tree::{Place, Reorder, Tree};
use trellis_core::math::{Color, Rect};
pub(crate) use window::{closeMark, closeRect};

mod badge;
mod board;
mod button;
mod chart;
mod check;
mod color;
mod dropdown;
mod empty;
mod field;
mod files;
mod glyph;
mod image;
mod input;
mod label;
mod list;
mod menu;
mod modal;
mod nav;
mod number;
mod panel;
mod paths;
pub(crate) mod popup;
mod progress;
mod scroll;
mod section;
mod selection;
mod slider;
mod table;
mod tabs;
mod toast;
mod toggle;
mod tree;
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
    // rest, hover and pressed fills for this tone
    pub fn fills(self, theme: &Theme) -> (Color, Color, Color) {
        let palette: &Palette = &theme.palette;
        match self {
            Self::Normal => {
                (palette.get(Slot::Widget), palette.get(Slot::WidgetHover), palette.get(Slot::WidgetPressed))
            }

            Self::Primary => {
                let accent: Color = palette.get(Slot::Accent);
                (accent, palette.get(Slot::AccentHover), shade(accent, Shade::Pressed))
            }

            Self::Danger => {
                let danger: Color = palette.get(Slot::Danger);
                (danger, shade(danger, Shade::Hover), shade(danger, Shade::Pressed))
            }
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
    Badge { text: String, status: Status, press: bool },
    Progress(Option<f32>),
    Image { sprite: Option<trellis_render::Sprite>, fit: Fit },
    Swatch(Color),
    Ink { color: Color, chosen: bool },
    Row(Row),
    Nav(Nav),
    Segments(values::Segments),
}

#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub(crate) m_state: ItemState,
    pub(crate) m_look: Look,
    pub(crate) m_tone: Tone,
    pub(crate) m_tip: Option<String>,
    pub(crate) m_note: Option<Note>,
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
        Look::Toggle { text, on } => toggle::paint(ui, item, text, *on),
        Look::Check { text, on, mark } => check::paint(ui, item, text, *on, *mark),
        Look::Field(field) => field::paint(ui, item, field),
        Look::Value { text, editing } => number::paint(ui, item, text, *editing),
        Look::Slide(slide) => slider::paint(ui, item, slide),
        Look::Dropdown { text, open } => dropdown::paint(ui, item, text, *open),
        Look::Section { title, open } => section::paint(ui, item, title, *open),
        Look::Badge { text, status, press } => badge::paint(ui, item, text, *status, *press),
        Look::Progress(amount) => progress::paint(ui, item, *amount),
        Look::Image { sprite, fit } => image::paint(ui, item, sprite.as_ref(), *fit),
        Look::Swatch(color) => color::paintSwatch(ui, item, *color),
        Look::Ink { color, chosen } => color::paintInk(ui, item, *color, *chosen),
        Look::Row(row) => menu::paint(ui, item, row),
        Look::Nav(nav) => nav::paint(ui, item, nav),
        Look::Segments(segments) => values::paint(ui, item, segments),
    }
}

// what each light of a widget is kept under beside its id
pub(crate) mod lights {
    pub const HOVER: &str = "hover";
    pub const PRESS: &str = "press";
    pub const FOCUS: &str = "focus";
    pub const ON: &str = "on";
}

// fill lit from rest to hover and on to pressed while held, each light cut fast when it goes
pub(crate) fn fill(ui: &mut Ui<'_>, state: &ItemState, fills: (Color, Color, Color)) -> Color {
    let (rest, hover, pressed): (Color, Color, Color) = fills;
    let lit: f32 = hovered(ui, state);
    let held: f32 = ui.light(state.m_id.with(lights::PRESS), state.m_pressed);
    rest.lerp(hover, lit).lerp(pressed, held)
}

// rest, hover and pressed fills part way from one tone to another, such as off to on
pub(crate) fn toward(from: Tone, to: Tone, theme: &Theme, share: f32) -> (Color, Color, Color) {
    let (rest, hover, pressed): (Color, Color, Color) = from.fills(theme);
    let (lit, lifted, held): (Color, Color, Color) = to.fills(theme);
    (rest.lerp(lit, share), hover.lerp(lifted, share), pressed.lerp(held, share))
}

impl Ui<'_> {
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
        let (hover, selection): (Color, Color) = (self.color(Slot::WidgetHover), self.color(Slot::Selection));
        [hover.withAlpha(hover.m_a * lit * (1.0 - chosen)), selection.withAlpha(selection.m_a * chosen)]
    }
}

// the hover light of an enabled widget
pub(crate) fn hovered(ui: &mut Ui<'_>, state: &ItemState) -> f32 {
    ui.light(state.m_id.with(lights::HOVER), state.m_hovered && state.m_enabled)
}

// the accent edge fading in when the keyboard put focus here, the plain border otherwise
pub(crate) fn edge(ui: &mut Ui<'_>, state: &ItemState) -> Color {
    let lit: f32 = ring(ui, state);
    ui.color(Slot::Border).lerp(ui.color(Slot::Accent), lit)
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

// the item's rect with text padding taken off both sides
pub(crate) fn padded(theme: &Theme, rect: Rect) -> Rect {
    let pad: f32 = theme.spacing.sm;
    Rect::new(rect.x + pad, rect.y, (rect.w - pad * 2.0).max(0.0), rect.h)
}
