use super::buttons::Action;
use super::{Item, KeyChord, Look};
use crate::context::{Id, Ui};
use crate::host::PointerButton;
use crate::input::{Bind, Key, Tap};
use crate::layout::Align;
use crate::response::{ItemState, Response, Sense};
use crate::theme::{Control, Paint, Slot, Theme};
use layout::{button, wash};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod layout {
    use crate::text::TextStyle;

    pub mod button {
        use super::TextStyle;

        pub const TEXT: TextStyle = TextStyle::Compact;
        // text padding at both ends then the spare room
        pub const PAD: f32 = 42.0;
        pub const LEAST: f32 = 120.0;
        // the least label then the gap after it
        pub const LABEL: f32 = 48.0;
        pub const GAP: f32 = 8.0;
        pub const LEFT: f32 = 10.0;
        // room between a button and its key
        pub const SPLIT: f32 = 10.0;
        // how far the text drops while pressed
        pub const DROP: f32 = 1.0;
    }

    pub mod wash {
        pub const CAPTURE: f32 = 0.16;
        pub const CLASH: f32 = 0.22;
    }
}

const PROMPT: &str = "<press a key>";
const TIP: &str = "Bind a key, mouse button or combo like Ctrl + I. Right click to clear.";
// the keys held while a button listens
#[derive(Clone, Copy, Debug, Default)]
struct Capture {
    m_on: bool,
    m_held: KeyChord,
}

// what fills a dropdown shaped button
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wash {
    None,
    Capture,
    Clash,
}

// what a queued button with text at its left paints
#[derive(Clone, Debug)]
pub(crate) struct Pick {
    pub(crate) m_text: String,
    pub(crate) m_wash: Wash,
}

// what the taps of a frame do to a chord being caught
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Catch {
    Held(KeyChord),
    Done(KeyChord),
    Dropped,
}

// a key let go or a mouse button ends the chord and escape drops it
fn catch(held: KeyChord, taps: &[Tap]) -> Catch {
    let mut held: KeyChord = held;
    for tap in taps {
        match (tap.m_bind, tap.m_down) {
            (Bind::Key(Key::Escape), true) => return Catch::Dropped,

            (Bind::Button(_), true) => {
                held.hold(tap.m_bind);
                return Catch::Done(held);
            }

            (bind, true) => held.hold(bind),
            (bind, false) if held.contains(bind) => return Catch::Done(held),
            _ => {}
        }
    }
    Catch::Held(held)
}

// the width of the button at the end of a row
pub(crate) fn endWidth(wanted: f32, room: f32) -> f32 {
    wanted.max(button::LEAST).min((room - button::LABEL).max(button::LEAST))
}

impl<'f> Ui<'f> {
    // a labelled button that catches a key, mouse button or combo
    pub fn keybind(&mut self, label: &str, chord: &mut KeyChord) -> Response<'_, 'f> {
        self.keybindWith(label, chord, |_| None)
    }

    // the same warning when the chord is taken, the text says by what
    pub fn keybindWith(
        &mut self,
        label: &str,
        chord: &mut KeyChord,
        clash: impl Fn(&KeyChord) -> Option<String>,
    ) -> Response<'_, 'f> {
        let row: ItemState = self.openRow("keybind", label);
        let id: Id = row.m_id.with("key");
        let before: KeyChord = *chord;

        self.listen(id, chord);

        let width: f32 = self.keyWidth(id, chord, row.m_rect.w);
        let rect: Rect = Rect::new(row.m_rect.right() - width, row.m_rect.y, width, row.m_rect.h);
        let name: Rect = Rect::new(row.m_rect.x, row.m_rect.y, rect.x - button::GAP - row.m_rect.x, row.m_rect.h);
        self.rowLabel(&row, name, label);

        self.enabled(row.m_enabled);

        let state: ItemState = self.catchKey(id, rect, chord, before);
        let warning: Option<String> = clash(chord);
        let look: Look = self.keyLook(id, chord, warning.is_some());
        let response: Response<'_, 'f> = self.addRow(row, state, look, label);
        response.tip(warning.as_deref().unwrap_or(TIP))
    }

    // the key button alone, for a row that brings its own label
    pub fn keyButton(&mut self, chord: &mut KeyChord) -> Response<'_, 'f> {
        let id: Id = self.makeId("key");
        let before: KeyChord = *chord;

        self.listen(id, chord);

        let room: f32 = self.region().m_rect.w;
        let size: Vec2 = Vec2::new(self.keyWidth(id, chord, room), self.theme().sizes.entry);
        let rect: Rect = self.place(size);
        self.keyAt(id, rect, chord, before)
    }

    // a button with the key that also runs it, true when the button was clicked
    pub fn buttonKey(&mut self, action: &Action<'_>, chord: &mut KeyChord) -> bool {
        let id: Id = self.makeId(("button key", action.m_label));
        let before: KeyChord = *chord;

        self.listen(id, chord);

        let size: Vec2 = Vec2::new(self.available().w, self.theme().sizes.control);
        let row: Rect = self.place(size);

        self.trail(button::GAP);

        let width: f32 = self.keyWidth(id, chord, row.w);
        let press: Rect = Rect::new(row.x, row.y, row.w - width - button::SPLIT, row.h);
        let key: Rect = Rect::new(row.right() - width, row.y, width, row.h);
        self.together(|ui| {
            let clicked: bool = ui.actionAt(press, action);

            ui.keyAt(id, key, chord, before);
            clicked
        })
    }

    fn keyAt(&mut self, id: Id, rect: Rect, chord: &mut KeyChord, before: KeyChord) -> Response<'_, 'f> {
        let state: ItemState = self.catchKey(id, rect, chord, before);
        let look: Look = self.keyLook(id, chord, false);
        self.add(state, look).tip(TIP)
    }

    fn keyText(&mut self, id: Id, chord: &KeyChord) -> String {
        let capture: Capture = *self.state::<Capture>(id);
        match (capture.m_on, capture.m_held.bound()) {
            (true, false) => PROMPT.to_string(),
            (true, true) => capture.m_held.to_string(),
            (false, _) => chord.to_string(),
        }
    }

    fn keyWidth(&mut self, id: Id, chord: &KeyChord, room: f32) -> f32 {
        let text: String = self.keyText(id, chord);
        endWidth(self.measure(button::TEXT, &text).x + button::PAD, room)
    }

    fn keyLook(&mut self, id: Id, chord: &KeyChord, clash: bool) -> Look {
        let wash: Wash = match (self.state::<Capture>(id).m_on, clash) {
            (true, _) => Wash::Capture,
            (false, true) => Wash::Clash,
            (false, false) => Wash::None,
        };
        Look::Pick(Pick { m_text: self.keyText(id, chord), m_wash: wash })
    }

    // feeds the frame's keys to a listening button and keeps them from everything else
    fn listen(&mut self, id: Id, chord: &mut KeyChord) {
        let capture: Capture = *self.state::<Capture>(id);
        if !capture.m_on {
            return;
        }

        let caught: Catch = catch(capture.m_held, self.events().taps());

        self.eventsMut().retainKeys(|_| false);
        self.eventsMut().takeText();

        if let Catch::Done(held) = caught {
            *chord = held;
        }
        *self.state::<Capture>(id) = match caught {
            Catch::Held(held) => Capture { m_on: true, m_held: held },
            Catch::Done(_) | Catch::Dropped => Capture::default(),
        };
    }

    // a click starts or stops listening, a right click clears and a press elsewhere stops
    fn catchKey(&mut self, id: Id, rect: Rect, chord: &mut KeyChord, before: KeyChord) -> ItemState {
        let mut state: ItemState = self.interact(id, rect, Sense::click().focusable());
        let on: bool = self.state::<Capture>(id).m_on;
        let over: bool = state.m_hovered && state.m_enabled;
        let cleared: bool = over && self.events().button(PointerButton::Secondary).m_pressed;
        let away: bool = !over && self.events().button(PointerButton::Primary).m_pressed;
        if cleared {
            *chord = KeyChord::default();
        }

        if state.m_clicked && !cleared {
            *self.state::<Capture>(id) = Capture { m_on: !on, m_held: KeyChord::default() };
        } else if cleared || away || !state.m_enabled {
            *self.state::<Capture>(id) = Capture::default();
        }
        state.m_changed = *chord != before;
        state
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, pick: &Pick) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let capturing: bool = pick.m_wash == Wash::Capture;
    let control: Control = if capturing {
        Control::Capture
    } else {
        Control::Dropdown
    };
    let body: Paint = super::chrome(ui, state, control);
    super::frame(ui.painter(), &theme, rect, body.m_fill, body.m_border);

    let shift: f32 = if super::held(state) {
        button::DROP
    } else {
        0.0
    };
    let left: f32 = rect.x + button::LEFT;
    let label: Rect = Rect::new(left, rect.y + shift, (rect.right() - left).max(0.0), rect.h);
    ui.caption(label, &pick.m_text, button::TEXT, Align::Start, theme.palette.get(Slot::Text));

    let lit: f32 = ui.light(state.m_id.with(super::lights::ON), capturing);
    let tint: Color = if pick.m_wash == Wash::Clash {
        theme.palette.get(Slot::Warning).faded(wash::CLASH)
    } else {
        theme.palette.get(Slot::Accent).faded(wash::CAPTURE * lit)
    };
    ui.painter().roundRect(rect, theme.rounding.widget, tint);

    super::focusRing(ui, state);
}

#[cfg(test)]
mod tests {
    use super::*;

    const LETTER: Bind = Bind::Key(Key::Char('i'));

    fn down(bind: Bind) -> Tap { Tap { m_bind: bind, m_down: true } }

    fn up(bind: Bind) -> Tap { Tap { m_bind: bind, m_down: false } }

    #[test]
    fn theFirstHeldKeyLetGoEndsTheChord() {
        let whole: KeyChord = KeyChord::new(&[Bind::Ctrl, LETTER]);
        let none: KeyChord = KeyChord::default();
        assert_eq!(catch(none, &[down(Bind::Ctrl), down(LETTER)]), Catch::Held(whole));
        assert_eq!(catch(whole, &[up(LETTER)]), Catch::Done(whole));
        assert_eq!(catch(none, &[up(Bind::Key(Key::Space))]), Catch::Held(none));
    }

    #[test]
    fn aMouseButtonEndsTheChordAndEscapeDropsIt() {
        let side: Bind = Bind::Button(PointerButton::Back);
        let held: KeyChord = KeyChord::new(&[Bind::Shift]);
        assert_eq!(catch(held, &[down(side)]), Catch::Done(KeyChord::new(&[Bind::Shift, side])));
        assert_eq!(catch(held, &[down(Bind::Key(Key::Escape))]), Catch::Dropped);
    }

    #[test]
    fn endButtonsLeaveRoomForTheLabel() {
        assert_eq!(endWidth(60.0, 400.0), 120.0);
        assert_eq!(endWidth(200.0, 400.0), 200.0);
        assert_eq!(endWidth(900.0, 400.0), 352.0);
        assert_eq!(endWidth(900.0, 100.0), 120.0);
    }
}
