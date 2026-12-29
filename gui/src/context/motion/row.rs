use crate::context::{Id, Ui};
use crate::layout::Stack;
use crate::motion::flow::{Ghost, Row};
use crate::motion::{Clock, Motion, Part};
use crate::paint::Tape;
use crate::theme::{Space, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, spring};

// how one flow row shows this frame
#[derive(Clone, Copy, Debug, Default)]
struct Entry {
    m_paid: f32,
    m_light: f32,
    m_offset: f32,
    m_hop: f32,
    m_full: f32,
    m_index: usize,
}

impl Ui<'_> {
    // draws a row of the innermost flow, which stays open while the row's own content runs
    pub(super) fn drawRow<R>(&mut self, row: Id, add: impl FnOnce(&mut Self) -> R) -> R {
        let place: Rect = self.available();
        let entry: Entry = self.enter(row, place);
        self.m_unsettled += self.region().squeeze(1.0 - entry.m_paid);

        let limit: Option<f32> = (entry.m_paid < 1.0).then_some(entry.m_full * entry.m_paid);
        let shifted: bool = entry.m_offset != 0.0;
        if shifted {
            self.m_gui.m_painter.pushOrigin(Vec2::new(0.0, entry.m_offset));
        }

        let tape: Tape = self.m_gui.m_painter.startTape();
        let stack: Stack = Stack::vertical().withGap(Space::None);
        let (result, content): (R, Vec2) = self.clipped(limit, entry.m_light, stack, add);
        self.m_unsettled += content.y - limit.unwrap_or(content.y).min(content.y);

        self.m_gui.m_painter.endTape(row, tape);

        let drawn: Rect = Rect::new(place.x, place.y, content.x.max(place.w), content.y);
        if entry.m_hop > 0.0 {
            let theme: Theme = *self.theme();
            let glow: Color = theme.hopGlow().faded(entry.m_hop);
            self.m_gui.m_painter.border(drawn, theme.rounding.panel, theme.sizes.border, glow);
        }

        if shifted {
            self.m_gui.m_painter.popOrigin();
        }

        let measured: Option<&mut Row> = self.m_flows.last_mut().and_then(|(_, flow)| flow.m_rows.get_mut(&row));
        if let Some(state) = measured {
            state.m_height = content.y;
            state.m_width = drawn.w;
            state.m_top = place.y;
            state.m_index = entry.m_index;
            if state.m_offset.rest() {
                state.m_hop = 0.0;
            }
        }
        result
    }

    // where a row of the innermost flow stands this frame, joining with motion when the flow drew last frame
    // and hopping from where it was while a shuffle is armed
    fn enter(&mut self, row: Id, place: Rect) -> Entry {
        let clock: Clock = self.m_gui.m_clock.of(Part::Sections);
        let hops: Clock = self.m_gui.m_clock.of(Part::Shuffle);
        let Some((_, flow)) = self.m_flows.last_mut() else {
            return Entry::default();
        };

        let index: usize = flow.m_seen.len() - 1;
        let animate: bool = flow.joins();
        let armed: bool = flow.armed();
        let container: Option<Id> = flow.container();
        if !flow.m_rows.contains_key(&row) {
            flow.arrive();
        }

        let state: &mut Row = flow.m_rows.entry(row).or_insert_with(|| {
            let start: f32 = if animate { 0.0 } else { 1.0 };
            let mut fresh: Row = Row {
                m_payout: Motion::at(start, &clock),
                m_light: Motion::at(start, &clock),
                m_offset: Motion::at(0.0, &clock),
                m_top: place.y,
                ..Row::default()
            };
            fresh.m_payout.reel(1.0, clock.payout(place.w, 1.0), &clock);

            fresh.m_light.reel(1.0, clock.light(), &clock);
            fresh
        });

        state.m_container = container;

        let jump: f32 = state.m_top - place.y;
        if armed && jump.abs() >= clock.tokens().solver.rest {
            state.m_offset.offsetBy(jump, &hops);
            state.m_offset.reel(0.0, hops.glide(spring::extent(state.m_width, state.m_height)), &hops);

            state.m_hop = state.m_offset.sample(&clock).abs();
        }

        state.m_payout.retune(clock.payout(spring::extent(state.m_width, state.m_height), state.m_height));

        let offset: f32 = state.m_offset.sample(&clock);
        let hop: f32 = if state.m_hop > 0.0 {
            (offset.abs() / state.m_hop).min(1.0)
        } else {
            0.0
        };
        let entry: Entry = Entry {
            m_paid: state.m_payout.light(&clock),
            m_light: state.m_light.light(&clock),
            m_offset: offset,
            m_hop: hop,
            m_full: state.m_height,
            m_index: index,
        };
        let moving: bool = !(state.m_payout.rest() && state.m_light.rest() && state.m_offset.rest());
        self.m_gui.m_moving |= moving;
        entry
    }

    // open from room ghost left
    pub(super) fn back(&self, ghost: &Ghost, container: Option<Id>) -> Row {
        let clock: &Clock = &self.m_gui.m_clock;
        let mut row: Row = Row {
            m_height: ghost.m_height,
            m_top: ghost.m_top,
            m_payout: ghost.m_payout,
            m_light: Motion::at(0.0, clock),
            m_offset: Motion::at(0.0, clock),
            m_container: container,
            ..Row::default()
        };
        row.m_payout.reel(1.0, clock.payout(ghost.m_height, ghost.m_height), clock);

        row.m_light.reel(1.0, clock.light(), clock);
        row
    }
}
