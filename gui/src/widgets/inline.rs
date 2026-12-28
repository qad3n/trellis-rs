use super::multi::tick;
use super::{Item, KeyChord, Look};
use crate::context::{Id, Ui};
use crate::layout::{Align, Axis, Memory, Region, Size};
use crate::motion::Fade;
use crate::response::{ItemState, Response, Sense};
use crate::text::Face;
use crate::theme::{Slot, Theme};
use layout::{GAP, SWATCH, label};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod layout {
    use crate::text::TextStyle;

    // room between the controls beside a toggle
    pub const GAP: f32 = 10.0;
    pub const SWATCH: f32 = 30.0;

    pub mod label {
        use super::TextStyle;

        pub const TEXT: TextStyle = TextStyle::Strong;
        // measured bold text runs a little short
        pub const SLACK: f32 = 1.0;
        // room a wrapped label keeps above and below in all
        pub const PAD: f32 = 4.0;
    }
}

// the width the controls beside a toggle took last frame
#[derive(Clone, Copy, Debug, Default)]
struct Span(f32);

// how the controls beside a toggle show this frame
#[derive(Clone, Copy, Debug)]
struct Side {
    m_live: bool,
    m_light: f32,
}

// what a queued toggle with a label on several lines paints
#[derive(Clone, Debug)]
pub(crate) struct Flag {
    pub(crate) m_text: String,
    pub(crate) m_on: bool,
}

impl<'f> Ui<'f> {
    // a toggle whose controls at the right end light in while it is on
    pub fn toggleWith(&mut self, value: &mut bool, text: &str, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        let id: Id = self.makeId(("toggle", text));
        let on: bool = *value;
        let seed: f32 = if on { 1.0 } else { 0.0 };
        let light: f32 = self.motion(id.with("reveal"), seed, |light, clock| Fade::cut(light, on, clock));
        let side: Option<Side> = (on || light > 0.0).then_some(Side { m_live: on, m_light: light });
        self.flanked(id, value, text, side, add)
    }

    // a toggle with the key that flips it, the key shows while it is off too
    pub fn toggleKey(&mut self, value: &mut bool, text: &str, chord: &mut KeyChord) -> Response<'_, 'f> {
        let id: Id = self.makeId(("toggle", text));
        let side: Side = Side { m_live: true, m_light: 1.0 };
        self.flanked(id, value, text, Some(side), |ui| {
            ui.keyButton(chord);
        })
    }

    // a toggle with a list of options that each cycle through named states
    pub fn toggleCycle(
        &mut self,
        value: &mut bool,
        text: &str,
        states: &mut [usize],
        options: &[&str],
        names: &[&str],
    ) -> Response<'_, 'f> {
        self.toggleWith(value, text, |ui| {
            ui.cycleButton(states, options, names);
        })
    }

    // a narrow colour picker for the end of a row
    pub fn tint(&mut self, color: &mut Color) -> Response<'_, 'f> { self.size(Size::Fixed(SWATCH)).colorPicker(color) }

    // two narrow colour pickers closer together than the rest of their row
    pub fn tintPair(&mut self, left: &mut Color, right: &mut Color) {
        self.tint(left);

        let snug: f32 = self.theme().spacing.snug;
        let gap: f32 = self.region().gap();
        self.region().advance(snug - gap);

        self.tint(right);
    }

    fn flanked(
        &mut self,
        id: Id,
        value: &mut bool,
        text: &str,
        side: Option<Side>,
        add: impl FnOnce(&mut Self),
    ) -> Response<'_, 'f> {
        let theme: Theme = *self.theme();
        let width: f32 = self.available().w;
        let span: f32 = self.state::<Span>(id).0;
        let reserve: f32 = if side.is_some() { span } else { 0.0 };
        let lead: f32 = theme.sizes.check + theme.spacing.sm;
        let most: f32 = (width - lead - reserve).max(0.0);
        let wanted: f32 = self.measure(label::TEXT, text).x + label::SLACK;
        let wraps: bool = wanted > most || text.contains('\n');
        let written: f32 = wanted.min(most);
        let tall: f32 = if wraps {
            self.fonts().measureWrapped(label::TEXT.face(), label::TEXT.size(&theme.fonts), text, written).y
                + label::PAD
        } else {
            0.0
        };
        let row: Rect = self.place(Vec2::new(width, tall.max(theme.sizes.entry)));
        let press: Rect = Rect::new(row.x, row.y, lead + written, row.h);
        let mut state: ItemState = self.interact(id, press, Sense::click().focusable());
        if state.m_clicked {
            *value = !*value;
            state.m_changed = true;
        }

        if let Some(side) = side {
            let line: Rect = Rect::new(row.x, row.y, row.w, theme.sizes.entry);
            let blocked: bool = !state.m_enabled && self.interactive();

            self.m_nextDisabled = false;

            self.disabled(blocked, |ui| ui.beside(id, line, side, span, add));
        }

        let look: Look = if wraps {
            Look::Flag(Flag { m_text: text.to_string(), m_on: *value })
        } else {
            Look::Toggle { text: text.to_string(), on: *value }
        };
        self.add(state, look)
    }

    // runs the controls so they end at the right edge of the row
    fn beside(&mut self, id: Id, row: Rect, side: Side, span: f32, add: impl FnOnce(&mut Self)) {
        let area: Id = id.with("side");
        let memory: Memory = self.memory(area);
        // the whole row wide so no control is cut short
        let room: Rect = Rect::new(row.right() - span, row.y, row.w, row.h);
        let light: f32 = if span > 0.0 { side.m_light } else { 0.0 };
        let closing: bool = self.m_popups.m_close;

        self.m_popups.m_close |= !side.m_live;
        self.m_disabled += u32::from(!side.m_live);

        let region: Region = Region::new(area, room, Axis::Horizontal, GAP, Align::Center, Some(row.h), memory);
        let closed: Option<Region> = self.faded(light, |ui| {
            ui.id(area, |ui| {
                ui.m_regions.push(region);

                add(ui);
                ui.closeRegion()
            })
        });
        self.m_disabled -= u32::from(!side.m_live);
        self.m_popups.m_close = closing;

        let taken: f32 = closed.map_or(0.0, |region| region.content().x);
        if taken != span {
            self.state::<Span>(id).0 = taken;

            self.repaint();
        }
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, flag: &Flag) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let over: bool = state.m_hovered && state.m_enabled;
    let side: f32 = theme.sizes.check;
    let square: Rect = Rect::new(rect.x, rect.y + (theme.sizes.entry - side) * 0.5, side, side);
    tick(ui, state.m_id, square, flag.m_on, over);

    let face: Face = label::TEXT.face();
    let ink: Color = theme.palette.get(if over { Slot::HoverText } else { Slot::Text });
    let left: f32 = square.right() + theme.spacing.sm;
    let at: Vec2 = Vec2::new(left, rect.y + label::PAD * 0.5);
    ui.painter().textWrapped(at, face, label::TEXT.size(&theme.fonts), rect.right() - left, &flag.m_text, ink);

    let lit: f32 = super::ring(ui, state);
    let accent: Color = theme.palette.get(Slot::Accent).faded(lit);
    ui.painter().border(square.inset(-theme.sizes.bar), 0.0, theme.sizes.border, accent);
}
