use super::menu::slot;
use crate::guard::guard;
use crate::keys::{self, CHORD};
use crate::text::{Text, answer, borrowed};
use crate::{array, live};
use trellis_core::math::Color;
use trellis_gui::{Action, Align, ItemState, KeyChord, KeyMode, Response, Rolled, Size, TextStyle, Tone, Ui, Unit};

// what a row reports back
pub(crate) const CHANGED: i32 = 1;
pub(super) const CLICKED: i32 = 2;
pub(super) const HOVERED: i32 = 4;
const SUBMITTED: i32 = 8;
pub(super) const FOCUSED: i32 = 16;
const ENDED: i32 = 32;

const TONES: [Tone; 3] = [Tone::Normal, Tone::Primary, Tone::Danger];

pub(super) const STYLES: [TextStyle; 9] = [
    TextStyle::Body,
    TextStyle::Strong,
    TextStyle::Compact,
    TextStyle::CompactStrong,
    TextStyle::Small,
    TextStyle::SmallStrong,
    TextStyle::Popup,
    TextStyle::Heading,
    TextStyle::Mono,
];

// what a slider value counts
mod unit {
    pub const FACTOR: i32 = 1;
    pub const PIXELS: i32 = 2;
    pub const METRES: i32 = 3;
    pub const PERCENT: i32 = 4;
    pub const CUSTOM: i32 = 5;
    pub const DISTANCE: i32 = 6;
    pub const SHOWN: i32 = 7;
}

// what a field holds
pub(super) mod entry {
    pub const SECRET: i32 = 1;
    pub const AREA: i32 = 2;
}

const AREA_LINES: usize = 4;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Press {
    pub m_label: Text,
    pub m_tip: Text,
    pub m_tone: i32,
    pub m_enabled: i32,
}

pub(super) fn tone(index: i32) -> Tone { array::row(&TONES, index).unwrap_or_default() }

// a press with its text read
struct Read {
    m_label: String,
    m_tip: Option<String>,
    m_tone: Tone,
    m_enabled: bool,
}

impl Read {
    fn new(press: &Press) -> Self {
        Self {
            m_label: press.m_label.read(),
            m_tip: press.m_tip.maybe(),
            m_tone: tone(press.m_tone),
            m_enabled: press.m_enabled != 0,
        }
    }

    fn action(&self) -> Action<'_> {
        let action: Action<'_> = Action::new(&self.m_label).withTone(self.m_tone).withEnabled(self.m_enabled);
        match &self.m_tip {
            Some(tip) => action.withTip(tip),
            None => action,
        }
    }
}

fn row(name: &str, run: impl FnOnce(&mut Ui<'_>) -> i32) -> i32 { guard(name, || live::with(run)) }

pub(crate) fn tipped(response: Response<'_, '_>, tip: Text) -> i32 {
    let flags: i32 = flagged(&response.state());
    if let Some(tip) = tip.maybe() {
        response.tip(&tip);
    }
    flags
}

// flags that are on in one number
pub(super) fn joined<const COUNT: usize>(flags: [(bool, i32); COUNT]) -> i32 {
    flags.into_iter().filter(|(on, _)| *on).fold(0, |joined, (_, flag)| joined | flag)
}

pub(super) fn flagged(state: &ItemState) -> i32 {
    joined([
        (state.m_changed, CHANGED),
        (state.m_clicked, CLICKED),
        (state.m_hovered, HOVERED),
        (state.m_submitted, SUBMITTED),
        (state.m_focused, FOCUSED),
    ])
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_toggle(value: *mut i32, label: Text, tip: Text, enabled: i32) -> i32 {
    row("ui_toggle", |ui| {
        // SAFETY: host pins the flag for the call
        let Some(value) = (unsafe { value.as_mut() }) else {
            return 0;
        };

        let mut on: bool = *value != 0;
        let flags: i32 = tipped(ui.enabled(enabled != 0).toggle(&mut on, &label.read()), tip);

        *value = i32::from(on);
        flags
    })
}

// a step of zero picks one that suits the range
#[unsafe(no_mangle)]
pub extern "C" fn ui_slider(
    value: *mut f32,
    label: Text,
    tip: Text,
    enabled: i32,
    low: f32,
    high: f32,
    step: f32,
    kind: i32,
    shown: Text,
) -> i32 {
    row("ui_slider", |ui| {
        // SAFETY: host pins the number for the call
        let Some(value) = (unsafe { value.as_mut() }) else {
            return 0;
        };

        let text: String = shown.read();
        let unit: Unit<'_> = match kind {
            unit::FACTOR => Unit::Factor,
            unit::PIXELS => Unit::Pixels,
            unit::METRES => Unit::Metres,
            unit::PERCENT => Unit::Percent,
            unit::CUSTOM => Unit::Custom(&text),
            unit::DISTANCE => Unit::Distance,
            unit::SHOWN => Unit::Shown(&text),
            _ => Unit::Plain,
        };
        let step: f32 = step.max(0.0);
        tipped(ui.enabled(enabled != 0).sliderStep(&label.read(), value, low..=high, step, unit), tip)
    })
}

// an end label adds a square button after the list
#[unsafe(no_mangle)]
pub extern "C" fn ui_dropdown(
    index: *mut i32,
    label: Text,
    tip: Text,
    enabled: i32,
    options: Text,
    end: Text,
    endTip: Text,
) -> i32 {
    row("ui_dropdown", |ui| {
        // SAFETY: host pins the number for the call
        let Some(index) = (unsafe { index.as_mut() }) else {
            return 0;
        };

        picked(index, options, |chosen, options| {
            let mut pick = |ui: &mut Ui<'_>| tipped(ui.enabled(enabled != 0).dropdown(chosen, options), tip);
            ui.field(&label.read(), |ui| match end.maybe() {
                Some(end) => beside(ui, &end, endTip, pick),
                None => pick(ui),
            })
        })
    })
}

// runs a list and writes its new choice back
pub(super) fn picked(index: &mut i32, options: Text, run: impl FnOnce(&mut usize, &[&str]) -> i32) -> i32 {
    let options: Vec<String> = options.list();
    let mut chosen: usize = usize::try_from(*index).unwrap_or(usize::MAX);
    let flags: i32 = run(&mut chosen, &borrowed(&options));
    if flags & CHANGED != 0 {
        *index = chosen as i32;
    }
    flags
}

// a control that leaves room for a square button after it
fn beside(ui: &mut Ui<'_>, end: &str, tip: Text, mut control: impl FnMut(&mut Ui<'_>) -> i32) -> i32 {
    let side: f32 = ui.theme().sizes.entry;
    let mut flags: i32 = 0;
    ui.columns(&[Size::Fill, Size::Fixed(side)], |ui, column| {
        if column == 0 {
            flags |= control(ui);
        } else if tipped(ui.endButton(end), tip) & CLICKED != 0 {
            flags |= ENDED;
        }
    });
    flags
}

// presses side by side, the number of the one clicked or minus one
#[unsafe(no_mangle)]
pub extern "C" fn ui_buttons(presses: *const Press, count: i32) -> i32 {
    // one is added so a failure reads as none
    row("ui_buttons", |ui| {
        let presses: &[Press] = array::view(presses, count);
        if presses.is_empty() {
            return 0;
        }

        let read: Vec<Read> = presses.iter().map(Read::new).collect();
        let actions: Vec<Action<'_>> = read.iter().map(Read::action).collect();
        ui.buttonRow(&actions).map_or(0, |index| index as i32 + 1)
    }) - 1
}

// a small button as wide as its text for a row the host lays out
#[unsafe(no_mangle)]
pub extern "C" fn ui_button(press: *const Press) -> i32 {
    row("ui_button", |ui| {
        // SAFETY: host keeps the press on its stack for the call
        let Some(press) = (unsafe { press.as_ref() }) else {
            return 0;
        };

        let read: Read = Read::new(press);
        let response: Response<'_, '_> = ui.enabled(read.m_enabled).button(&read.m_label);
        let response: Response<'_, '_> = match read.m_tone {
            Tone::Normal => response,
            Tone::Primary => response.primary(),
            Tone::Danger => response.danger(),
        };
        tipped(response, press.m_tip)
    })
}

fn chord<'a>(codes: *mut [i32; CHORD]) -> Option<&'a mut [i32; CHORD]> {
    // SAFETY: host passes four numbers it pins for the call
    unsafe { codes.as_mut() }
}

// a clash text warns that the chord is taken, a key without modes passes null
#[unsafe(no_mangle)]
pub extern "C" fn ui_keybind(
    codes: *mut [i32; CHORD],
    mode: *mut i32,
    label: Text,
    tip: Text,
    enabled: i32,
    clash: Text,
) -> i32 {
    row("ui_keybind", |ui| {
        let Some(codes) = chord(codes) else {
            return 0;
        };

        let mut held: KeyChord = keys::chord(codes);
        let warning: Option<String> = clash.maybe();
        let hint: Text = if warning.is_some() { clash } else { tip };
        let label: String = label.read();
        let ui: &mut Ui<'_> = ui.enabled(enabled != 0);
        // SAFETY: host passes null or one number it pins for the call
        let flags: i32 = match unsafe { mode.as_mut() } {
            Some(mode) => {
                let mut picked: KeyMode = keys::mode(*mode);
                let flags: i32 = tipped(ui.keybindMode(&label, &mut held, &mut picked, |_| warning.clone()), hint);

                *mode = picked.index() as i32;
                flags
            }

            None => tipped(ui.keybindWith(&label, &mut held, |_| warning.clone()), hint),
        };
        if flags & CHANGED != 0 {
            *codes = keys::sided(&held);
        }
        flags
    })
}

// a press with the key that also runs it
#[unsafe(no_mangle)]
pub extern "C" fn ui_button_key(press: *const Press, codes: *mut [i32; CHORD]) -> i32 {
    row("ui_button_key", |ui| {
        // SAFETY: host keeps the press on its stack for the call
        let (Some(press), Some(codes)) = (unsafe { press.as_ref() }, chord(codes)) else {
            return 0;
        };

        let mut held: KeyChord = keys::chord(codes);
        let before: KeyChord = held;
        let clicked: bool = ui.buttonKey(&Read::new(press).action(), &mut held);
        let changed: bool = held != before;
        if changed {
            *codes = keys::sided(&held);
        }
        (i32::from(changed) * CHANGED) | (i32::from(clicked) * CLICKED)
    })
}

// a field whose new text waits in ui_answer after a change, limit zero lets it grow
#[unsafe(no_mangle)]
pub extern "C" fn ui_field(
    label: Text,
    value: Text,
    hint: Text,
    tip: Text,
    enabled: i32,
    kind: i32,
    limit: i32,
) -> i32 {
    row("ui_field", |ui| {
        let (mut text, hint): (String, String) = (value.read(), hint.read());
        let enabled: bool = enabled != 0;
        let mut edit = |ui: &mut Ui<'_>| {
            let ui: &mut Ui<'_> = ui.enabled(enabled);
            let response: Response<'_, '_> = match kind {
                entry::SECRET => ui.secret(&mut text, &hint),
                entry::AREA => ui.textArea(&mut text, AREA_LINES),
                _ => ui.input(&mut text, &hint),
            };
            tipped(response, tip)
        };
        let flags: i32 = match label.maybe() {
            Some(label) => ui.field(&label, edit),
            None => edit(ui),
        };
        if flags & CHANGED != 0 {
            limited(&mut text, limit);

            answer(&text);
        }
        flags
    })
}

pub(super) fn limited(text: &mut String, limit: i32) {
    let limit: usize = usize::try_from(limit).unwrap_or(0);
    if limit == 0 {
        return;
    }

    if let Some((end, _)) = text.char_indices().nth(limit) {
        text.truncate(end);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_password(label: Text, value: Text, tip: Text, enabled: i32) -> i32 {
    row("ui_password", |ui| {
        let mut text: String = value.read();
        let flags: i32 = tipped(ui.enabled(enabled != 0).passwordRow(&label.read(), &mut text), tip);
        if flags & CHANGED != 0 {
            answer(&text);
        }
        flags
    })
}

// a field with a press after it, clicked is the press
#[unsafe(no_mangle)]
pub extern "C" fn ui_action(label: Text, value: Text, action: Text, tip: Text, enabled: i32) -> i32 {
    row("ui_action", |ui| {
        let mut text: String = value.read();
        let flags: i32 = tipped(ui.enabled(enabled != 0).actionRow(&label.read(), &mut text, &action.read()), tip);
        if flags & CHANGED != 0 {
            answer(&text);
        }
        flags
    })
}

// clicked is apply and ended is roll
#[unsafe(no_mangle)]
pub extern "C" fn ui_roll(label: Text, value: Text, enabled: i32) -> i32 {
    row("ui_roll", |ui| {
        let before: String = value.read();
        let mut text: String = before.clone();
        let rolled: Option<Rolled> = ui.enabled(enabled != 0).rollRow(&label.read(), &mut text);
        let mut flags: i32 = match rolled {
            Some(Rolled::Apply) => CLICKED,
            Some(Rolled::Roll) => ENDED,
            None => 0,
        };
        if text != before {
            answer(&text);

            flags |= CHANGED;
        }
        flags
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_cycle(label: Text, shown: Text, tip: Text, enabled: i32) -> i32 {
    row("ui_cycle", |ui| tipped(ui.enabled(enabled != 0).cycleRow(&label.read(), &shown.read()), tip))
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_header(text: Text, trailing: Text, tip: Text) {
    row("ui_header", |ui| tipped(ui.headerWith(&text.read(), &trailing.read()), tip));
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_subheader(text: Text, tip: Text) {
    row("ui_subheader", |ui| tipped(ui.subHeader(&text.read()), tip));
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_info(label: Text, value: Text, tip: Text) -> i32 {
    row("ui_info", |ui| tipped(ui.infoRow(&label.read(), &value.read()), tip))
}

fn ink([r, g, b, a]: [f32; 4]) -> Color { Color::rgba(r, g, b, a) }

pub(super) fn read(color: *const [f32; 4]) -> Option<Color> {
    // SAFETY: host passes null or four floats it pins for the call
    unsafe { color.as_ref() }.copied().map(ink)
}

// fine print, muted without a colour
#[unsafe(no_mangle)]
pub extern "C" fn ui_note(text: Text, color: *const [f32; 4]) {
    row("ui_note", |ui| {
        let text: String = text.read();
        match read(color) {
            Some(color) => ui.noteTinted(&text, color),
            None => ui.noteLine(&text),
        };
        0
    });
}

// fine print in the accent colour
#[unsafe(no_mangle)]
pub extern "C" fn ui_status(text: Text) {
    row("ui_status", |ui| {
        ui.statusLine(&text.read());
        0
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_banner(title: Text, detail: Text, color: *const [f32; 4]) {
    row("ui_banner", |ui| {
        let tint: Color = read(color).unwrap_or_else(|| ui.color(trellis_gui::Slot::Accent));
        ui.banner(&title.read(), &detail.read(), tint);
        0
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_text(text: Text, style: i32, tint: i32) -> i32 {
    row("ui_text", |ui| {
        let style: TextStyle = array::row(&STYLES, style).unwrap_or_default();
        tipped(ui.text(&text.read(), style, slot(tint)), Text { m_data: std::ptr::null(), m_length: 0 })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_divider() {
    row("ui_divider", |ui| {
        ui.divider();
        0
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_loading(text: Text) {
    row("ui_loading", |ui| {
        ui.loadingLine(&text.read());
        0
    });
}

// the number of the chip a click asked to remove, or minus one
#[unsafe(no_mangle)]
pub extern "C" fn ui_chips(labels: Text, color: *const [f32; 4], tip: Text) -> i32 {
    row("ui_chips", |ui| {
        let tint: Color = read(color).unwrap_or_else(|| ui.color(trellis_gui::Slot::Accent));
        ui.chipFlow(&labels.list(), tint, tip.maybe().as_deref()).map_or(0, |index| index as i32 + 1)
    }) - 1
}

// text at the end of a row the host lays out
#[unsafe(no_mangle)]
pub extern "C" fn ui_tags(labels: Text, color: *const [f32; 4], atEnd: i32) {
    row("ui_tags", |ui| {
        let tint: Color = read(color).unwrap_or_else(|| ui.color(trellis_gui::Slot::Accent));
        let tags: Vec<trellis_gui::Tag> =
            labels.list().iter().map(|label| trellis_gui::Tag::new(label, tint)).collect();
        ui.tagRow(&tags, if atEnd != 0 { Align::End } else { Align::Start });
        0
    });
}
