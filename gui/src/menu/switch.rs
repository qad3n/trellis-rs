use crate::motion::{Clock, Motion, Profile};
use trellis_core::Vec2;
use trellis_core::math::{Rect, spring};

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Switch {
    m_incoming: Motion,
    m_outgoing: Motion,
    m_previous: Option<usize>,
}

impl Switch {
    // switch back resume old light
    pub(crate) fn note(&mut self, from: usize, to: usize, clock: &Clock) {
        if from == to {
            return;
        }

        let incoming: Motion = if self.m_previous.is_some() {
            self.m_incoming
        } else {
            Motion::at(1.0, clock)
        };
        let returns: bool = self.m_previous == Some(to) && !self.m_outgoing.dark();
        self.m_incoming = if returns {
            self.m_outgoing
        } else {
            Motion::at(0.0, clock)
        };
        self.m_outgoing = incoming;

        self.m_incoming.reel(1.0, clock.light(), clock);

        self.m_outgoing.vent(0.0, clock.light(), clock);

        self.m_previous = Some(from);
    }

    pub(crate) fn incoming(&mut self, clock: &Clock) -> f32 {
        if self.m_previous.is_none() {
            return 1.0;
        }

        self.m_incoming.light(clock)
    }

    pub(crate) fn outgoing(&mut self, current: usize, clock: &Clock) -> Option<(usize, f32)> {
        let light: f32 = self.m_outgoing.light(clock);
        self.m_previous.filter(|previous| *previous != current && light > 0.0).map(|previous| (previous, light))
    }

    pub(crate) fn rest(&self) -> bool { self.m_incoming.rest() && self.m_outgoing.rest() }
}

#[derive(Clone, Copy, Debug, Default)]
struct Glide {
    m_x: Motion,
    m_y: Motion,
}

impl Glide {
    fn at(place: Vec2, clock: &Clock) -> Self {
        Self { m_x: Motion::at(place.x, clock), m_y: Motion::at(place.y, clock) }
    }

    fn sample(&mut self, clock: &Clock) -> Vec2 { Vec2::new(self.m_x.sample(clock), self.m_y.sample(clock)) }

    fn rest(&self) -> bool { self.m_x.rest() && self.m_y.rest() }

    fn home(&mut self, profile: Profile, clock: &Clock) {
        self.m_x.reel(0.0, profile, clock);

        self.m_y.reel(0.0, profile, clock);
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Move {
    m_target: Vec2,
    m_offset: Glide,
    m_span: f32,
    // true when next glide glow
    m_armed: Option<bool>,
}

impl Move {
    pub(crate) fn new(target: Vec2, clock: &Clock) -> Self {
        Self { m_target: target, m_offset: Glide::at(Vec2::ZERO, clock), m_span: 0.0, m_armed: None }
    }

    pub(crate) fn arm(&mut self, hops: bool) { self.m_armed = Some(hops); }

    pub(crate) fn rest(&self) -> bool { self.m_offset.rest() }

    pub(crate) fn show(&mut self, target: Rect, clock: &Clock) -> Vec2 {
        if let Some(hops) = self.m_armed.take() {
            self.glide(target, hops, clock);
        }
        self.m_target = target.pos();
        target.pos() + self.m_offset.sample(clock)
    }

    pub(crate) fn glow(&mut self, clock: &Clock) -> f32 {
        if self.m_span <= 0.0 {
            return 0.0;
        }

        if self.rest() {
            self.m_span = 0.0;
            return 0.0;
        }

        (self.m_offset.sample(clock).length() / self.m_span).clamp(0.0, 1.0)
    }

    fn glide(&mut self, target: Rect, hops: bool, clock: &Clock) {
        let jump: Vec2 = self.m_target - target.pos();
        let rest: f32 = clock.tokens().solver.rest;
        if jump.abs().max_element() < rest {
            return;
        }

        self.m_offset.m_x.offsetBy(jump.x, clock);

        self.m_offset.m_y.offsetBy(jump.y, clock);

        self.m_offset.home(clock.glide(spring::extent(target.w, target.h)), clock);

        if hops && jump.x.abs() >= rest {
            self.m_span = self.m_offset.sample(clock).length();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::Prefs;
    use crate::theme::Tokens;

    const FRAME: f64 = 1.0 / 60.0;
    const BLOCK: Rect = Rect::new(100.0, 100.0, 340.0, 200.0);

    fn clock(frame: u32) -> Clock {
        let mut clock: Clock = Clock::default();
        for index in 0..=frame {
            clock.sync(f64::from(index) * FRAME, Tokens::default(), Prefs::new(), false);
        }
        clock
    }

    #[test]
    fn switchingBackPicksUpTheOldLight() {
        let mut switch: Switch = Switch::default();
        assert_eq!(switch.incoming(&clock(0)), 1.0);

        switch.note(0, 1, &clock(0));

        let later: Clock = clock(2);
        let (previous, left): (usize, f32) = switch.outgoing(1, &later).unwrap();
        assert_eq!(previous, 0);

        assert!(left > 0.0 && left < 1.0);

        switch.note(1, 0, &later);

        assert_eq!(switch.incoming(&later), left);
        assert_eq!(switch.outgoing(0, &later).unwrap().0, 1);
        assert_eq!(switch.outgoing(0, &clock(120)), None);
    }

    #[test]
    fn anArmedBlockGlidesFromItsOldPlaceAndGlows() {
        let mut shuffle: Move = Move::new(BLOCK.pos(), &clock(0));
        let next: Rect = BLOCK.translated(Vec2::new(352.0, 40.0));

        shuffle.arm(true);

        assert_eq!(shuffle.show(next, &clock(0)), BLOCK.pos());
        assert_eq!(shuffle.glow(&clock(0)), 1.0);

        let later: Clock = clock(6);
        let shown: Vec2 = shuffle.show(next, &later);
        assert!(shown.x > BLOCK.x && shuffle.glow(&later) < 1.0);

        assert_eq!(shuffle.show(next, &clock(240)), next.pos());
        assert_eq!(shuffle.glow(&clock(240)), 0.0);
    }

    #[test]
    fn anUnarmedBlockFollowsItsTarget() {
        let mut shuffle: Move = Move::new(BLOCK.pos(), &clock(0));
        let next: Rect = BLOCK.translated(Vec2::new(0.0, 40.0));
        assert_eq!(shuffle.show(next, &clock(1)), next.pos());
    }
}
