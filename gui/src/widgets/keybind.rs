use super::buttons::Action;
use super::popup::{self, Side};
use super::{Item, KeyChord, KeyMode, Look};
use crate::context::{Id, Ui};
use crate::host::PointerButton;
use crate::input::{Bind, Key, Tap};
use crate::layout::Align;
use crate::motion::Part;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::shape::KeyShape;
use crate::theme::style::KeybindStyle;
use crate::theme::{Control, Paint, Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

const PROMPT: &str = "<press a key>";
const UNBOUND: &str = "-";
const WAITING: &str = "...";
const TIP: &str = "Click to bind a key, mouse button or combo like Ctrl + I, then Escape to clear it.";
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
    // drawn plain in place of the button
    pub(crate) m_brackets: Option<String>,
}

// what the taps of a frame do to a chord being caught
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Catch {
    Held(KeyChord),
    Done(KeyChord),
}

// a key let go or a mouse button ends the chord and escape clears it
fn catch(held: KeyChord, taps: &[Tap]) -> Catch {
    let mut held: KeyChord = held;
    for tap in taps {
        match (tap.m_bind, tap.m_down) {
            (Bind::Key(Key::Escape), true) => return Catch::Done(KeyChord::default()),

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
pub(crate) fn endWidth(wanted: f32, room: f32, skin: &Style) -> f32 {
    wanted.max(skin.keybind.least).min((room - skin.keybind.label).max(skin.keybind.least))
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
        self.keyRow(label, chord, None, clash)
    }

    // the same with a list of modes on a right click
    pub fn keybindMode(
        &mut self,
        label: &str,
        chord: &mut KeyChord,
        mode: &mut KeyMode,
        clash: impl Fn(&KeyChord) -> Option<String>,
    ) -> Response<'_, 'f> {
        self.keyRow(label, chord, Some(mode), clash)
    }

    fn keyRow(
        &mut self,
        label: &str,
        chord: &mut KeyChord,
        mut mode: Option<&mut KeyMode>,
        clash: impl Fn(&KeyChord) -> Option<String>,
    ) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let bare: bool = skin.keybind.shape == KeyShape::Brackets;
        let row: ItemState = if bare {
            let height: f32 = skin.rows.bare.unwrap_or_else(|| self.keyHeight());
            self.openTall("keybind", label, height)
        } else {
            self.openRow("keybind", label)
        };
        let id: Id = row.m_id.with("key");
        let before: KeyChord = *chord;

        self.listen(id, chord);

        let width: f32 = self.keyWidth(id, chord, row.m_rect.w);
        let (name, rect): (Rect, Rect) = if bare {
            let (rest, key): (Rect, Rect) = row.m_rect.splitLeft(row.m_rect.w - width);
            let body: Rect = skin.rows.body(rest);
            (Rect::new(body.x, rest.y, (key.x - skin.keybind.gap - body.x).max(0.0), rest.h), key)
        } else {
            self.endParts(row.m_rect, width, skin.keybind.gap)
        };
        self.rowLabel(&row, name, label);

        self.enabled(row.m_enabled);

        let state: ItemState = self.catchKey(id, rect, chord, before, mode.as_deref_mut());
        let warning: Option<String> = clash(chord);
        let look: Look = self.keyLook(id, chord, warning.is_some());
        let response: Response<'_, 'f> = self.addRow(row, state, look, label);
        response.tip(warning.as_deref().unwrap_or_else(|| hint(mode.as_deref())))
    }

    // the key button alone, for a row that brings its own label
    pub fn keyButton(&mut self, chord: &mut KeyChord) -> Response<'_, 'f> { self.keyAlone(chord, None) }

    // the same with a list of modes on a right click
    pub fn keyButtonMode(&mut self, chord: &mut KeyChord, mode: &mut KeyMode) -> Response<'_, 'f> {
        self.keyAlone(chord, Some(mode))
    }

    fn keyAlone(&mut self, chord: &mut KeyChord, mode: Option<&mut KeyMode>) -> Response<'_, 'f> {
        let id: Id = self.makeId("key");
        let before: KeyChord = *chord;

        self.listen(id, chord);

        let room: f32 = self.region().m_rect.w;
        let size: Vec2 = Vec2::new(self.keyWidth(id, chord, room), self.keyHeight());
        let rect: Rect = self.place(size);
        self.keyAt(id, rect, chord, before, mode)
    }

    // a button with the key that also runs it, true when the button was clicked
    pub fn buttonKey(&mut self, action: &Action<'_>, chord: &mut KeyChord) -> bool {
        let skin: Style = self.theme().style;
        let id: Id = self.makeId(("button key", action.m_label));
        let before: KeyChord = *chord;

        self.listen(id, chord);

        let size: Vec2 = Vec2::new(self.available().w, self.theme().sizes.control);
        let row: Rect = self.place(size);

        self.trail(skin.keybind.gap);

        let width: f32 = self.keyWidth(id, chord, row.w);
        let room: f32 = row.w - width - skin.keybind.split;
        let press: Rect = Rect::new(row.x, row.y, self.trimmed(row).w.min(room), row.h);
        let key: Rect = Rect::new(row.right() - width, row.y, width, row.h);
        self.together(|ui| {
            let clicked: bool = ui.actionAt(press, action);

            ui.keyAt(id, key, chord, before, None);
            clicked
        })
    }

    fn keyAt(
        &mut self,
        id: Id,
        rect: Rect,
        chord: &mut KeyChord,
        before: KeyChord,
        mut mode: Option<&mut KeyMode>,
    ) -> Response<'_, 'f> {
        let state: ItemState = self.catchKey(id, rect, chord, before, mode.as_deref_mut());
        let look: Look = self.keyLook(id, chord, false);
        self.add(state, look).tip(hint(mode.as_deref()))
    }

    // text in brackets stands as tall as the toggle beside it
    fn keyHeight(&self) -> f32 {
        let theme: &Theme = self.theme();
        let usual: f32 = theme.sizes.entry;
        match theme.style.keybind.shape {
            KeyShape::Box => usual,
            KeyShape::Brackets => theme.style.inline.height.unwrap_or(usual),
        }
    }

    fn keyText(&mut self, id: Id, chord: &KeyChord) -> String {
        let capture: Capture = *self.state::<Capture>(id);
        match (capture.m_on, capture.m_held.bound()) {
            (true, false) => PROMPT.to_string(),
            (true, true) => capture.m_held.to_string(),
            (false, _) => chord.to_string(),
        }
    }

    fn brackets(&mut self, id: Id, chord: &KeyChord) -> Option<String> {
        let capture: Capture = *self.state::<Capture>(id);
        let look: KeybindStyle = self.theme().style.keybind;
        (look.shape == KeyShape::Brackets).then(|| {
            if look.short {
                abbreviated(chord, capture)
            } else {
                bracketed(chord, capture)
            }
        })
    }

    fn keyWidth(&mut self, id: Id, chord: &KeyChord, room: f32) -> f32 {
        let skin: Style = self.theme().style;
        let text: String = self.brackets(id, chord).unwrap_or_else(|| self.keyText(id, chord));
        let written: f32 = self.measure(skin.keybind.text, &text).x;
        match skin.keybind.shape {
            KeyShape::Box => endWidth(written + skin.keybind.pad, room, &skin),
            KeyShape::Brackets => written.min(room),
        }
    }

    fn keyLook(&mut self, id: Id, chord: &KeyChord, clash: bool) -> Look {
        let wash: Wash = match (self.state::<Capture>(id).m_on, clash) {
            (true, _) => Wash::Capture,
            (false, true) => Wash::Clash,
            (false, false) => Wash::None,
        };
        Look::Pick(Pick { m_text: self.keyText(id, chord), m_wash: wash, m_brackets: self.brackets(id, chord) })
    }

    // feeds the frame's keys to a listening button and keeps them from everything else
    fn listen(&mut self, id: Id, chord: &mut KeyChord) {
        let capture: Capture = *self.state::<Capture>(id);
        if !capture.m_on {
            return;
        }

        self.m_gui.m_listening = true;

        let caught: Catch = catch(capture.m_held, self.events().taps());

        self.eventsMut().retainKeys(|_| false);
        self.eventsMut().takeText();

        if let Catch::Done(held) = caught {
            *chord = held;
        }
        *self.state::<Capture>(id) = match caught {
            Catch::Held(held) => Capture { m_on: true, m_held: held },
            Catch::Done(_) => Capture::default(),
        };
    }

    // a click starts or stops listening, a right click opens the modes and a press elsewhere stops
    fn catchKey(
        &mut self,
        id: Id,
        rect: Rect,
        chord: &mut KeyChord,
        before: KeyChord,
        mode: Option<&mut KeyMode>,
    ) -> ItemState {
        let mut state: ItemState = self.interact(id, rect, Sense::click().focusable());
        let on: bool = self.state::<Capture>(id).m_on;
        let over: bool = state.m_hovered && state.m_enabled;
        let asked: bool = over && self.events().button(PointerButton::Secondary).m_pressed;
        let away: bool = !over && self.events().button(PointerButton::Primary).m_pressed;
        let list: Id = id.with("modes");
        if asked || state.m_clicked {
            popup::set(self, list, asked && mode.is_some());
        }

        let picked: bool = mode.is_some_and(|mode| self.modeList(list, rect, mode));
        if state.m_clicked && !asked {
            *self.state::<Capture>(id) = Capture { m_on: !on, m_held: KeyChord::default() };
        } else if asked || away || !state.m_enabled {
            *self.state::<Capture>(id) = Capture::default();
        }
        state.m_changed = *chord != before || picked;
        state
    }

    // the modes under a key, true when another one was picked
    fn modeList(&mut self, id: Id, key: Rect, mode: &mut KeyMode) -> bool {
        let before: KeyMode = *mode;
        let look: KeybindStyle = self.theme().style.keybind;
        let side: Side = if look.aside {
            Side::Aside
        } else {
            Side::BelowEnd
        };
        popup::show(self, id, key, side, look.menu.max(key.w), |ui| {
            popup::rows(ui, |ui| {
                for known in KeyMode::all() {
                    let mut chosen: bool = known == before;
                    if ui.menuCheck(&mut chosen, known.label(), "").clicked() {
                        *mode = known;
                    }
                }
            });
        });
        *mode != before
    }
}

fn hint(mode: Option<&KeyMode>) -> &'static str { mode.map_or(TIP, |mode| mode.tip()) }

fn bracketed(chord: &KeyChord, capture: Capture) -> String {
    let shown: KeyChord = if capture.m_on { capture.m_held } else { *chord };
    let text: String = match (shown.bound(), capture.m_on) {
        (true, _) => shown.to_string().to_uppercase(),
        (false, true) => WAITING.to_string(),
        (false, false) => UNBOUND.to_string(),
    };
    format!("[{text}]")
}

// key before stays in sight until another one is held
fn abbreviated(chord: &KeyChord, capture: Capture) -> String {
    let shown: KeyChord = if capture.m_held.bound() {
        capture.m_held
    } else {
        *chord
    };
    if shown.bound() {
        format!("[{}]", shown.short())
    } else {
        format!("[{UNBOUND}]")
    }
}

fn paintBare(ui: &mut Ui<'_>, state: &ItemState, wash: Wash, text: &str) {
    let theme: Theme = *ui.theme();
    let look: KeybindStyle = theme.style.keybind;
    let lit: f32 = super::hovered(ui, state);
    let ink: Color = match wash {
        Wash::None => theme.tinted(look.ink, Slot::MutedText).lerp(theme.tinted(look.lit, Slot::HoverText), lit),
        Wash::Capture => theme.chrome(Control::Capture).m_normal.ink(theme.palette.get(Slot::Accent)),
        Wash::Clash => theme.palette.get(Slot::Warning),
    };
    ui.caption(state.m_rect, text, look.text, Align::End, ink);

    super::outerRing(ui, state);
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, pick: &Pick) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    if let Some(text) = &pick.m_brackets {
        paintBare(ui, state, pick.m_wash, text);
        return;
    }

    let rect: Rect = state.m_rect;
    let capturing: bool = pick.m_wash == Wash::Capture;
    let control: Control = if capturing {
        Control::Capture
    } else {
        Control::Dropdown
    };
    let body: Paint = super::chrome(ui, state, control);
    super::body(ui.painter(), &theme, rect, &body);

    let shift: f32 = if super::held(state) {
        skin.keybind.drop
    } else {
        0.0
    };
    let left: f32 = rect.x + skin.keybind.left;
    let label: Rect = Rect::new(left, rect.y + shift, (rect.right() - left).max(0.0), rect.h);
    let ink: Color = body.ink(theme.palette.get(Slot::Text));
    let style: TextStyle = skin.keybind.boxed.unwrap_or(skin.keybind.text);
    ui.caption(label, &pick.m_text, style, Align::Start, ink);

    let lit: f32 = ui.lightOf(Part::Hover, state.m_id.with(super::lights::ON), capturing);
    let tint: Color = if pick.m_wash == Wash::Clash {
        theme.palette.get(Slot::Warning).faded(skin.keybind.clash)
    } else {
        theme.palette.get(Slot::Accent).faded(skin.keybind.capture * lit)
    };
    ui.painter().rect(rect, tint);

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
    fn aMouseButtonEndsTheChordAndEscapeClearsIt() {
        let side: Bind = Bind::Button(PointerButton::Back);
        let held: KeyChord = KeyChord::new(&[Bind::Shift]);
        assert_eq!(catch(held, &[down(side)]), Catch::Done(KeyChord::new(&[Bind::Shift, side])));
        assert_eq!(catch(held, &[down(Bind::Key(Key::Escape))]), Catch::Done(KeyChord::default()));
    }

    #[test]
    fn bracketsHoldTheKeyOrADash() {
        let chord: KeyChord = KeyChord::new(&[Bind::Ctrl, LETTER]);
        let waiting: Capture = Capture { m_on: true, m_held: KeyChord::default() };

        assert_eq!(bracketed(&chord, Capture::default()), "[CTRL + I]");
        assert_eq!(bracketed(&KeyChord::default(), Capture::default()), "[-]");
        assert_eq!(bracketed(&chord, waiting), "[...]");
    }

    #[test]
    fn endButtonsLeaveRoomForTheLabel() {
        assert_eq!(endWidth(60.0, 400.0, &Style::default()), 120.0);
        assert_eq!(endWidth(200.0, 400.0, &Style::default()), 200.0);
        assert_eq!(endWidth(900.0, 400.0, &Style::default()), 352.0);
        assert_eq!(endWidth(900.0, 100.0, &Style::default()), 120.0);
    }
}
