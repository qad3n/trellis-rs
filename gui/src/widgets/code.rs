use super::field::follow;
use crate::context::{Id, Ui};
use crate::host::{Cursor, PointerButton};
use crate::input::Button;
use crate::paint::Painter;
use crate::response::{ItemState, Sense};
use crate::text::{EditResult, Face, FontSet, TextEdit, TextStyle};
use crate::theme::{Slot, Style, Theme};
use std::cell::RefMut;
use std::hash::Hash;
use std::ops::Range;
use std::time::Duration;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

const TAB: &str = "    ";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CodeFocus {
    // lets the keyboard go
    #[default]
    Free,
    // stays as the last frame left it
    Held,
    Take,
}

// caret and anchor of a line whose caller keeps them, byte offsets into its text
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CodeCaret {
    pub m_caret: usize,
    pub m_anchor: usize,
    pub m_focus: CodeFocus,
}

// type of a line, no size takes the one of the style and no ink the text colour
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CodeLook {
    pub m_style: TextStyle,
    pub m_size: Option<f32>,
    pub m_ink: Option<Color>,
}

impl Default for CodeLook {
    fn default() -> Self { Self { m_style: TextStyle::Mono, m_size: None, m_ink: None } }
}

impl CodeLook {
    fn font(self, theme: &Theme) -> (Face, f32) {
        (self.m_style.face(), self.m_size.unwrap_or_else(|| self.m_style.size(&theme.fonts)))
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct CodeState {
    m_scroll: f32,
    m_caret: usize,
    // when the caret last moved, it blinks from there
    m_since: f64,
    m_live: bool,
    // a double click took it all until the button lets go
    m_whole: bool,
}

// tabs as wide as the spaces they stand for
fn shown(text: &str) -> String { text.replace('\t', TAB) }

fn shownIndex(text: &str, index: usize) -> usize { index + text[..index].matches('\t').count() * (TAB.len() - 1) }

// the index nearest to one of the shown text
fn plainIndex(text: &str, at: usize) -> usize {
    let mut start: usize = 0;
    for (index, character) in text.char_indices() {
        let wide: usize = if character == '\t' {
            TAB.len()
        } else {
            character.len_utf8()
        };
        if at * 2 < start * 2 + wide {
            return index;
        }
        start += wide;
    }
    text.len()
}

impl Ui<'_> {
    // one bare line of code at a rect that edits the text while it has the keyboard, keys the caller took before are gone
    pub fn codeAt(
        &mut self,
        key: impl Hash,
        rect: Rect,
        text: &mut String,
        limit: Option<usize>,
        caret: &mut CodeCaret,
        look: CodeLook,
    ) -> ItemState {
        let id: Id = self.makeId(("code", key));
        let primary: Button = *self.events().button(PointerButton::Primary);
        let take: bool = caret.m_focus == CodeFocus::Take && self.interactive();
        // the click that opened the line lands on it
        let opened: bool = take && (primary.m_pressed || primary.m_released) && self.over(rect);
        if take {
            self.m_gui.m_focus.set(Some(id), false);
            // a press beside the line must not drop it again
            self.m_gui.m_pressTaken |= primary.m_pressed;

            if opened && primary.m_pressed {
                self.m_gui.m_active = Some(id);
            }
        } else if caret.m_focus == CodeFocus::Free && self.focused() == Some(id) {
            self.setFocus(None);
        }

        let mut state: ItemState = self.interact(id, rect, Sense::typing());

        self.m_gui.m_texts.insert(id);

        if state.m_hovered {
            self.setCursor(Cursor::Text);
        }

        let theme: Theme = *self.theme();
        let (face, size): (Face, f32) = look.font(&theme);
        let mut code: CodeState = *self.state::<CodeState>(id);
        let mut edit: TextEdit = TextEdit::new();
        edit.setLimit(limit);
        edit.place(caret.m_anchor, false);
        edit.place(caret.m_caret, true);
        edit.clamp(text);

        code.m_whole = state.m_doubleClicked || code.m_whole && state.m_pressed;
        if state.m_doubleClicked {
            edit.selectAll(text);
        }

        let pressed: bool = state.m_pressed || primary.m_pressed && self.active() == Some(id);
        let pointer: Option<Vec2> = self.events().pointer().filter(|_| (pressed || opened) && !code.m_whole);
        if let Some(pointer) = pointer {
            let at: usize = self.fonts().hit(face, size, &shown(text), pointer.x - rect.x + code.m_scroll);
            let select: bool = !opened && (!primary.m_pressed || self.events().mods().m_shift);
            edit.place(plainIndex(text, at), select);
        }

        if state.m_focused {
            let result: EditResult = edit.handle(text, &mut self.m_gui.m_input, &mut *self.m_clipboard);
            state.m_changed = result.m_changed;
            state.m_submitted = result.m_submitted;

            if result.m_cancelled {
                self.setFocus(None);

                state.m_focused = false;
            }
        }

        let now: f64 = self.time();
        if state.m_focused && !code.m_live || edit.cursor() != code.m_caret || state.m_changed {
            code.m_since = now;
        }
        code.m_live = state.m_focused;
        code.m_caret = edit.cursor();

        self.drawCode(rect, text, &edit, &state, &mut code, look);

        *self.state::<CodeState>(id) = code;

        caret.m_caret = edit.cursor();
        caret.m_anchor = edit.anchor();
        caret.m_focus = if self.focused() == Some(id) {
            CodeFocus::Held
        } else {
            CodeFocus::Free
        };
        state
    }

    fn drawCode(
        &mut self,
        rect: Rect,
        text: &str,
        edit: &TextEdit,
        state: &ItemState,
        code: &mut CodeState,
        look: CodeLook,
    ) {
        let theme: Theme = *self.theme();
        let skin: Style = theme.style;
        let (face, size): (Face, f32) = look.font(&theme);
        let accent: Color = theme.palette.get(Slot::Accent);
        let ink: Color = look.m_ink.unwrap_or(theme.palette.get(Slot::Text));
        let blink: f32 = skin.field.blink;
        let dark: bool = (self.time() - code.m_since) / f64::from(blink) % 2.0 >= 1.0;

        let mut line: String = shown(text);
        let mut cursor: usize = shownIndex(text, edit.cursor());
        let preedit: Option<&str> = edit.preedit().filter(|_| state.m_focused);
        if let Some(preedit) = preedit {
            line.insert_str(cursor, preedit);

            cursor += preedit.len();
        }

        self.flushItem();

        let gui: &mut crate::Gui = &mut *self.m_gui;
        let mut fonts: RefMut<'_, FontSet> = gui.m_fonts.borrow_mut();
        let painter: &mut Painter = &mut gui.m_painter;
        let tall: f32 = fonts.lineHeight(face, size);
        let x: f32 = fonts.caret(face, size, &line, cursor);
        code.m_scroll = if state.m_focused {
            follow(code.m_scroll, x, 0.0, (rect.w - skin.field.caret).max(0.0), fonts.measure(face, size, &line).x)
        } else {
            0.0
        };

        let start: Vec2 = Vec2::new(rect.x - code.m_scroll, rect.y + (rect.h - tall) * 0.5);
        painter.pushClip(rect);

        let selection: Option<Range<usize>> = edit.selection().filter(|_| state.m_focused && preedit.is_none());
        if let Some(range) = selection {
            let left: f32 = fonts.caret(face, size, &line, shownIndex(text, range.start));
            let right: f32 = fonts.caret(face, size, &line, shownIndex(text, range.end));
            painter.rect(Rect::new(start.x + left, start.y, right - left, tall), accent.faded(skin.field.selection));
        }

        painter.text(start, face, size, &line, ink);

        let bar: Rect = Rect::new(start.x + x, start.y, skin.field.caret, tall);
        if state.m_focused && !dark {
            painter.stroke(bar, accent);
        }
        painter.popClip();

        drop(fonts);

        if state.m_focused {
            self.ime(bar);

            self.repaintAfter(Duration::from_secs_f32(blink));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabsKeepTheirPlaceInTheText() {
        let text: &str = "\té\tx";
        assert_eq!(shown(text), "    é    x");

        for index in [0, 1, 3, 4, 5] {
            assert_eq!(plainIndex(text, shownIndex(text, index)), index);
        }

        assert_eq!((plainIndex(text, 1), plainIndex(text, 3)), (0, 1));
    }
}
