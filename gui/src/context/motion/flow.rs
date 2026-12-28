use crate::context::{Id, Ui};
use crate::motion::flow::{ARMED_FRAMES, Ghost, Row};
use crate::motion::{Clock, Flow, Motion, Part};
use std::hash::Hash;
use trellis_core::Vec2;
use trellis_core::math::{Rect, spring};

impl Ui<'_> {
    // a container whose rows from present appear, leave and hop to new places with motion
    pub fn flow<R>(&mut self, key: impl Hash, add: impl FnOnce(&mut Self) -> R) -> R { self.flowRows(key, false, add) }

    // bulk flow settle at once on big change
    pub(crate) fn flowRows<R>(&mut self, key: impl Hash, bulk: bool, add: impl FnOnce(&mut Self) -> R) -> R {
        self.flushItem();

        let id: Id = self.makeId(("flow", key));
        let frame: u64 = self.m_gui.m_storage.frame();
        let mut flow: Flow = std::mem::take(self.state::<Flow>(id));
        flow.m_bulk = bulk;

        flow.begin(frame);

        self.m_flows.push((id, flow));

        let result: R = add(self);

        self.flushItem();
        let Some((_, mut flow)) = self.m_flows.pop() else {
            return result;
        };

        let tail: usize = flow.m_cursor;
        let end: usize = flow.m_order.len();
        self.leave(&mut flow, tail..end);
        while let Some(index) = flow.nextGhost().or_else(|| flow.m_ghosts.iter().position(|ghost| !ghost.m_emitted)) {
            self.emitGhost(&mut flow, index);
        }
        flow.end(&self.m_gui.m_clock);

        *self.state::<Flow>(id) = flow;
        result
    }

    // the next shuffle of the innermost flow hops its rows from where they were
    pub fn shuffled(&mut self) {
        if let Some((_, flow)) = self.m_flows.last_mut() {
            flow.m_armed = ARMED_FRAMES;
        }
    }

    // one row of the innermost flow, paid out and lit when it joins, collapsed and faded when it leaves
    pub fn present<R>(&mut self, key: impl Hash, add: impl FnOnce(&mut Self) -> R) -> R {
        self.flushItem();
        let Some((id, mut flow)) = self.m_flows.pop() else {
            return self.vertical(add);
        };

        let row: Id = id.with(key);
        if !flow.mark(row) {
            self.m_flows.push((id, flow));
            return self.vertical(add);
        }

        if let Some(old) = flow.m_rows.get(&row).map(|known| known.m_index) {
            let skipped: std::ops::Range<usize> = flow.skipped(old);
            if !flow.armed() {
                self.leave(&mut flow, skipped);
            }
        }

        if let Some(ghost) = flow.adopt(row) {
            let returned: Row = self.back(&ghost, flow.container());
            flow.m_rows.insert(row, returned);

            flow.arrive();
        }

        while let Some(index) = flow.nextGhost() {
            self.emitGhost(&mut flow, index);
        }
        flow.m_emitted = Some(row);

        self.m_flows.push((id, flow));
        self.drawRow(row, add)
    }

    // ghosts every old row in the range that was not seen, which left this frame
    fn leave(&mut self, flow: &mut Flow, range: std::ops::Range<usize>) {
        let clock: Clock = self.m_gui.m_clock.of(Part::Sections);
        for index in range {
            let Some(key) = flow.m_order.get(index).copied() else {
                break;
            };

            if flow.seen(key) || flow.ghosted(key) {
                continue;
            }

            let Some(state) = flow.m_rows.get(&key).copied().filter(|state| flow.lingers(state)) else {
                continue;
            };

            let mut payout: Motion = state.m_payout;
            payout.vent(0.0, clock.payout(spring::extent(state.m_width, state.m_height), state.m_height), &clock);
            flow.m_ghosts.push(Ghost {
                m_key: key,
                m_after: flow.m_emitted,
                m_height: state.m_height,
                m_top: state.m_top,
                m_payout: payout,
                m_snapshot: self.m_gui.m_painter.lost(key),
                m_emitted: false,
            });
        }
    }

    // keeps a left row's shrinking room and replays its last look there
    fn emitGhost(&mut self, flow: &mut Flow, index: usize) {
        let clock: Clock = self.m_gui.m_clock;
        let Some(ghost) = flow.m_ghosts.get_mut(index) else {
            return;
        };

        ghost.m_emitted = true;
        flow.m_emitted = Some(ghost.m_key);

        let paid: f32 = ghost.m_payout.light(&clock);

        self.m_gui.m_moving |= !ghost.m_payout.rest();

        let place: Rect = self.available();
        let height: f32 = ghost.m_height * paid;
        if let Some(snapshot) = &ghost.m_snapshot {
            let clip: Rect = Rect::new(place.x, place.y, place.w, height);
            self.m_gui.m_painter.replay(snapshot, paid, Vec2::new(0.0, place.y - ghost.m_top), Some(clip));
        }

        let gap: f32 = self.region().gap();
        self.region().advance((ghost.m_height + gap) * paid);

        self.m_unsettled -= (ghost.m_height + gap) * paid;
    }
}
