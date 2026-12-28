use super::{Clock, Motion};
use crate::context::Id;
use crate::paint::Snapshot;
use trellis_core::{FxHashMap, FxHashSet};

// frames a shuffle stays armed, the frame that moved the rows and the one that draws them moved
pub(crate) const ARMED_FRAMES: u8 = 2;

mod bulk {
    pub const FLOOR: usize = 4;
    pub const RATIO: f32 = 0.5;
}

// one row of a flow as it measured, entered and moved
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Row {
    pub(crate) m_height: f32,
    pub(crate) m_width: f32,
    pub(crate) m_top: f32,
    // place in last frame's order
    pub(crate) m_index: usize,
    pub(crate) m_payout: Motion,
    pub(crate) m_light: Motion,
    pub(crate) m_offset: Motion,
    pub(crate) m_hop: f32,
    // none outside a reveal
    pub(crate) m_container: Option<Id>,
}

// a row that left, keeping its room while that collapses and its last look while it fades
#[derive(Clone, Debug)]
pub(crate) struct Ghost {
    pub(crate) m_key: Id,
    pub(crate) m_after: Option<Id>,
    pub(crate) m_height: f32,
    pub(crate) m_top: f32,
    pub(crate) m_payout: Motion,
    pub(crate) m_snapshot: Option<Snapshot>,
    pub(crate) m_emitted: bool,
}

// the rows of one container between frames so they appear, leave and move with motion
#[derive(Clone, Debug, Default)]
pub(crate) struct Flow {
    pub(crate) m_rows: FxHashMap<Id, Row>,
    pub(crate) m_order: Vec<Id>,
    pub(crate) m_seen: Vec<Id>,
    pub(crate) m_marked: FxHashSet<Id>,
    pub(crate) m_ghosts: Vec<Ghost>,
    pub(crate) m_emitted: Option<Id>,
    pub(crate) m_cursor: usize,
    pub(crate) m_frame: u64,
    pub(crate) m_live: bool,
    pub(crate) m_armed: u8,
    // rows settle at once on big changes
    pub(crate) m_bulk: bool,
    m_known: bool,
    m_arrived: usize,
    // reveals running now
    m_open: Vec<Id>,
    m_entered: FxHashSet<Id>,
    m_before: FxHashSet<Id>,
}

impl Flow {
    // a flow drawn last frame animates rows that join it, a new one shows them at once
    pub(crate) fn begin(&mut self, frame: u64) {
        let steady: bool = self.m_known && self.m_frame + 1 == frame;
        self.m_live = steady && (self.m_bulk || !self.m_order.is_empty());
        self.m_frame = frame;
        self.m_known = true;
        self.m_arrived = 0;

        std::mem::swap(&mut self.m_before, &mut self.m_entered);

        self.m_entered.clear();

        if !steady {
            self.m_order.clear();

            self.m_ghosts.clear();

            self.m_before.clear();
        }

        self.m_seen.clear();

        self.m_marked.clear();

        self.m_emitted = None;
        self.m_cursor = 0;

        for ghost in &mut self.m_ghosts {
            ghost.m_emitted = false;
        }
    }

    pub(crate) fn armed(&self) -> bool { self.m_armed > 0 }

    pub(crate) fn seen(&self, key: Id) -> bool { self.m_marked.contains(&key) }

    // true the first time a key shows this frame
    pub(crate) fn mark(&mut self, key: Id) -> bool {
        if !self.m_marked.insert(key) {
            return false;
        }

        self.m_seen.push(key);
        true
    }

    pub(crate) fn ghosted(&self, key: Id) -> bool { self.m_ghosts.iter().any(|ghost| ghost.m_key == key) }

    // old rows passed over before one at the given old place and not yet seen, which left unless a shuffle moved them
    pub(crate) fn skipped(&mut self, old: usize) -> std::ops::Range<usize> {
        let start: usize = self.m_cursor.min(old);

        self.m_cursor = self.m_cursor.max(old + 1);
        start..old
    }

    // the next ghost waiting after the last emitted row
    pub(crate) fn nextGhost(&self) -> Option<usize> {
        self.m_ghosts.iter().position(|ghost| !ghost.m_emitted && ghost.m_after == self.m_emitted)
    }

    pub(crate) fn container(&self) -> Option<Id> { self.m_open.last().copied() }

    pub(crate) fn enter(&mut self, container: Id) {
        self.m_open.push(container);

        self.m_entered.insert(container);
    }

    pub(crate) fn exit(&mut self) { self.m_open.pop(); }

    // rows of a fresh reveal join at once
    pub(crate) fn joins(&self) -> bool {
        self.m_live && self.container().is_none_or(|container| self.m_before.contains(&container))
    }

    // rows leaving with their reveal leave no ghost
    pub(crate) fn lingers(&self, row: &Row) -> bool {
        row.m_container.is_none_or(|container| self.m_entered.contains(&container))
    }

    pub(crate) fn arrive(&mut self) { self.m_arrived += 1; }

    pub(crate) fn adopt(&mut self, key: Id) -> Option<Ghost> {
        let index: usize = self.m_ghosts.iter().position(|ghost| ghost.m_key == key && !ghost.m_emitted)?;
        Some(self.m_ghosts.remove(index))
    }

    fn flooded(&self) -> bool {
        let left: usize = self.m_order.iter().filter(|key| !self.seen(**key)).count();
        let changed: usize = self.m_arrived + left;
        let most: usize = self.m_order.len().max(self.m_seen.len());
        self.m_bulk && changed >= bulk::FLOOR && changed as f32 >= most as f32 * bulk::RATIO
    }

    // forgets rows that left and ghosts that came back or went dark, and keeps this frame's order
    pub(crate) fn end(&mut self, clock: &Clock) {
        if self.flooded() {
            self.m_ghosts.clear();

            for row in self.m_rows.values_mut() {
                row.m_payout.snap(1.0, clock);

                row.m_light.snap(1.0, clock);
            }
        }

        let seen: &FxHashSet<Id> = &self.m_marked;
        self.m_ghosts.retain(|ghost| !seen.contains(&ghost.m_key) && !ghost.m_payout.dark());

        self.m_rows.retain(|key, _| seen.contains(key));

        std::mem::swap(&mut self.m_order, &mut self.m_seen);

        self.m_armed = self.m_armed.saturating_sub(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(flow: &mut Flow, frame: u64, keys: std::ops::Range<u32>) {
        flow.begin(frame);
        for key in keys.map(Id::new) {
            flow.mark(key);
            if !flow.m_rows.contains_key(&key) {
                let start: f32 = if flow.joins() { 0.0 } else { 1.0 };
                flow.m_rows.insert(key, Row { m_payout: Motion::at(start, &Clock::default()), ..Row::default() });

                flow.arrive();
            }
        }
        flow.end(&Clock::default());
    }

    fn paid(flow: &mut Flow, key: u32) -> f32 {
        flow.m_rows.get_mut(&Id::new(key)).map_or(-1.0, |row| row.m_payout.sample(&Clock::default()))
    }

    #[test]
    fn aFewNewRowsPayOutAndMostNewRowsSettle() {
        let mut flow: Flow = Flow { m_bulk: true, ..Flow::default() };
        frame(&mut flow, 1, 0..4);

        assert_eq!(paid(&mut flow, 0), 1.0);

        frame(&mut flow, 2, 0..5);

        assert_eq!(paid(&mut flow, 4), 0.0);

        frame(&mut flow, 3, 0..12);

        assert_eq!((paid(&mut flow, 4), paid(&mut flow, 11)), (1.0, 1.0));
    }

    #[test]
    fn onlyBulkFlowsSettleTogether() {
        let mut flow: Flow = Flow::default();
        frame(&mut flow, 1, 0..1);
        frame(&mut flow, 2, 0..9);

        assert_eq!(paid(&mut flow, 8), 0.0);
    }

    #[test]
    fn rowsOfAFreshRevealShowAtOnceAndLeaveNoGhost() {
        let mut flow: Flow = Flow { m_bulk: true, ..Flow::default() };
        let reveal: Id = Id::new("reveal");

        flow.begin(1);
        flow.end(&Clock::default());

        flow.begin(2);
        flow.enter(reveal);

        assert!(!flow.joins());

        flow.exit();

        assert!(flow.joins());

        flow.end(&Clock::default());

        flow.begin(3);

        let row: Row = Row { m_container: Some(reveal), ..Row::default() };
        assert!(!flow.lingers(&row));

        flow.enter(reveal);

        assert!(flow.joins() && flow.lingers(&row));
    }
}
