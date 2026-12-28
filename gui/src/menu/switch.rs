use crate::context::Id;
use crate::motion::{Clock, Motion, Profile};
use trellis_core::Vec2;
use trellis_core::math::{Rect, spring};

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Switch {
    m_incoming: Motion,
    m_outgoing: Motion,
    m_trigger: Vec2,
    m_previous: Option<usize>,
    m_generation: u64,
    m_start: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Wave {
    m_key: (Id, u64),
    m_trigger: Vec2,
    m_start: u64,
    m_live: bool,
    m_width: f32,
}

impl Wave {
    // the inner wave wins a tie
    pub(crate) fn latest(outer: Option<Self>, inner: Option<Self>) -> Option<Self> {
        [outer, inner].into_iter().flatten().max_by_key(|wave| wave.m_start)
    }
}

impl Switch {
    // switching back resumes the old light
    pub(crate) fn note(&mut self, from: usize, to: usize, trigger: Vec2, clock: &Clock) {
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

        self.m_trigger = trigger;
        self.m_previous = Some(from);
        self.m_generation += 1;
        self.m_start = clock.step();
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

    // none before the first switch
    pub(crate) fn wave(&self, id: Id, width: f32) -> Option<Wave> {
        self.m_previous.map(|_| Wave {
            m_key: (id, self.m_generation),
            m_trigger: self.m_trigger,
            m_start: self.m_start,
            m_live: !self.m_incoming.rest(),
            m_width: width.max(1.0),
        })
    }
}

// a pair of motions for a place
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

    fn home(&mut self, profile: Profile, delay: f32, clock: &Clock) {
        self.m_x.reelAfter(0.0, profile, delay, clock);

        self.m_y.reelAfter(0.0, profile, delay, clock);
    }
}

// how one block lights up after a switch
#[derive(Clone, Copy, Debug)]
pub(crate) struct Entry {
    m_light: Motion,
    m_offset: Glide,
    m_key: Option<(Id, u64)>,
}

impl Entry {
    pub(crate) fn new(clock: &Clock) -> Self {
        Self { m_light: Motion::at(1.0, clock), m_offset: Glide::at(Vec2::ZERO, clock), m_key: None }
    }

    pub(crate) fn rest(&self) -> bool { self.m_light.rest() && self.m_offset.rest() }

    pub(crate) fn sample(&mut self, wave: &Wave, rect: Rect, clock: &Clock) -> (f32, Vec2) {
        if self.m_key != Some(wave.m_key) {
            self.m_key = Some(wave.m_key);

            if wave.m_live {
                self.launch(wave, rect, clock);
            }
        }
        (self.m_light.light(clock), self.m_offset.sample(clock))
    }

    // blocks further from the click start later
    fn launch(&mut self, wave: &Wave, rect: Rect, clock: &Clock) {
        let toward: Vec2 = wave.m_trigger - rect.center();
        let body: Profile = clock.body(spring::extent(rect.w, rect.h), 1.0);
        let elapsed: f32 = (clock.step() - wave.m_start) as f32 * clock.seconds();
        let travel: f32 = toward.length() / wave.m_width * spring::halfRise(body.m_omega, body.m_damping);
        let delay: f32 = (travel - elapsed).max(0.0);
        if self.rest() {
            self.m_light = Motion::at(0.0, clock);
            self.m_offset = Glide::at(toward * clock.tokens().stretch, clock);
        }

        self.m_light.reelAfter(1.0, clock.light(), delay, clock);

        self.m_offset.home(body, delay, clock);
    }
}

// where a block sits while its page shuffles
#[derive(Clone, Copy, Debug)]
pub(crate) struct Move {
    m_target: Vec2,
    m_offset: Glide,
    m_span: f32,
    // true when the next glide glows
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

        self.m_offset.home(clock.glide(spring::extent(target.w, target.h)), 0.0, clock);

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

        switch.note(0, 1, Vec2::ZERO, &clock(0));

        let later: Clock = clock(2);
        let (previous, left): (usize, f32) = switch.outgoing(1, &later).unwrap();
        assert_eq!(previous, 0);

        assert!(left > 0.0 && left < 1.0);

        switch.note(1, 0, Vec2::ZERO, &later);

        assert_eq!(switch.incoming(&later), left);
        assert_eq!(switch.outgoing(0, &later).unwrap().0, 1);
        assert_eq!(switch.outgoing(0, &clock(120)), None);
    }

    #[test]
    fn blocksFurtherFromTheClickLightLater() {
        let mut switch: Switch = Switch::default();
        switch.note(0, 1, Vec2::ZERO, &clock(0));

        let wave: Wave = switch.wave(Id::ROOT, 700.0).unwrap();
        let far: Rect = BLOCK.translated(Vec2::new(600.0, 500.0));
        let (mut near, mut distant): (Entry, Entry) = (Entry::new(&clock(0)), Entry::new(&clock(0)));
        near.sample(&wave, BLOCK, &clock(0));

        assert_eq!(distant.sample(&wave, far, &clock(0)).0, 0.0);

        let later: Clock = clock(6);
        assert!(near.sample(&wave, BLOCK, &later).0 > distant.sample(&wave, far, &later).0);

        assert_eq!(distant.sample(&wave, far, &clock(240)), (1.0, Vec2::ZERO));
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
