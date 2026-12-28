use super::Motion;
use crate::context::Id;
use crate::paint::Snapshot;
use trellis_core::{FxHashMap, FxHashSet};

// frames a shuffle stays armed, the frame that moved the rows and the one that draws them moved
pub(crate) const ARMED_FRAMES: u8 = 2;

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
}

impl Flow {
    // a flow drawn last frame animates rows that join it, a new one shows them at once
    pub(crate) fn begin(&mut self, frame: u64) {
        self.m_live = self.m_frame + 1 == frame && !self.m_order.is_empty();
        self.m_frame = frame;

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

    // forgets rows that left and ghosts that came back or went dark, and keeps this frame's order
    pub(crate) fn end(&mut self) {
        let seen: &FxHashSet<Id> = &self.m_marked;
        self.m_ghosts.retain(|ghost| !seen.contains(&ghost.m_key) && !ghost.m_payout.dark());

        self.m_rows.retain(|key, _| seen.contains(key));

        std::mem::swap(&mut self.m_order, &mut self.m_seen);

        self.m_armed = self.m_armed.saturating_sub(1);
    }
}
