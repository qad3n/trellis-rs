use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::widgets::{Note, Tone};
use std::rc::Rc;
use trellis_core::Vec2;
use trellis_core::math::Rect;

// which input an item listens to
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sense {
    pub m_click: bool,
    pub m_drag: bool,
    pub m_focus: bool,
    // enter and space stay with the widget
    pub m_typing: bool,
}

impl Sense {
    pub const fn hover() -> Self { Self { m_click: false, m_drag: false, m_focus: false, m_typing: false } }

    pub const fn click() -> Self { Self { m_click: true, m_drag: false, m_focus: false, m_typing: false } }

    pub const fn drag() -> Self { Self { m_click: true, m_drag: true, m_focus: false, m_typing: false } }

    // a focusable field that reads its own keys
    pub const fn typing() -> Self { Self { m_click: true, m_drag: true, m_focus: true, m_typing: true } }

    // takes keyboard focus on press and on tab
    pub const fn focusable(mut self) -> Self {
        self.m_focus = true;
        self
    }
}

// what happened to one item this frame
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemState {
    pub m_id: Id,
    pub m_rect: Rect,
    pub m_enabled: bool,
    pub m_hovered: bool,
    pub m_pressed: bool,
    pub m_clicked: bool,
    pub m_doubleClicked: bool,
    pub m_dragged: bool,
    pub m_dragStarted: bool,
    pub m_released: bool,
    pub m_changed: bool,
    pub m_submitted: bool,
    // a typed value past the range of its slider
    pub m_outside: bool,
    pub m_focused: bool,
    // the pointer from the rect's top left while hovered or held
    pub m_pointer: Option<Vec2>,
}

impl ItemState {
    pub fn new(id: Id, rect: Rect, enabled: bool) -> Self {
        Self {
            m_id: id,
            m_rect: rect,
            m_enabled: enabled,
            m_hovered: false,
            m_pressed: false,
            m_clicked: false,
            m_doubleClicked: false,
            m_dragged: false,
            m_dragStarted: false,
            m_released: false,
            m_changed: false,
            m_submitted: false,
            m_outside: false,
            m_focused: false,
            m_pointer: None,
        }
    }

    // a disabled item still reports hover so its tooltip can say why
    pub fn disable(&mut self) {
        let hovered: bool = self.m_hovered;
        *self = Self::new(self.m_id, self.m_rect, false);
        self.m_hovered = hovered;
    }
}

// the result of one widget, its modifiers apply before the widget paints
pub struct Response<'u, 'f> {
    m_ui: &'u mut Ui<'f>,
    m_state: ItemState,
}

impl<'u, 'f> Response<'u, 'f> {
    pub(crate) fn new(ui: &'u mut Ui<'f>, state: ItemState) -> Self { Self { m_ui: ui, m_state: state } }

    pub fn state(&self) -> ItemState { self.m_state }

    pub(crate) fn ui(&mut self) -> &mut Ui<'f> { self.m_ui }

    pub fn id(&self) -> Id { self.m_state.m_id }

    pub fn rect(&self) -> Rect { self.m_state.m_rect }

    pub fn hovered(&self) -> bool { self.m_state.m_hovered }

    pub fn pressed(&self) -> bool { self.m_state.m_pressed }

    pub fn clicked(&self) -> bool { self.m_state.m_clicked }

    pub fn doubleClicked(&self) -> bool { self.m_state.m_doubleClicked }

    pub fn dragged(&self) -> bool { self.m_state.m_dragged }

    pub fn dragStarted(&self) -> bool { self.m_state.m_dragStarted }

    pub fn released(&self) -> bool { self.m_state.m_released }

    pub fn changed(&self) -> bool { self.m_state.m_changed }

    pub fn focused(&self) -> bool { self.m_state.m_focused }

    // the pointer from the rect's top left while hovered or held, such as a spot on a canvas
    pub fn pointer(&self) -> Option<Vec2> { self.m_state.m_pointer }

    // where in the rect a click landed this frame
    pub fn clickedAt(&self) -> Option<Vec2> { self.m_state.m_pointer.filter(|_| self.m_state.m_clicked) }

    // enter was pressed in a field or a dialog was confirmed
    pub fn submitted(&self) -> bool { self.m_state.m_submitted }

    // a slider row holds a value past its range
    pub fn outside(&self) -> bool { self.m_state.m_outside }

    // one plain sentence shown after a short hover
    pub fn tip(self, text: &str) -> Self {
        if let Some(item) = self.m_ui.item() {
            item.m_tip = Some(text.to_string());
        }
        self
    }

    // a tip built from widgets such as a picture with its name, after the same hover as a plain tip,
    // it paints the widget first so chain it last
    pub fn tipWith(self, add: impl FnOnce(&mut Ui<'f>)) -> Self {
        let state: ItemState = self.m_state;
        self.m_ui.richTip(&state, add);
        self
    }

    // dragging this item carries the value to any item that asks for its type with dropped, the label follows the pointer
    pub fn carry<T: 'static>(self, value: T, label: &str) -> Self {
        let id: Id = self.m_state.m_id;
        self.m_ui.carry(id, Rc::new(value), label);
        self
    }

    // a carried value of this type let go over this item, the item lights while one hovers it
    pub fn dropped<T: Clone + 'static>(&mut self) -> Option<T> {
        let (id, rect): (Id, Rect) = (self.m_state.m_id, self.m_state.m_rect);
        self.m_ui.drop(id, rect)
    }

    // brings this item into sight in the scroll view around it
    pub fn scrollTo(self) -> Self {
        self.m_ui.m_gui.m_reveal = Some(self.m_state.m_rect);
        self
    }

    // reports nothing now and ignores input from the next frame on, ui.enabled before the widget blocks it this frame
    pub fn enabled(mut self, enabled: bool) -> Self {
        if enabled {
            return self;
        }

        self.m_state.disable();

        // only this carries into the next frame, an item disabled by the carry alone must not carry itself on
        self.m_ui.m_gui.m_disabled.insert(self.m_state.m_id);
        if let Some(item) = self.m_ui.item() {
            item.m_state.disable();
        }
        self
    }

    // names a widget with no look of its own in a recorded tree, such as a tab or a window
    pub(crate) fn note(self, role: Role, label: &str, selected: bool) -> Self {
        if !self.m_ui.recording() {
            return self;
        }

        if let Some(item) = self.m_ui.item() {
            item.m_note = Some(Note::new(role, label, "", selected));
        }
        self
    }

    pub fn primary(self) -> Self { self.with(Tone::Primary) }

    pub fn danger(self) -> Self { self.with(Tone::Danger) }

    fn with(self, tone: Tone) -> Self {
        self.m_ui.tone(tone);
        self
    }
}
