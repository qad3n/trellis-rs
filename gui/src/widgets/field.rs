use super::Item;
use crate::context::{Id, Ui};
use crate::host::{Cursor, PointerButton};
use crate::input::Button;
use crate::paint::Painter;
use crate::response::{ItemState, Sense};
use crate::text::{CharFilter, EditResult, Face, TextEdit, TextStyle, mask};
use crate::theme::{Control, Paint, Slot, Theme};
use std::borrow::Cow;
use std::ops::Range;
use std::time::Duration;
use trellis_core::Vec2;
use trellis_core::math::Rect;

mod inset {
    pub const Y: f32 = 3.0;
}

// seconds the caret stays lit then dark
const BLINK: f64 = 0.53;
const CARET: f32 = 1.0;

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
}

// what text a field takes and how many lines it shows
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Spec {
    pub(crate) m_lines: usize,
    pub(crate) m_filter: CharFilter,
    pub(crate) m_style: TextStyle,
    m_secret: bool,
}

impl Spec {
    pub(crate) const fn line(filter: CharFilter) -> Self {
        Self { m_lines: 1, m_filter: filter, m_style: TextStyle::Compact, m_secret: false }
    }

    pub(crate) const fn secret() -> Self { Self { m_secret: true, ..Self::line(CharFilter::Any) } }

    pub(crate) const fn area(lines: usize) -> Self {
        Self { m_lines: lines, m_filter: CharFilter::Any, m_style: TextStyle::Compact, m_secret: false }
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

// where the first line of text starts inside a field
fn origin(theme: &Theme, rect: Rect, line: f32, spec: Spec) -> Vec2 {
    let x: f32 = rect.x + theme.spacing.snug;
    if spec.multiline() {
        return Vec2::new(x, rect.y + inset::Y);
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

// byte start and text of each line
fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut start: usize = 0;
    text.split('\n').map(move |line| {
        let at: usize = start;

        start += line.len() + 1;
        (at, line)
    })
}

// the line holding a byte index and that line's start
fn lineOf(text: &str, index: usize) -> (usize, usize, &str) {
    let mut found: (usize, usize, &str) = (0, 0, text);
    for (row, (start, line)) in lines(text).enumerate() {
        if start > index {
            break;
        }
        found = (row, start, line);
    }
    found
}

// the byte index nearest to a point given relative to the first line's origin
fn indexAt(ui: &mut Ui<'_>, text: &str, spec: Spec, local: Vec2) -> usize {
    let size: f32 = spec.m_style.size(&ui.theme().fonts);
    let face: Face = spec.m_style.face();
    let line: f32 = ui.fonts().lineHeight(face, size);
    let row: usize = (local.y / line).floor().max(0.0) as usize;
    let view: Cow<'_, str> = spec.view(text);
    let (start, content): (usize, &str) = lines(&view).take(row + 1).last().unwrap_or((0, &view));
    spec.textIndex(text, start + ui.fonts().hit(face, size, content, local.x))
}

// runs one text field at a rect and edits the string while it has keyboard focus
pub(crate) fn edit(ui: &mut Ui<'_>, id: Id, rect: Rect, text: &mut String, spec: Spec) -> (ItemState, EditResult) {
    let theme: Theme = *ui.theme();
    let mut state: ItemState = ui.interact(id, rect, Sense::drag().focusable());

    ui.m_gui.m_texts.insert(id);

    let mut result: EditResult = EditResult::default();
    if state.m_hovered {
        ui.setCursor(Cursor::Text);
    }

    if !state.m_enabled {
        return (state, result);
    }

    let size: f32 = spec.m_style.size(&theme.fonts);
    let face: Face = spec.m_style.face();
    let line: f32 = ui.fonts().lineHeight(face, size);
    let start: Vec2 = origin(&theme, rect, line, spec);
    let scroll: Vec2 = ui.state::<FieldState>(id).m_scroll;

    let primary: Button = *ui.events().button(PointerButton::Primary);
    let pointer: Option<Vec2> = ui.events().pointer();
    if let Some(pointer) = pointer
        && state.m_pressed
    {
        let index: usize = indexAt(ui, text, spec, pointer - start + scroll);
        let extend: bool = if primary.m_pressed {
            ui.events().mods().m_shift
        } else {
            true
        };
        let field: &mut FieldState = ui.state::<FieldState>(id);
        field.m_edit.place(index, extend);
        if state.m_doubleClicked {
            field.m_edit.selectAll(text);
        }
    }

    if !state.m_focused {
        return (state, result);
    }

    let gui: &mut crate::Gui = &mut *ui.m_gui;
    let field: &mut FieldState = gui.m_storage.get::<FieldState>(id);
    field.m_edit.setMultiline(spec.multiline());
    field.m_edit.setFilter(spec.m_filter);
    field.m_edit.setSecret(spec.m_secret);
    field.m_edit.clamp(text);

    result = field.m_edit.handle(text, &mut gui.m_input, &mut *ui.m_clipboard);

    let cursor: usize = spec.viewIndex(text, field.m_edit.cursor());
    if field.m_caret != cursor || result.m_changed {
        field.m_since = gui.m_time;
    }
    field.m_caret = cursor;
    field.m_selection =
        field.m_edit.selection().map(|range| spec.viewIndex(text, range.start)..spec.viewIndex(text, range.end));
    state.m_changed = result.m_changed;
    state.m_submitted = result.m_submitted;

    if result.m_cancelled {
        ui.setFocus(None);
    }

    let view: Cow<'_, str> = spec.view(text);
    let (row, lineStart, content): (usize, usize, &str) = lineOf(&view, cursor);
    let x: f32 = ui.fonts().caret(face, size, content, cursor - lineStart);
    let y: f32 = row as f32 * line;
    let room: Vec2 = Vec2::new(rect.w - theme.spacing.snug * 2.0, rect.h - (start.y - rect.y) * 2.0);
    let scroll: Vec2 = Vec2::new(follow(scroll.x, x, 0.0, room.x), follow(scroll.y, y, line, room.y));
    ui.state::<FieldState>(id).m_scroll = scroll;

    let caret: Rect = Rect::new(start.x + x - scroll.x, start.y + y - scroll.y, theme.sizes.border, line);
    ui.ime(caret);
    (state, result)
}

// a scroll offset moved just enough to keep the span from at to at plus extent in a view
fn follow(scroll: f32, at: f32, extent: f32, view: f32) -> f32 {
    if at < scroll {
        return at;
    }

    if at + extent > scroll + view {
        return (at + extent - view).max(0.0);
    }
    scroll
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, field: &Field) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let spec: Spec = field.m_spec;
    let size: f32 = spec.m_style.size(&theme.fonts);
    let face: Face = spec.m_style.face();
    let line: f32 = ui.fonts().lineHeight(face, size);
    let start: Vec2 = origin(&theme, rect, line, spec);
    let saved: FieldState = ui.m_gui.m_storage.peek::<FieldState>(state.m_id).cloned().unwrap_or_default();
    let focused: bool = state.m_focused;

    let hover: f32 = if state.m_hovered && state.m_enabled {
        1.0
    } else {
        0.0
    };
    let body: Paint = theme.chrome(Control::Field).paint(hover, focused);
    let lit: f32 = ui.light(state.m_id.with(super::lights::FOCUS), focused);
    let mut shown: String = field.m_text.clone();
    let mut caret: usize = saved.m_caret;
    let preedit: Option<String> = saved.m_edit.preedit().filter(|_| focused).map(str::to_string);
    if let Some(preedit) = &preedit {
        shown.insert_str(caret.min(shown.len()), preedit);

        caret += preedit.len();
    }

    let mut selections: Vec<Rect> = Vec::new();
    if let Some(range) = saved.m_selection.clone().filter(|_| focused && preedit.is_none()) {
        for (row, (lineStart, content)) in lines(&shown).enumerate() {
            let lineEnd: usize = lineStart + content.len();
            let from: usize = range.start.clamp(lineStart, lineEnd) - lineStart;
            let to: usize = range.end.clamp(lineStart, lineEnd) - lineStart;
            if from == to {
                continue;
            }

            let left: f32 = ui.fonts().caret(face, size, content, from);
            let right: f32 = ui.fonts().caret(face, size, content, to);
            let top: f32 = start.y + row as f32 * line - saved.m_scroll.y;
            selections.push(Rect::new(start.x + left - saved.m_scroll.x, top, right - left, line));
        }
    }

    let (row, lineStart, content): (usize, usize, &str) = lineOf(&shown, caret.min(shown.len()));
    let caretX: f32 = ui.fonts().caret(face, size, content, caret.min(shown.len()) - lineStart);

    let now: f64 = ui.time();
    let painter: &mut Painter = ui.painter();
    super::frame(painter, &theme, rect, body.m_fill, body.m_border);

    painter.pushClip(rect.inset(theme.sizes.border));
    for selection in selections {
        painter.rect(selection, theme.palette.get(Slot::Selection));
    }

    let empty: bool = shown.is_empty();
    if empty {
        painter.text(start, face, size, &field.m_hint, theme.palette.get(Slot::Text).faded(theme.hintAlpha()));
    }

    for (index, (_, content)) in lines(&shown).enumerate().filter(|_| !empty) {
        let at: Vec2 = start + Vec2::new(-saved.m_scroll.x, index as f32 * line - saved.m_scroll.y);
        painter.text(at, face, size, content, theme.palette.get(Slot::Text));
    }

    let dark: bool = (now - saved.m_since) / BLINK % 2.0 >= 1.0;
    if focused && !dark {
        let x: f32 = start.x + caretX - saved.m_scroll.x;
        let y: f32 = start.y + row as f32 * line - saved.m_scroll.y;
        let (top, tall): (f32, f32) = if spec.multiline() {
            (y, line)
        } else {
            (rect.y + inset::Y, rect.h - inset::Y * 2.0)
        };
        painter.stroke(Rect::new(x, top, CARET, tall), theme.palette.get(Slot::Accent));
    }
    painter.popClip();

    // the accent rule opens from the middle
    let room: f32 = rect.w - theme.sizes.border * 2.0;
    let rule: f32 = room * lit;
    let foot: f32 = rect.bottom() - theme.sizes.border - theme.sizes.bar;
    painter
        .stroke(Rect::new(rect.center().x - rule * 0.5, foot, rule, theme.sizes.bar), theme.palette.get(Slot::Accent));
    if focused {
        ui.repaintAfter(Duration::from_secs_f64(BLINK));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linesKeepTheirByteStarts() {
        let found: Vec<(usize, &str)> = lines("ab\n\ncd").collect();
        assert_eq!(found, vec![(0, "ab"), (3, ""), (4, "cd")]);
        assert_eq!(lineOf("ab\n\ncd", 5), (2, 4, "cd"));
        assert_eq!(lineOf("ab\ncd", 2), (0, 0, "ab"));
    }

    #[test]
    fn scrollFollowsTheCaretOnlyWhenItLeavesTheView() {
        assert_eq!(follow(0.0, 5.0, 0.0, 10.0), 0.0);
        assert_eq!(follow(0.0, 15.0, 0.0, 10.0), 5.0);
        assert_eq!(follow(8.0, 2.0, 0.0, 10.0), 2.0);
        assert_eq!(follow(0.0, 9.0, 2.0, 10.0), 1.0);
    }
}
