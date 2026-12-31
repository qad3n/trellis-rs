use super::Item;
use crate::context::{Id, Ui};
use crate::host::{Cursor, PointerButton};
use crate::input::{Button, Key, Shortcut};
use crate::motion::Part;
use crate::paint::{BoxMetrics, Painter, grid};
use crate::response::{ItemState, Sense};
use crate::text::{CharFilter, EditResult, Face, FontSet, Layout, Move, TextEdit, TextStyle, mask};
use crate::theme::{Control, Paint, Slot, Style, Theme};
use std::borrow::Cow;
use std::cell::RefMut;
use std::ops::Range;
use std::time::Duration;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// caret at line end of styles that ask for one
const TAIL: &str = "_";

// caret, selection and scroll of one field kept by id
#[derive(Clone, Debug, Default)]
pub(crate) struct FieldState {
    pub(crate) m_edit: TextEdit,
    m_scroll: Vec2,
    // byte offsets into the painted text
    m_caret: usize,
    m_selection: Option<Range<usize>>,
    // when the caret last moved, it blinks from there
    m_since: f64,
    // held the keyboard last frame
    m_live: bool,
    // a double click took it all until the button lets go
    m_whole: bool,
}

// what text a field takes and how many lines it shows
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Spec {
    pub(crate) m_lines: usize,
    pub(crate) m_filter: CharFilter,
    pub(crate) m_style: TextStyle,
    m_secret: bool,
    // enter and escape also reach the dialog or popup around it
    m_shared: bool,
}

impl Spec {
    pub(crate) const fn line(filter: CharFilter) -> Self {
        Self { m_lines: 1, m_filter: filter, m_style: TextStyle::Compact, m_secret: false, m_shared: true }
    }

    // a field that opens in place and keeps its keys
    pub(crate) const fn inner(filter: CharFilter) -> Self { Self { m_shared: false, ..Self::line(filter) } }

    pub(crate) const fn secret() -> Self { Self { m_secret: true, ..Self::line(CharFilter::Any) } }

    pub(crate) const fn area(lines: usize) -> Self {
        Self { m_lines: lines, m_filter: CharFilter::Any, m_style: TextStyle::Compact, m_secret: false, m_shared: true }
    }

    fn multiline(&self) -> bool { self.m_lines > 1 }

    // the text as painted
    fn view<'t>(&self, text: &'t str) -> Cow<'t, str> {
        if self.m_secret {
            Cow::Owned(mask::hide(text))
        } else {
            Cow::Borrowed(text)
        }
    }

    fn viewIndex(&self, text: &str, index: usize) -> usize {
        if self.m_secret {
            mask::masked(text, index)
        } else {
            index
        }
    }

    fn textIndex(&self, text: &str, index: usize) -> usize {
        if self.m_secret {
            mask::plain(text, index)
        } else {
            index
        }
    }
}

// what a queued field paints
#[derive(Clone, Debug)]
pub(crate) struct Field {
    pub(crate) m_text: String,
    pub(crate) m_hint: String,
    m_spec: Spec,
}

impl Field {
    pub(crate) fn new(text: &str, hint: &str, spec: Spec) -> Self {
        Self { m_text: spec.view(text).into_owned(), m_hint: hint.to_string(), m_spec: spec }
    }
}

#[derive(Clone, Copy, Debug)]
struct Shape {
    m_face: Face,
    m_size: f32,
    m_width: f32,
}

impl Shape {
    fn new(theme: &Theme, rect: Rect, spec: Spec) -> Self {
        let width: f32 = if spec.multiline() {
            (rect.w - theme.spacing.snug * 2.0).max(0.0)
        } else {
            f32::INFINITY
        };
        Self { m_face: spec.m_style.face(), m_size: spec.m_style.size(&theme.fonts), m_width: width }
    }

    fn layout(&self, fonts: &mut FontSet, text: &str) -> Layout {
        Layout::new(text, self.m_width, |run| fonts.measure(self.m_face, self.m_size, run).x)
    }

    fn x(&self, fonts: &mut FontSet, text: &str, start: usize, index: usize) -> f32 {
        fonts.caret(self.m_face, self.m_size, &text[start..], index - start)
    }

    // the caret index on a row nearest to an x
    fn hit(&self, fonts: &mut FontSet, text: &str, layout: &Layout, row: usize, x: f32) -> usize {
        let line: Range<usize> = layout.reach(text, row);
        line.start + fonts.hit(self.m_face, self.m_size, &text[line.clone()], x)
    }

    fn resolve(&self, fonts: &mut FontSet, text: &str, index: usize, motion: Move) -> usize {
        let layout: Layout = self.layout(fonts, text);
        let row: usize = layout.row(index);
        let line: Range<usize> = layout.reach(text, row);
        let next: usize = match motion {
            Move::Home => return line.start,
            Move::End => return line.end,
            Move::Up if row == 0 => return 0,
            Move::Down if row + 1 == layout.len() => return text.len(),
            Move::Up => row - 1,
            Move::Down => row + 1,
            _ => return motion.target(text, index),
        };
        let x: f32 = self.x(fonts, text, line.start, index);
        self.hit(fonts, text, &layout, next, x)
    }
}

// where the first line of text starts inside a field
fn origin(theme: &Theme, rect: Rect, line: f32, spec: Spec) -> Vec2 {
    let skin: Style = theme.style;
    let x: f32 = rect.x + theme.spacing.snug;
    if spec.multiline() {
        return Vec2::new(x, rect.y + skin.field.inset);
    }

    Vec2::new(x, rect.y + (rect.h - line) * 0.5)
}

// the height a field needs to show its lines
pub(crate) fn height(ui: &mut Ui<'_>, spec: Spec) -> f32 {
    let theme: Theme = *ui.theme();
    if !spec.multiline() {
        return theme.sizes.entry;
    }

    theme.sizes.entry * spec.m_lines as f32
}

// runs one text field at a rect and edits the string while it has keyboard focus
pub(crate) fn edit(ui: &mut Ui<'_>, id: Id, rect: Rect, text: &mut String, spec: Spec) -> (ItemState, EditResult) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let mut state: ItemState = ui.interact(id, rect, Sense::typing());

    ui.m_gui.m_texts.insert(id);

    let mut result: EditResult = EditResult::default();
    if state.m_hovered {
        ui.setCursor(Cursor::Text);
    }

    if !state.m_enabled {
        return (state, result);
    }

    let shape: Shape = Shape::new(&theme, rect, spec);
    let line: f32 = ui.fonts().lineHeight(shape.m_face, shape.m_size);
    let start: Vec2 = origin(&theme, rect, line, spec);
    let primary: Button = *ui.events().button(PointerButton::Primary);
    let secondary: bool = ui.events().button(PointerButton::Secondary).m_pressed;
    let cleared: bool = state.m_hovered && secondary && !spec.multiline() && !text.is_empty();
    let shift: bool = ui.events().mods().m_shift;
    let pointer: Option<Vec2> = ui.events().pointer().filter(|_| state.m_pressed);

    let gui: &mut crate::Gui = &mut *ui.m_gui;
    let mut fonts: RefMut<'_, FontSet> = gui.m_fonts.borrow_mut();
    let field: &mut FieldState = gui.m_storage.get::<FieldState>(id);
    field.m_edit.setMultiline(spec.multiline());
    field.m_edit.setFilter(spec.m_filter);
    field.m_edit.setSecret(spec.m_secret);
    field.m_edit.clamp(text);

    // right click empties a single line
    if cleared {
        field.m_edit.selectAll(text);
        field.m_edit.erase(text, false, false);

        field.m_since = gui.m_time;
        state.m_changed = true;
    }

    let gained: bool = state.m_focused && !field.m_live;

    field.m_live = state.m_focused;

    if gained {
        field.m_edit.selectAll(text);

        field.m_since = gui.m_time;
        if !spec.multiline() {
            field.m_scroll = Vec2::ZERO;
        }
    }

    field.m_whole = state.m_doubleClicked || (field.m_whole && state.m_pressed);
    if state.m_doubleClicked {
        field.m_edit.selectAll(text);

        field.m_since = gui.m_time;
    }

    if let Some(pointer) = pointer.filter(|_| !field.m_whole) {
        let view: Cow<'_, str> = spec.view(text);
        let layout: Layout = shape.layout(&mut fonts, &view);
        let local: Vec2 = pointer - start + field.m_scroll;
        let row: usize = (local.y / line).floor().max(0.0) as usize;
        let index: usize = spec.textIndex(text, shape.hit(&mut fonts, &view, &layout, row, local.x));

        field.m_edit.place(index, !primary.m_pressed || shift);

        if primary.m_pressed {
            field.m_since = gui.m_time;
        }
    }

    if !state.m_focused {
        return (state, result);
    }

    let shared: bool = spec.m_shared && gui.m_focus.trapped();
    let (enter, escape): (Shortcut, Shortcut) = (Shortcut::plain(Key::Enter), Shortcut::plain(Key::Escape));
    let entered: bool = shared && !spec.multiline() && gui.m_input.take(enter);
    let escaped: bool = shared && gui.m_input.take(escape);
    let waiting: usize = gui.m_input.keys().len();
    result = field.m_edit.handleWith(text, &mut gui.m_input, &mut *ui.m_clipboard, &mut |text, index, motion| {
        shape.resolve(&mut fonts, text, index, motion)
    });
    if result.m_changed || gui.m_input.keys().len() != waiting {
        field.m_since = gui.m_time;
    }

    if entered {
        gui.m_input.give(enter);

        result.m_submitted = true;
    }

    if escaped {
        gui.m_input.give(escape);
    }

    let cursor: usize = spec.viewIndex(text, field.m_edit.cursor());
    field.m_caret = cursor;
    field.m_selection =
        field.m_edit.selection().map(|range| spec.viewIndex(text, range.start)..spec.viewIndex(text, range.end));
    state.m_changed |= result.m_changed;
    state.m_submitted = result.m_submitted;

    let view: Cow<'_, str> = spec.view(text);
    let layout: Layout = shape.layout(&mut fonts, &view);
    let row: usize = layout.row(cursor);
    let x: f32 = shape.x(&mut fonts, &view, layout.reach(&view, row).start, cursor);
    let y: f32 = row as f32 * line;
    let room: Vec2 = Vec2::new(rect.w - theme.spacing.snug * 2.0, rect.h - skin.field.inset * 2.0).max(Vec2::ZERO);
    field.m_scroll = if spec.multiline() {
        Vec2::new(0.0, follow(field.m_scroll.y, y, line, room.y, layout.len() as f32 * line))
    } else {
        let tail: f32 = tail(&theme, &mut fonts, spec);
        let wide: f32 = fonts.measure(shape.m_face, shape.m_size, &view).x + tail;
        Vec2::new(follow(field.m_scroll.x, x, tail, room.x, wide), 0.0)
    };

    let caret: Rect = Rect::new(start.x + x - field.m_scroll.x, start.y + y - field.m_scroll.y, skin.field.caret, line);

    drop(fonts);

    if result.m_cancelled {
        ui.setFocus(None);
    }
    ui.ime(caret);
    (state, result)
}

// top and height of the caret in a one line field, clear of the accent rule
fn clearBand(rect: Rect, inset: f32, rule: f32) -> (f32, f32) {
    let inset: f32 = inset.max(rule);
    (rect.y + inset, (rect.h - inset * 2.0).max(0.0))
}

// the nearest scroll that shows the span
pub(super) fn follow(scroll: f32, at: f32, extent: f32, view: f32, content: f32) -> f32 {
    let scroll: f32 = scroll.clamp(0.0, (content - view).max(0.0));
    let shown: f32 = scroll.max(at + extent - view);
    shown.min(at)
}

// room of the underscore after a line of text
fn tail(theme: &Theme, fonts: &mut FontSet, spec: Spec) -> f32 {
    if theme.style.field.tail && !spec.multiline() {
        fonts.measure(spec.m_style.face(), spec.m_style.size(&theme.fonts), TAIL).x
    } else {
        0.0
    }
}

// box of a field without its text
pub(super) fn casing(painter: &mut Painter, theme: &Theme, rect: Rect, typing: bool) {
    plate(painter, theme, rect, &theme.chrome(Control::Field).paint(0.0, typing));

    footRule(painter, theme, rect, f32::from(u8::from(typing)));
}

fn plate(painter: &mut Painter, theme: &Theme, rect: Rect, body: &Paint) {
    super::body(painter, theme, rect, body);

    if let Some(well) = theme.style.field.well {
        let line: f32 = grid::snapSize(theme.sizes.border, painter.scale());
        super::innerLine(painter, theme, rect.inset(line), well.color(&theme.palette));
    }
}

// the accent rule opens from the middle
fn footRule(painter: &mut Painter, theme: &Theme, rect: Rect, lit: f32) {
    let metrics: BoxMetrics = painter.metrics(rect, theme.sizes.border);
    let inner: Rect = metrics.inner();
    let width: f32 = inner.w * lit;
    let line: f32 = theme.style.field.rule.unwrap_or(theme.sizes.bar);
    if line > 0.0 {
        painter.stroke(
            Rect::new(inner.center().x - width * 0.5, inner.bottom() - line, width, line),
            theme.palette.get(Slot::Accent),
        );
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, field: &Field) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let spec: Spec = field.m_spec;
    let shape: Shape = Shape::new(&theme, rect, spec);
    let line: f32 = ui.fonts().lineHeight(shape.m_face, shape.m_size);
    let start: Vec2 = origin(&theme, rect, line, spec);
    let saved: FieldState = ui.m_gui.m_storage.peek::<FieldState>(state.m_id).cloned().unwrap_or_default();
    let focused: bool = state.m_focused;

    let hover: f32 = if state.m_hovered && state.m_enabled {
        1.0
    } else {
        0.0
    };
    let body: Paint = theme.chrome(Control::Field).paint(hover, focused);
    let lit: f32 = ui.lightOf(Part::Hover, state.m_id.with(super::lights::FOCUS), focused);
    let mut shown: String = field.m_text.clone();
    let mut caret: usize = saved.m_caret.min(shown.len());
    let preedit: Option<&str> = saved.m_edit.preedit().filter(|_| focused);
    if let Some(preedit) = preedit {
        shown.insert_str(caret, preedit);

        caret += preedit.len();
    }

    let now: f64 = ui.time();
    let scroll: Vec2 = if focused || spec.multiline() {
        saved.m_scroll
    } else {
        Vec2::ZERO
    };

    ui.flushItem();

    let gui: &mut crate::Gui = &mut *ui.m_gui;
    let mut fonts: RefMut<'_, FontSet> = gui.m_fonts.borrow_mut();
    let painter: &mut Painter = &mut gui.m_painter;
    let layout: Layout = shape.layout(&mut fonts, &shown);
    let accent: Color = theme.palette.get(Slot::Accent);
    let ink: Color = body.ink(theme.palette.get(Slot::Text));
    let top = |row: usize| start.y + row as f32 * line - scroll.y;
    let rule: f32 = theme.sizes.border + theme.sizes.bar;
    let band = |row: usize| {
        if spec.multiline() {
            (top(row), line.min(rect.bottom() - rule - theme.sizes.border - top(row)).max(0.0))
        } else {
            clearBand(rect, skin.field.inset, rule + theme.sizes.border)
        }
    };

    plate(painter, &theme, rect, &body);

    // text at rest stops at the padding
    let clip: Rect = if focused || spec.multiline() {
        rect
    } else {
        Rect::new(start.x, rect.y, (rect.w - theme.spacing.snug * 2.0).max(0.0), rect.h)
    };
    painter.pushClip(clip);

    if let Some(range) = saved.m_selection.as_ref().filter(|_| focused && preedit.is_none()) {
        for (row, content) in layout.ranges().enumerate() {
            let from: usize = range.start.clamp(content.start, content.end);
            let to: usize = range.end.clamp(content.start, content.end);
            if from == to {
                continue;
            }

            let left: f32 = shape.x(&mut fonts, &shown, content.start, from);
            let right: f32 = shape.x(&mut fonts, &shown, content.start, to);
            let (y, tall): (f32, f32) = band(row);
            painter
                .rect(Rect::new(start.x + left - scroll.x, y, right - left, tall), accent.faded(skin.field.selection));
        }
    }

    let tailed: bool = skin.field.tail && !spec.multiline();
    // hint alone in empty field at rest
    if shown.is_empty() && !(tailed && focused) {
        let quiet: Color = theme.chrome(Control::Field).m_normal.ink(theme.palette.get(Slot::Text));
        painter.text(start, shape.m_face, shape.m_size, &field.m_hint, quiet.faded(theme.hintAlpha()));
    }

    let first: usize = (scroll.y / line).floor().max(0.0) as usize;
    let last: usize = ((scroll.y + rect.h - skin.field.inset * 2.0) / line).ceil().max(0.0) as usize;
    for (row, content) in layout.ranges().enumerate().take(last + 1).skip(first) {
        let at: Vec2 = Vec2::new(start.x - scroll.x, top(row));
        painter.text(at, shape.m_face, shape.m_size, &shown[content], ink);
    }

    if tailed && (focused || !shown.is_empty() || field.m_hint.is_empty()) {
        let x: f32 = shape.x(&mut fonts, &shown, 0, shown.len());
        painter.text(Vec2::new(start.x + x - scroll.x, start.y), shape.m_face, shape.m_size, TAIL, ink);
    }

    let blinks: bool = focused && !(tailed && caret == shown.len());
    let dark: bool = (now - saved.m_since) / f64::from(skin.field.blink) % 2.0 >= 1.0;
    if blinks && !dark {
        let row: usize = layout.row(caret);
        let x: f32 = shape.x(&mut fonts, &shown, layout.reach(&shown, row).start, caret);
        let (y, tall): (f32, f32) = band(row);
        painter.stroke(Rect::new(start.x + x - scroll.x, y, skin.field.caret, tall), accent);
    }
    painter.popClip();

    footRule(painter, &theme, rect, lit);

    drop(fonts);

    if blinks {
        ui.repaintAfter(Duration::from_secs_f32(skin.field.blink));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theCaretEndsAboveTheAccentRule() {
        let (rect, bar): (Rect, f32) = (Rect::new(0.0, 10.0, 80.0, 26.0), 2.0);
        let (top, tall): (f32, f32) = clearBand(rect, 3.0, bar + 2.0);
        assert!(top + tall < rect.bottom() - bar - 1.0);

        assert_eq!(top - rect.y, rect.bottom() - top - tall);
    }

    #[test]
    fn scrollFollowsTheCaretAndStaysInsideTheContent() {
        assert_eq!(follow(0.0, 5.0, 0.0, 10.0, 40.0), 0.0);
        assert_eq!(follow(0.0, 15.0, 0.0, 10.0, 40.0), 5.0);
        assert_eq!(follow(8.0, 2.0, 0.0, 10.0, 40.0), 2.0);
        assert_eq!(follow(0.0, 9.0, 2.0, 10.0, 40.0), 1.0);
        assert_eq!(follow(30.0, 12.0, 0.0, 10.0, 12.0), 2.0);
    }
}
