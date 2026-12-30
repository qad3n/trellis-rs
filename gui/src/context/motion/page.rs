use super::Fading;
use crate::context::{Id, Ui};
use crate::motion::{Clock, Fade, Motion, Part};
use crate::paint::{Snapshot, Tape};
use std::hash::Hash;
use trellis_core::Vec2;
use trellis_core::math::Rect;

// the page a switch showed last and the ghost of the one before
#[derive(Clone, Debug, Default)]
struct Page {
    m_key: Option<Id>,
    m_incoming: Motion,
    m_left: Option<Id>,
    m_ghost: Option<Fading>,
}

// a page begun and not ended yet
#[derive(Debug)]
#[must_use]
pub struct OpenPage {
    m_key: Id,
    m_tape: Tape,
    m_alpha: f32,
}

impl Page {
    // starts the way to another page, one still fading carries on from its light
    fn turn(&mut self, to: Id, snapshot: Option<Snapshot>, clock: &Clock) {
        let ghost: Option<Fading> = self.m_ghost.take().filter(|_| self.m_left == Some(to));
        let incoming: Motion = ghost.map_or_else(|| Motion::at(0.0, clock), |ghost| ghost.m_light);
        let leaving: Motion = std::mem::replace(&mut self.m_incoming, incoming);

        self.m_ghost = snapshot.map(|snapshot| Fading::new(snapshot, leaving, clock.light(), clock));
        self.m_left = self.m_key;
    }
}

impl Ui<'_> {
    // a page of a switch such as a tab body, the one it replaced fading out as a ghost below it that never
    // takes input while the new one fades in
    pub fn page<R>(&mut self, id: Id, key: impl Hash, add: impl FnOnce(&mut Self) -> R) -> R {
        let open: OpenPage = self.beginPage(id, key);
        let result: R = add(self);

        self.endPage(open);
        result
    }

    pub fn beginPage(&mut self, id: Id, key: impl Hash) -> OpenPage {
        self.flushItem();

        let current: Id = id.with(key);
        let mut page: Page = std::mem::take(self.state::<Page>(id));
        let clock: Clock = self.m_gui.m_clock.of(Part::Tabs);
        match page.m_key {
            None => page.m_incoming = Motion::at(1.0, &clock),

            Some(last) if last != current => {
                let snapshot: Option<Snapshot> = self.m_gui.m_painter.lost(last);
                page.turn(current, snapshot, &clock);
            }

            Some(_) => {}
        }
        page.m_key = Some(current);
        if let Some(ghost) = &mut page.m_ghost {
            let alpha: f32 = ghost.alpha(&clock);

            self.m_gui.m_moving |= !ghost.m_light.rest();

            // page size may change between pages
            let origin: Vec2 = self.m_gui.m_painter.origin();
            let room: Option<Rect> = self.m_gui.m_painter.clip().map(|clip| clip.translated(-origin));
            self.m_gui.m_painter.replay(&ghost.m_snapshot, alpha, Vec2::ZERO, room);

            if ghost.m_light.dark() {
                page.m_ghost = None;
            }
        }

        let incoming: f32 = Fade::cut(&mut page.m_incoming, true, &clock);

        self.m_gui.m_moving |= !page.m_incoming.rest();

        *self.state::<Page>(id) = page;

        let previous: f32 = self.m_gui.m_painter.alpha();
        self.m_gui.m_painter.setAlpha(previous * incoming);

        OpenPage { m_key: current, m_tape: self.m_gui.m_painter.startTape(), m_alpha: previous }
    }

    pub fn endPage(&mut self, open: OpenPage) {
        self.flushItem();

        self.m_gui.m_painter.endTape(open.m_key, open.m_tape);
        self.m_gui.m_painter.setAlpha(open.m_alpha);
    }
}
