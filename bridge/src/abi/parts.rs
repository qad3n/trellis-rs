use super::rows::{CHANGED, tipped};
use crate::guard::guard;
use crate::keys::{self, CHORD};
use crate::live;
use crate::text::{Text, borrowed};
use trellis_core::math::Color;
use trellis_gui::{Choices, Hint, KeyChord, KeyMode, Rainbow, Response, Size, Ui};

// what sits at the end of a toggle row
mod kind {
    pub const COLOR: i32 = 0;
    pub const DROPDOWN: i32 = 1;
    pub const MULTI: i32 = 2;
    pub const CYCLE: i32 = 3;
    pub const KEY: i32 = 4;
}

mod rainbow {
    pub const NONE: i32 = 0;
    pub const OFF: i32 = 1;
    pub const ON: i32 = 2;
}

// one control beside a toggle, its fields hold the value and come back changed
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub m_kind: i32,
    pub m_changed: i32,
    pub m_color: [f32; 4],
    // chosen option, or mode of a key
    pub m_index: i32,
    // length of the values below
    pub m_count: i32,
    // one byte each for a multiple choice
    pub m_chosen: *mut u8,
    pub m_states: *mut i32,
    pub m_options: Text,
    // names of the states, or notes of the options
    pub m_names: Text,
    // hovers of the options
    pub m_hints: Text,
    pub m_tip: Text,
    pub m_keys: [i32; CHORD],
    // bit per option that has no effect now
    pub m_inactive: u32,
    // one option always stays chosen
    pub m_pinned: i32,
    // the hue sweep of a colour, none without one, then off and on
    pub m_rainbow: i32,
    pub m_speed: f32,
}

impl Part {
    fn draw(&mut self, ui: &mut Ui<'_>) {
        let changed: bool = match self.m_kind {
            kind::COLOR => self.color(ui),
            kind::DROPDOWN => self.dropdown(ui),
            kind::MULTI => self.multi(ui, None),
            kind::CYCLE => self.cycle(ui),
            kind::KEY => self.key(ui),
            _ => false,
        };
        self.m_changed = i32::from(changed);
    }

    fn color(&mut self, ui: &mut Ui<'_>) -> bool {
        let [r, g, b, a]: [f32; 4] = self.m_color;
        let mut color: Color = Color::rgba(r, g, b, a);
        let before: Color = color;
        let mut sweep: Rainbow = Rainbow { m_on: self.m_rainbow == rainbow::ON, m_speed: self.m_speed };
        let held: Rainbow = sweep;
        let size: f32 = ui.theme().style.inline.swatch;
        let ui: &mut Ui<'_> = ui.size(Size::Fixed(size));
        let response: Response<'_, '_> = if self.m_rainbow == rainbow::NONE {
            ui.colorPicker(&mut color)
        } else {
            ui.colorPickerRainbow(&mut color, &mut sweep)
        };
        tipped(response, self.m_tip);

        if sweep != held {
            self.m_rainbow = if sweep.m_on {
                rainbow::ON
            } else {
                rainbow::OFF
            };
            self.m_speed = sweep.m_speed;
        }

        self.m_color = [color.m_r, color.m_g, color.m_b, color.m_a];
        color != before || sweep != held
    }

    fn dropdown(&mut self, ui: &mut Ui<'_>) -> bool {
        let options: Vec<String> = self.m_options.list();
        let mut index: usize = usize::try_from(self.m_index).unwrap_or(usize::MAX);
        let changed: bool = tipped(ui.dropdownFit(&mut index, &borrowed(&options)), self.m_tip) & CHANGED != 0;
        if changed {
            self.m_index = index as i32;
        }
        changed
    }

    // with a label it is a row of its own
    fn multi(&mut self, ui: &mut Ui<'_>, label: Option<&str>) -> bool {
        let count: usize = usize::try_from(self.m_count).unwrap_or(0);
        if self.m_chosen.is_null() || count == 0 {
            return false;
        }

        // SAFETY: host pins that many bytes for the call
        let chosen: &mut [u8] = unsafe { std::slice::from_raw_parts_mut(self.m_chosen, count) };
        let mut flags: Vec<bool> = chosen.iter().map(|on| *on != 0).collect();
        let options: Vec<String> = self.m_options.list();
        let (notes, tips): (Vec<String>, Vec<String>) = (self.m_names.list(), self.m_hints.list());
        let hints: Vec<Hint<'_>> = (0..count)
            .map(|index| Hint {
                m_inactive: index < u32::BITS as usize && self.m_inactive & (1 << index) != 0,
                m_note: notes.get(index).map_or("", String::as_str),
                m_tip: tips.get(index).map_or("", String::as_str),
            })
            .collect();
        let names: Vec<&str> = borrowed(&options);
        let mut choices: Choices<'_> = Choices::new(&names).withHints(&hints);
        if self.m_pinned != 0 {
            choices = choices.withPinned();
        }

        let response: Response<'_, '_> = match label {
            Some(label) => ui.multiSelect(label, &mut flags, &choices),
            None => ui.multiButton(&mut flags, &choices),
        };
        let changed: bool = tipped(response, self.m_tip) & CHANGED != 0;

        // a pinned set may have filled itself in
        for (byte, flag) in chosen.iter_mut().zip(flags) {
            *byte = u8::from(flag);
        }
        changed
    }

    fn cycle(&mut self, ui: &mut Ui<'_>) -> bool {
        let count: usize = usize::try_from(self.m_count).unwrap_or(0);
        if self.m_states.is_null() || count == 0 {
            return false;
        }

        // SAFETY: host pins that many numbers for the call
        let held: &mut [i32] = unsafe { std::slice::from_raw_parts_mut(self.m_states, count) };
        let mut states: Vec<usize> = held.iter().map(|state| usize::try_from(*state).unwrap_or(0)).collect();
        let (options, names): (Vec<String>, Vec<String>) = (self.m_options.list(), self.m_names.list());
        let response: Response<'_, '_> = ui.cycleButton(&mut states, &borrowed(&options), &borrowed(&names));
        let changed: bool = tipped(response, self.m_tip) & CHANGED != 0;
        for (slot, state) in held.iter_mut().zip(states) {
            *slot = state as i32;
        }
        changed
    }

    fn key(&mut self, ui: &mut Ui<'_>) -> bool {
        let (mut chord, mut mode): (KeyChord, KeyMode) = self.bind();
        tipped(ui.keyButtonMode(&mut chord, &mut mode), self.m_tip);
        self.rebind(chord, mode)
    }

    fn bind(&self) -> (KeyChord, KeyMode) { (keys::chord(&self.m_keys), keys::mode(self.m_index)) }

    fn rebind(&mut self, chord: KeyChord, mode: KeyMode) -> bool {
        let before: (KeyChord, KeyMode) = self.bind();
        if chord != before.0 {
            self.m_keys = keys::sided(&chord);
        }

        self.m_index = mode.index() as i32;
        (chord, mode) != before
    }
}

fn parts<'a>(parts: *mut Part, count: i32) -> &'a mut [Part] {
    let count: usize = usize::try_from(count).unwrap_or(0);
    if parts.is_null() || count == 0 {
        return &mut [];
    }

    // SAFETY: host keeps that many parts on its stack for the call
    unsafe { std::slice::from_raw_parts_mut(parts, count) }
}

// a toggle with controls that show while it is on, a key shows either way
#[unsafe(no_mangle)]
pub extern "C" fn ui_toggle_parts(
    value: *mut i32,
    label: Text,
    tip: Text,
    enabled: i32,
    list: *mut Part,
    count: i32,
) -> i32 {
    guard("ui_toggle_parts", || {
        live::with(|ui| {
            // SAFETY: host pins the flag for the call
            let Some(value) = (unsafe { value.as_mut() }) else {
                return 0;
            };

            let parts: &mut [Part] = parts(list, count);
            let label: String = label.read();
            let mut on: bool = *value != 0;

            ui.enabled(enabled != 0);

            let flags: i32 = match parts {
                [key] if key.m_kind == kind::KEY => {
                    let (mut chord, mut mode): (KeyChord, KeyMode) = key.bind();
                    let flags: i32 = tipped(ui.toggleKey(&mut on, &label, &mut chord, &mut mode), tip);

                    key.m_changed = i32::from(key.rebind(chord, mode));
                    flags
                }

                parts => {
                    let response: Response<'_, '_> = ui.toggleWith(&mut on, &label, |ui| {
                        for part in parts.iter_mut() {
                            part.draw(ui);
                        }
                    });
                    tipped(response, tip)
                }
            };
            *value = i32::from(on);
            flags
        })
    })
}

// a label with a list of boxes
#[unsafe(no_mangle)]
pub extern "C" fn ui_multi(part: *mut Part, label: Text, enabled: i32) -> i32 {
    guard("ui_multi", || {
        live::with(|ui| {
            // SAFETY: host keeps the part on its stack for the call
            let Some(part) = (unsafe { part.as_mut() }) else {
                return 0;
            };

            ui.enabled(enabled != 0);
            i32::from(part.multi(ui, Some(&label.read())))
        })
    })
}

// a label with a swatch at the end of its row
#[unsafe(no_mangle)]
pub extern "C" fn ui_color(part: *mut Part, label: Text, enabled: i32) -> i32 {
    guard("ui_color", || {
        live::with(|ui| {
            // SAFETY: host keeps the part on its stack for the call
            let Some(part) = (unsafe { part.as_mut() }) else {
                return 0;
            };

            ui.enabled(enabled != 0);

            let changed: bool = ui.field(&label.read(), |ui| ui.size(Size::Auto).horizontal(|ui| part.color(ui)));
            i32::from(changed)
        })
    })
}
