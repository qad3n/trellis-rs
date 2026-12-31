use super::popup::{self, Side};
use crate::context::{Exit, Hold, Id, OpenLayer, OpenSheet, Ui};
use crate::host::{KeyInput, Modifiers, PointerButton};
use crate::input::{Key, Shortcut};
use crate::motion::Part;
use crate::paint::{Layer, Tape};
use crate::response::{ItemState, Response, Sense};
use crate::theme::{Style, Theme};
use crate::widgets::Look;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, spring};

const PRESSES: [PointerButton; 3] = [PointerButton::Primary, PointerButton::Secondary, PointerButton::Middle];

// a popup whose rows the host places itself
#[derive(Debug)]
#[must_use]
pub struct OpenPopup {
    m_id: Id,
    m_anchor: Rect,
    m_rect: Rect,
    m_layer: OpenLayer,
    m_depth: u32,
    m_exit: Exit,
    m_tape: Tape,
    m_sheet: OpenSheet,
    m_ground: Option<Color>,
}

impl OpenPopup {
    pub fn rect(&self) -> Rect { self.m_rect }
}

// one id for a key anywhere in the interface
fn named(key: &str) -> Id { Id::ROOT.with(("popup", key)) }

impl<'f> Ui<'f> {
    pub fn popupOpened(&mut self, key: &str) -> bool { popup::opened(self, named(key)) }

    pub fn setPopup(&mut self, key: &str, open: bool) { popup::set(self, named(key), open); }

    // a dropdown box that opens and shuts the popup of a key
    pub fn popupBox(&mut self, key: &str, text: &str) -> Response<'_, 'f> {
        let theme: Theme = *self.theme();
        let id: Id = self.makeId("popup box");
        let rect: Rect = self.short(|ui| ui.place(Vec2::new(theme.sizes.field, theme.sizes.entry)));
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        let open: bool = self.popupOpened(key) != state.m_clicked;
        self.setPopup(key, open);
        self.add(state, Look::Dropdown { text: text.to_string(), open })
    }

    // none while the popup of the key is shut
    pub fn beginPopup(&mut self, key: &str, anchor: Rect, size: Vec2) -> Option<OpenPopup> {
        let id: Id = named(key);
        if !popup::opened(self, id) {
            return None;
        }

        let theme: Theme = *self.theme();
        let skin: Style = theme.style;
        let screen: Rect = self.screen();
        let rect: Rect = popup::place(anchor, size.min(screen.size()), screen, Side::Below, &skin);

        self.m_gui.m_popupRects.push(rect);

        let ground: Option<Color> = self.ground(skin.popup.fill.map(|tint| tint.color(&theme.palette)));

        self.m_popups.m_stack.push(id);

        let above: Layer = self.m_gui.m_painter.layer().max(Layer::Popups);
        let layer: OpenLayer = self.beginLayer(above);
        let depth: u32 = self.m_gui.m_painter.depth() + 1;
        let previous: u32 = self.m_gui.m_painter.setDepth(depth);

        self.holdFocus(id, Hold::Rows);

        self.m_gui.m_painter.pushOpenClip(screen);

        let exit: Exit = self.exit(Part::Popups, Exit::Frame(spring::extent(rect.w, rect.h)));
        let tape: Tape = self.beginSurface(id, exit);
        let up: bool = rect.y < anchor.bottom();
        let sheet: OpenSheet = self.beginSheet(Part::Popups, id, rect, Some(up));

        super::sheet(self.painter(), &theme, rect);

        self.painter().pushClip(rect);

        Some(OpenPopup {
            m_id: id,
            m_anchor: anchor,
            m_rect: rect,
            m_layer: layer,
            m_depth: previous,
            m_exit: exit,
            m_tape: tape,
            m_sheet: sheet,
            m_ground: ground,
        })
    }

    // shuts it on escape or a press outside every popup
    pub fn endPopup(&mut self, open: OpenPopup) {
        self.painter().popClip();

        self.endSheet(open.m_sheet);

        self.endSurface(open.m_id, open.m_exit, open.m_tape);

        self.block(open.m_rect);

        self.m_gui.m_painter.popClip();

        self.m_gui.m_painter.setDepth(open.m_depth);

        self.endLayer(open.m_layer);

        self.m_popups.m_stack.pop();

        self.ground(open.m_ground);

        let pressed: bool = PRESSES.into_iter().any(|button| self.events().button(button).m_pressed);
        let outside: bool = pressed && !popup::holds(self, open.m_anchor);
        if self.eventsMut().take(Shortcut::plain(Key::Escape)) || outside {
            popup::set(self, open.m_id, false);

            self.repaint();
        }
    }

    // a dialog or popup above keeps the keyboard from what is drawn here
    fn covered(&self) -> bool { self.m_gui.m_focus.covers(self.m_gui.m_painter.plane()) }

    // a key press nobody else took, none under a dialog or popup, or while text is typed unless asked for
    pub fn takeKey(&mut self, key: &KeyInput, mods: Modifiers, typing: bool) -> bool {
        (typing || !self.typing())
            && !self.covered()
            && Shortcut::of(key, mods).is_some_and(|shortcut| self.eventsMut().take(shortcut))
    }

    // text typed this frame with no field to go to
    pub fn takeText(&mut self) -> Option<String> {
        if self.typing() || self.covered() {
            return None;
        }

        Some(self.eventsMut().takeText()).filter(|text| !text.is_empty())
    }
}
