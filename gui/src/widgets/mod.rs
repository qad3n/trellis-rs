use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::layout::{Align, aligned};
use crate::menu::shelf;
use crate::motion::Part;
use crate::paint::{BoxMetrics, Painter, grid};
use crate::response::ItemState;
use crate::text::{Face, Fitted, TextStyle};
use crate::theme::shape::{RailMark, Relief};
use crate::theme::style::{FloatStyle, PopupStyle, StatusStyle};
use crate::theme::{Control, Paint, Slot, Style, Theme};
pub use badge::Status;
pub use board::{Board, View as BoardView};
pub use buttons::Action;
pub use chart::Scale;
pub use check::Choice;
pub(crate) use chips::Chip;
pub use chips::Tag;
pub use chord::KeyChord;
pub use code::{CodeCaret, CodeFocus, CodeLook};
pub use entry::Rolled;
pub(crate) use field::Field;
pub use files::{FilePicker, PickMode};
pub use hosted::OpenWindow;
pub use image::Fit;
pub(crate) use image::fitRect;
pub(crate) use inline::Flag;
pub(crate) use keybind::Pick;
pub(crate) use label::Text;
pub(crate) use labelled::Track;
pub use list::{FileTag, List, Marks, RowAction};
pub(crate) use menu::Row;
pub use mode::KeyMode;
pub(crate) use multi::Entry;
pub use multi::{Choices, Hint};
pub(crate) use nav::Nav;
pub use number::Number;
pub use picker::Rainbow;
pub use place::{Backing, LabelLook};
pub(crate) use rich::Rich;
pub use rich::Snug;
pub use scroll::Scroll;
pub use section::OpenSection;
pub use select::{Picked, SelectItem, SelectStyle};
pub use selection::Selection;
pub use sheets::OpenPopup;
pub use shell::{Shell, ShellAction};
pub(crate) use slider::Slide;
pub(crate) use surround::within;
pub use table::{Cell, Column, Sort, Table};
pub(crate) use tabs::{Shift, crossRect, keyedTip};
pub use tabs::{Tab, TabBar};
pub use toast::Level;
pub(crate) use toast::{Toasts, drawToasts};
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
pub(crate) mod casing;
mod chart;
mod check;
mod chips;
mod chord;
mod code;
mod color;
mod dropdown;
pub(crate) mod edges;
mod empty;
mod entry;
mod field;
mod fieldset;
mod files;
mod glyph;
mod hosted;
mod image;
mod inline;
mod input;
mod keybind;
mod label;
mod labelled;
mod list;
mod menu;
mod modal;
mod mode;
mod multi;
mod nav;
mod number;
mod panel;
mod paths;
mod picker;
mod place;
pub(crate) mod popup;
mod progress;
mod rich;
mod rows;
mod scroll;
mod section;
mod select;
mod selection;
mod sheets;
mod shell;
mod slider;
mod surround;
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
    Rich(Rich),
    Button { text: String, icon: Option<trellis_render::Sprite> },
    Link(String),
    Toggle { text: String, on: bool },
    Check { text: String, on: bool, mark: Choice },
    Field(Field),
    Value { text: String, editing: bool },
    Slide(Slide),
    Dropdown { text: String, open: bool },
    Section { title: String, trailing: String, open: f32 },
    Header { text: String, trailing: String },
    BoxTitle { text: String, trailing: String },
    Legend(String),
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
        Look::Rich(rich) => Note::new(Role::Label, rich.m_markup.text(), "", false),
        Look::Button { text, .. } => Note::new(Role::Button, text, "", false),
        Look::Link(text) => Note::new(Role::Link, text, "", false),
        Look::Toggle { text, on } => Note::new(Role::Toggle, text, onOff(*on), *on),
        Look::Check { text, on, mark: Choice::Check } => Note::new(Role::Check, text, onOff(*on), *on),
        Look::Check { text, on, mark: Choice::Radio } => Note::new(Role::Radio, text, onOff(*on), *on),
        Look::Field(field) => Note::new(Role::Field, &field.m_hint, &field.m_text, false),
        Look::Value { text, .. } => Note::new(Role::Number, "", text, false),
        Look::Slide(slide) => Note::new(Role::Slider, "", &slide.m_text, false),
        Look::Dropdown { text, open } => Note::new(Role::Dropdown, "", text, *open),
        Look::Section { title, open, .. } => Note::new(Role::Section, title, "", *open > 0.0),
        Look::Header { text, trailing } | Look::BoxTitle { text, trailing } => {
            Note::new(Role::Header, text, trailing, false)
        }

        Look::Legend(text) => Note::new(Role::Header, text, "", false),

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
        Look::Rich(rich) => rich::paint(ui, item, rich),
        Look::Button { text, icon } => button::paint(ui, item, text, icon.as_ref()),
        Look::Link(text) => label::paintLink(ui, item, text),
        Look::Toggle { text, on } | Look::Check { text, on, .. } => check::paint(ui, item, text, *on),
        Look::Field(field) => field::paint(ui, item, field),
        Look::Value { text, editing } => number::paint(ui, item, text, *editing),
        Look::Slide(slide) => slider::paint(ui, item, slide),
        Look::Dropdown { text, open } => dropdown::paint(ui, item, text, *open),
        Look::Section { title, trailing, open } => section::paint(ui, item, [title, trailing], *open),
        Look::Header { text, trailing } => section::paintHeader(ui, item, text, trailing),
        Look::BoxTitle { text, trailing } => casing::paintTitle(ui, item, text, trailing),
        Look::Legend(text) => fieldset::paint(ui, item, text),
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

// label offset while held
pub(crate) fn sink(held: bool, skin: &Style) -> f32 { if held { skin.touch.sink } else { 0.0 } }

pub(crate) fn held(state: &ItemState) -> bool { state.m_enabled && state.m_pressed && state.m_hovered }

// the control's box with its hover light, the held state shows at once
pub(crate) fn chrome(ui: &mut Ui<'_>, state: &ItemState, control: Control) -> Paint {
    let held: bool = held(state);
    let lit: bool = state.m_hovered && state.m_enabled && !held;
    let hover: f32 = ui.lightOf(Part::Hover, state.m_id.with(lights::HOVER), lit);
    ui.theme().chrome(control).paint(hover, held)
}

impl Ui<'_> {
    // one line of text in a rect, shrunk or cut when it does not fit
    pub fn caption(&mut self, rect: Rect, text: &str, style: TextStyle, align: Align, color: Color) {
        let skin: Style = self.theme().style;
        if rect.w <= 0.0 || text.is_empty() {
            return;
        }

        if self.captionTagged(rect, text, style, aligned(align, 1.0, 0.0), color) {
            return;
        }

        let (face, size): (Face, f32) = (style.face(), style.size(&self.theme().fonts));
        let fitted: Fitted = self.fonts().fitted(face, size, text, rect.size());
        if fitted.m_text.len() != text.len() {
            self.m_cut = Some(text.to_string());
        }

        let left: f32 = rect.x + aligned(align, rect.w, fitted.m_measured.x);
        let top: f32 = rect.y + (rect.h - fitted.m_measured.y) * 0.5 - skin.touch.lift;
        let at: Vec2 = Vec2::new(left, top);
        match fitted.m_wrap {
            Some(width) => {
                self.m_gui.m_painter.textWrapped(at, face, fitted.m_size, width, &fitted.m_text, color);
            }

            None => self.m_gui.m_painter.text(at, face, fitted.m_size, &fitted.m_text, color),
        }
    }

    // top of first text line level with a drawn mark
    pub(crate) fn level(&mut self, mark: Rect, style: TextStyle) -> f32 {
        let size: f32 = style.size(&self.theme().fonts);
        let origin: f32 = self.painter().origin().y;
        self.fonts().level(style.face(), size, mark.center().y + origin) - origin
    }

    // caption from left edge on, level with a drawn mark
    pub(crate) fn captionBeside(
        &mut self,
        mark: Rect,
        (left, width): (f32, f32),
        text: &str,
        style: TextStyle,
        color: Color,
    ) {
        let theme: Theme = *self.theme();
        let top: f32 = self.level(mark, style) + theme.style.touch.lift;
        let height: f32 = self.fonts().lineHeight(style.face(), style.size(&theme.fonts));
        self.caption(Rect::new(left, top, width, height), text, style, Align::Start, color);
    }

    // the same over a dark edge
    pub(crate) fn captionEdged(
        &mut self,
        rect: Rect,
        text: &str,
        style: TextStyle,
        align: Align,
        color: Color,
        relief: Relief,
    ) {
        let theme: &Theme = self.theme();
        let shade: Color = theme.style.relief.color.color(&theme.palette);
        for [x, y] in relief.offsets() {
            self.caption(Rect::new(rect.x + x, rect.y + y, rect.w, rect.h), text, style, align, shade);
        }

        self.caption(rect, text, style, align, color);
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
        let (lit, chosen): (f32, f32) = self.rowLights(state, selected);
        let theme: &Theme = self.theme();
        let hover: Paint = theme.chrome(Control::Item).m_hover;
        let plate: Color = match theme.style.item.plate {
            Some(tint) => tint.color(&theme.palette),
            None => theme.chrome(Control::ActiveSub).m_normal.m_fill,
        };
        [hover.m_fill.faded(lit), plate.faded(chosen)]
    }

    // the hover and selection lights of a row
    pub(crate) fn rowLights(&mut self, state: &ItemState, selected: bool) -> (f32, f32) {
        let chosen: f32 = self.toggled(state.m_id.with(lights::ON), selected);
        (hovered(self, state), chosen)
    }
}

// the hover light of an enabled widget
pub(crate) fn hovered(ui: &mut Ui<'_>, state: &ItemState) -> f32 {
    ui.lightOf(Part::Hover, state.m_id.with(lights::HOVER), state.m_hovered && state.m_enabled)
}

// the accent ring over a control the keyboard focused
pub(crate) fn focusRing(ui: &mut Ui<'_>, state: &ItemState) { ringAt(ui, state, state.m_rect); }

// the same ring just outside a control filled with colour
pub(crate) fn outerRing(ui: &mut Ui<'_>, state: &ItemState) {
    let around: Rect = state.m_rect.inset(-ui.theme().sizes.bar);
    ringAt(ui, state, around);
}

fn ringAt(ui: &mut Ui<'_>, state: &ItemState, rect: Rect) {
    let lit: f32 = ring(ui, state);
    let theme: &Theme = ui.theme();
    let (border, accent): (f32, Color) = (theme.sizes.border, theme.palette.get(Slot::Accent).faded(lit));
    ui.m_gui.m_painter.border(rect, border, accent);
}

// the focus ring's light, on while the keyboard put focus here
pub(crate) fn ring(ui: &mut Ui<'_>, state: &ItemState) -> f32 {
    let shown: bool = state.m_focused && ui.m_gui.m_focus.m_visible;
    ui.light(state.m_id.with(lights::FOCUS), shown)
}

// the dark film over a held control
pub(crate) fn pressTint(ui: &mut Ui<'_>, rect: Rect, id: Id, held: bool) {
    let skin: Style = ui.theme().style;
    let lit: f32 = ui.lightOf(Part::Press, id.with(lights::PRESS), held);
    let veil: Color = ui.color(Slot::Veil);
    ui.painter().rect(rect, veil.withAlpha(skin.touch.film * lit));
}

// control box with theme border
pub(crate) fn frame(painter: &mut Painter, theme: &Theme, rect: Rect, fill: Color, edge: Color) {
    painter.framed(rect, theme.sizes.border, fill, edge);
}

// the box of a control in one of its states
pub(crate) fn body(painter: &mut Painter, theme: &Theme, rect: Rect, paint: &Paint) {
    let blend: [Color; 2] = [paint.m_fill, paint.m_foot];
    painter.blended(rect, theme.sizes.border, blend, paint.m_border);
    if theme.style.touch.solid && painter.dim() < 1.0 {
        painter.undimmed(|painter| painter.border(rect, theme.sizes.border, paint.m_border));
    }

    innerLine(painter, theme, rect, paint.m_line);
}

// a second line just inside the edge of a box
pub(crate) fn innerLine(painter: &mut Painter, theme: &Theme, rect: Rect, color: Color) {
    if color.m_a <= 0.0 {
        return;
    }

    let width: f32 = grid::snapSize(theme.sizes.border, painter.scale());
    painter.border(rect.inset(width), theme.sizes.border, color);
}

// the hover fill of a row with the plate of a picked one over it
pub(crate) fn rowBack(painter: &mut Painter, theme: &Theme, rect: Rect, (lit, chosen): (f32, f32)) {
    painter.rect(rect, theme.chrome(Control::Item).m_hover.m_fill.faded(lit));

    plate(painter, theme, rect, chosen);
}

// a picked row looks like the open sub tab
pub(crate) fn plate(painter: &mut Painter, theme: &Theme, rect: Rect, light: f32) {
    if light <= 0.0 {
        return;
    }

    if let Some(tint) = theme.style.item.plate {
        painter.rect(rect, tint.color(&theme.palette).faded(light));
    } else {
        body(painter, theme, rect, &theme.chrome(Control::ActiveSub).m_normal.faded(light));
    }
}

// a tint and an outline in one colour
pub(crate) fn status(painter: &mut Painter, theme: &Theme, rect: Rect, color: Color) {
    let look: StatusStyle = theme.style.status;
    if look.strip > 0.0 {
        block(painter, theme, rect);

        statusStrip(painter, theme, rect, color);
        return;
    }

    painter.framed(rect, theme.sizes.border, color.withAlpha(look.tint), color.withAlpha(look.edge));
}

// a coloured line over a darker one along the top inside the box lines
pub(crate) fn statusStrip(painter: &mut Painter, theme: &Theme, rect: Rect, color: Color) {
    let look: StatusStyle = theme.style.status;
    let scale: f32 = painter.scale();
    let border: f32 = grid::snapSize(theme.sizes.border, scale);
    let inner: Rect = painter.metrics(rect, 0.0).m_outer.inset(border * 2.0);
    let line: Rect = Rect::new(inner.x, inner.y, inner.w, grid::snapSize(look.strip, scale));
    painter.rect(line, color);
    painter.rect(line.translated(Vec2::new(0.0, line.h)), color.scaled(look.shade));
}

// container box with theme border
pub(crate) fn block(painter: &mut Painter, theme: &Theme, rect: Rect) {
    casing::casing(painter, theme, rect, theme.blockFill(), theme.blockEdge());
}

// a box over the page with the shade at its foot
pub(crate) fn floating(painter: &mut Painter, theme: &Theme, rect: Rect, fill: Color, edge: Color) {
    let border: f32 = theme.sizes.border;
    let metrics: BoxMetrics = painter.metrics(rect, border);

    painter.framed(rect, border, fill, edge);
    painter.footShade(&metrics, fill);
}

// a box over the page in its own colours or the given ones, returns the fill
pub(crate) fn floatBox(painter: &mut Painter, theme: &Theme, rect: Rect, [fill, edge]: [Slot; 2]) -> Color {
    let look: FloatStyle = theme.style.float;
    let fill: Color = theme.tinted(look.fill, fill);
    floating(painter, theme, rect, fill, theme.tinted(look.edge, edge));

    floatLine(painter, theme, rect);
    fill
}

pub(crate) fn floatLine(painter: &mut Painter, theme: &Theme, rect: Rect) {
    if let Some(line) = theme.style.float.line {
        innerLine(painter, theme, rect, line.color(&theme.palette));
    }
}

// the sheet behind menus and dropdowns
pub(crate) fn sheet(painter: &mut Painter, theme: &Theme, rect: Rect) {
    let look: PopupStyle = theme.style.popup;
    floating(painter, theme, rect, theme.tinted(look.fill, Slot::Window), theme.tinted(look.edge, Slot::Border));
}

// the box behind tooltips
pub(crate) fn tipBox(painter: &mut Painter, theme: &Theme, rect: Rect) {
    floatBox(painter, theme, rect, [Slot::Widget, Slot::WidgetPressed]);
}

// the box and title band of a dialog
pub(crate) fn dialogBox(painter: &mut Painter, theme: &Theme, rect: Rect) {
    let edge: Color = theme.palette.get(Slot::PopupBorder);

    floatBox(painter, theme, rect, [Slot::Window, Slot::PopupBorder]);

    let metrics: BoxMetrics = painter.metrics(rect, theme.sizes.border);
    let foot: f32 = painter.band(&metrics, theme.sizes.title_band, theme.palette.get(Slot::TitleBar));
    painter.bandRule(&metrics, foot, theme.sizes.bar, edge);

    // band covers it
    floatLine(painter, theme, rect);
}

// a title band in a square window
pub(crate) fn titleBand(painter: &mut Painter, theme: &Theme, band: Rect, rule: Color) {
    let below: Rect = Rect::new(band.x, band.y, band.w, band.h * 2.0);
    let metrics: BoxMetrics = painter.metrics(below, 0.0);
    bandIn(painter, theme, &metrics, band.h, rule);
}

// the band on top of a whole window, a strip where the style joins its tabs
pub(crate) fn headBand(painter: &mut Painter, theme: &Theme, band: Rect) {
    if theme.style.tabs.strip == RailMark::Join {
        shelf(painter, theme, band);
    } else {
        titleBand(painter, theme, band, theme.glow());
    }
}

// a title band with its rules and the shade below
pub(crate) fn bandIn(painter: &mut Painter, theme: &Theme, metrics: &BoxMetrics, height: f32, rule: Color) {
    let fill: Color = theme.bandFill();
    let foot: f32 = painter.band(metrics, height, fill);
    painter.bandRule(metrics, foot, theme.sizes.border, theme.palette.get(Slot::Border));
    painter.bandRule(metrics, foot, theme.sizes.bar, rule);
    painter.shade(metrics, foot, fill);
}

// the item's rect with text padding taken off both sides
pub(crate) fn padded(theme: &Theme, rect: Rect) -> Rect {
    let pad: f32 = theme.spacing.sm;
    Rect::new(rect.x + pad, rect.y, (rect.w - pad * 2.0).max(0.0), rect.h)
}
