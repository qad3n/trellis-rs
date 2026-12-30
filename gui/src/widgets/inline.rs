use super::{Item, KeyChord, KeyMode, Look, check};
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::layout::{Align, Axis, Memory, Region, Size};
use crate::motion::{Fade, Part};
use crate::response::{ItemState, Response, Sense};
use crate::text::Face;
use crate::theme::{Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod layout {
    pub mod label {
        // measured bold text runs a little short
        pub const SLACK: f32 = 1.0;
    }
}

// the width the controls beside a toggle took last frame and the height they asked for
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Span(f32, f32);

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
        let light: f32 =
            self.motionOf(Part::Sections, id.with("reveal"), seed, |light, clock| Fade::cut(light, on, clock));
        let side: Option<Side> = (on || light > 0.0).then_some(Side { m_live: on, m_light: light });
        self.flanked(id, value, text, side, add)
    }

    // a toggle with the key that drives it and its mode, the key shows while it is off too
    pub fn toggleKey(
        &mut self,
        value: &mut bool,
        text: &str,
        chord: &mut KeyChord,
        mode: &mut KeyMode,
    ) -> Response<'_, 'f> {
        let id: Id = self.makeId(("toggle", text));
        let side: Side = Side { m_live: true, m_light: 1.0 };
        self.flanked(id, value, text, Some(side), |ui| {
            ui.keyButtonMode(chord, mode);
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

    // label with controls at right edge
    pub fn labelWith<R>(&mut self, label: &str, add: impl FnOnce(&mut Self) -> R) -> R {
        let id: Id = self.makeId(("label", label));
        let Span(span, asked): Span = *self.state::<Span>(id);
        let height: f32 = self.lineHeight(asked);
        let row: ItemState = self.openTall("label", label, height);
        let skin: Style = self.theme().style;
        // level with check box labels
        let name: Rect = row.m_rect.translated(Vec2::new(0.0, -skin.check.lift));
        let (name, _): (Rect, Rect) = name.splitLeft((name.w - span - skin.inline.gap).max(0.0));
        self.rowLabel(&row, name, label);

        let side: Side = Side { m_live: true, m_light: 1.0 };
        let result: R = self.ended(id, &row, row.m_rect, side, add);

        self.add(row, Look::None).said(Role::Label, label, "");
        result
    }

    // a narrow colour picker for the end of a row
    pub fn tint(&mut self, color: &mut Color) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        self.size(Size::Fixed(skin.inline.swatch)).colorPicker(color)
    }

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
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let next: Rect = self.available();
        let width: f32 = self.outdented(next).w;
        let span: f32 = self.state::<Span>(id).0;
        let reserve: f32 = if side.is_some() { span } else { 0.0 };
        let lead: f32 = check::slotSize(&theme).x + skin.check.room(theme.spacing.sm);
        let most: f32 = (width - lead - reserve).max(0.0);
        let wanted: f32 = self.measure(skin.inline.text, text).x + layout::label::SLACK;
        let wraps: bool = wanted > most || text.contains('\n');
        let written: f32 = wanted.min(most);
        let tall: f32 = if wraps {
            self.linesSize((skin.inline.text.face(), skin.inline.text.size(&theme.fonts)), text, written).y
                + skin.inline.pad
        } else {
            0.0
        };
        // a full control at the end of a short line is never cut
        let beside: f32 = if side.is_some() && span > 0.0 {
            self.state::<Span>(id).1
        } else {
            0.0
        };
        let line: f32 = self.lineHeight(beside);
        let row: Rect = self.placeOut(Vec2::new(width, tall.max(line)));
        let press: Rect = Rect::new(row.x, row.y, lead + written, row.h);
        let mut state: ItemState = self.interact(id, press, Sense::click().focusable());
        if state.m_clicked {
            *value = !*value;
            state.m_changed = true;
        }

        if let Some(side) = side {
            self.ended(id, &state, Rect::new(row.x, row.y, row.w, line), side, add);
        }

        let look: Look = if wraps {
            Look::Flag(Flag { m_text: text.to_string(), m_on: *value })
        } else {
            Look::Toggle { text: text.to_string(), on: *value }
        };
        self.add(state, look)
    }

    // one line or height controls ask for
    fn lineHeight(&self, asked: f32) -> f32 {
        let theme: &Theme = self.theme();
        theme.style.inline.height.unwrap_or(theme.sizes.entry).max(asked.min(theme.sizes.entry))
    }

    // controls disabled along with row
    fn ended<R>(&mut self, id: Id, state: &ItemState, row: Rect, side: Side, add: impl FnOnce(&mut Self) -> R) -> R {
        let blocked: bool = !state.m_enabled && self.interactive();

        self.m_nextDisabled = false;

        self.disabled(blocked, |ui| ui.beside(id, row, side, add))
    }

    // runs the controls so they end at the right edge of the row
    fn beside<R>(&mut self, id: Id, row: Rect, side: Side, add: impl FnOnce(&mut Self) -> R) -> R {
        let skin: Style = self.theme().style;
        let span: f32 = self.state::<Span>(id).0;
        let area: Id = id.with("side");
        let memory: Memory = self.memory(area);
        // the whole row wide so no control is cut short
        let room: Rect = Rect::new(row.right() - span, row.y, row.w, row.h);
        let light: f32 = if span > 0.0 { side.m_light } else { 0.0 };
        let closing: bool = self.m_popups.m_close;

        self.m_popups.m_close |= !side.m_live;
        self.m_disabled += u32::from(!side.m_live);

        let region: Region =
            Region::new(area, room, Axis::Horizontal, skin.inline.gap, Align::Center, Some(row.h), memory);
        let (result, closed): (R, Option<Region>) = self.faded(light, |ui| {
            ui.id(area, |ui| {
                ui.pushRegion(region);

                let result: R = add(ui);
                (result, ui.closeRegion())
            })
        });
        self.m_disabled -= u32::from(!side.m_live);
        self.m_popups.m_close = closing;

        let (taken, tall): (f32, f32) = closed.map_or((0.0, 0.0), |region| (region.content().x, region.asked()));
        let next: Span = Span(taken, tall);
        if *self.state::<Span>(id) != next {
            *self.state::<Span>(id) = next;

            self.repaint();
        }
        result
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, flag: &Flag) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let over: bool = state.m_hovered && state.m_enabled;
    let slot: Vec2 = check::slotSize(&theme);
    let square: Rect =
        Rect::new(rect.x, rect.y + (skin.inline.height.unwrap_or(theme.sizes.entry) - slot.y) * 0.5, slot.x, slot.y);
    check::mark(ui, state.m_id, square, flag.m_on, over);

    let face: Face = skin.inline.text.face();
    let ink: Color = theme.palette.get(if over { Slot::HoverText } else { Slot::Text });
    let left: f32 = square.right() + skin.check.room(theme.spacing.sm);
    let at: Vec2 = Vec2::new(left, rect.y + skin.inline.pad * 0.5 - skin.check.lift);
    ui.linesAt(at, (face, skin.inline.text.size(&theme.fonts)), &flag.m_text, rect.right() - left, ink);

    let lit: f32 = super::ring(ui, state);
    let accent: Color = theme.palette.get(Slot::Accent).faded(lit);
    ui.painter().border(square.inset(-theme.sizes.bar), 0.0, theme.sizes.border, accent);
}
