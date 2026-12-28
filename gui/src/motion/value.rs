use super::{Clock, Profile};
use trellis_core::math::{lerp, spring};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Rest,
    Reel,
    Vent,
}

// one animated number that springs toward a goal or vents away at constant acceleration
// on the clock's fixed steps and reads blended between the last two
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    m_position: f32,
    m_previous: f32,
    m_velocity: f32,
    m_goal: f32,
    m_omega: f32,
    m_damping: f32,
    m_vent: f32,
    m_rest: f32,
    m_step: u64,
    m_hold: u64,
    m_phase: Phase,
    m_endStop: bool,
}

impl Motion {
    pub fn at(value: f32, clock: &Clock) -> Self {
        Self { m_position: value, m_previous: value, m_goal: value, m_step: clock.step(), ..Self::default() }
    }

    pub fn goal(&self) -> f32 { self.m_goal }

    pub fn velocity(&self) -> f32 { self.m_velocity }

    pub fn phase(&self) -> Phase { self.m_phase }

    pub fn rest(&self) -> bool { self.m_phase == Phase::Rest }

    // at rest on nothing, so whatever it lit can stop drawing
    pub fn dark(&self) -> bool { self.rest() && self.m_goal <= 0.0 && self.m_position <= 0.0 }

    // true while a delayed start still holds it in place
    pub fn delayed(&self, clock: &Clock) -> bool { !self.rest() && clock.step() < self.m_hold }

    pub fn sample(&mut self, clock: &Clock) -> f32 {
        self.advance(clock);

        if self.rest() {
            return self.m_position;
        }

        lerp(self.m_previous, self.m_position, clock.blend())
    }

    // the value clamped to 0 to 1 for alpha and highlight
    pub fn light(&mut self, clock: &Clock) -> f32 { self.sample(clock).clamp(0.0, 1.0) }

    // jumps to the value with no motion
    pub fn snap(&mut self, value: f32, clock: &Clock) { *self = Self::at(value, clock); }

    pub fn reel(&mut self, goal: f32, profile: Profile, clock: &Clock) { self.reelAfter(goal, profile, 0.0, clock); }

    pub fn reelAfter(&mut self, goal: f32, profile: Profile, delay: f32, clock: &Clock) {
        if profile.m_instant {
            self.snap(goal, clock);
            return;
        }

        self.advance(clock);

        if self.m_phase == Phase::Reel && self.m_goal == goal {
            self.retune(profile);
            return;
        }

        if self.rest() && self.m_position == goal {
            return;
        }

        self.retune(profile);

        self.m_goal = goal;
        self.m_phase = Phase::Reel;
        self.m_hold = clock.holdUntil(delay);
    }

    pub fn vent(&mut self, goal: f32, profile: Profile, clock: &Clock) { self.ventAfter(goal, profile, 0.0, clock); }

    // a vent already pending keeps its first release step
    pub fn ventAfter(&mut self, goal: f32, profile: Profile, delay: f32, clock: &Clock) {
        if profile.m_instant {
            self.snap(goal, clock);
            return;
        }

        self.advance(clock);

        let pending: bool = self.m_phase == Phase::Vent && self.m_goal == goal;
        let still: bool = self.rest() && self.m_position == goal;
        if pending || still {
            return;
        }

        self.retune(profile);

        self.m_goal = goal;
        self.m_hold = clock.holdUntil(delay);
        self.m_phase = Phase::Vent;
    }

    // changes how it moves in flight without a jump
    pub fn retune(&mut self, profile: Profile) {
        self.m_omega = profile.m_omega;
        self.m_damping = profile.m_damping;
        self.m_vent = profile.m_vent;
        self.m_rest = profile.m_rest;
        self.m_endStop = profile.m_endStop;
    }

    // moves where it is and was by the same amount so the motion carries on from there
    pub fn offsetBy(&mut self, delta: f32, clock: &Clock) {
        self.advance(clock);

        self.m_position += delta;
        self.m_previous += delta;
    }

    fn advance(&mut self, clock: &Clock) {
        let now: u64 = clock.step();
        if now <= self.m_step {
            return;
        }

        let first: u64 = self.m_step;
        let pending: u64 = now - first;

        self.m_step = now;

        if self.rest() {
            self.m_previous = self.m_position;
            return;
        }

        if pending > clock.maxSteps() {
            self.land();
            return;
        }

        let step: f32 = clock.seconds();
        for i in 1..=pending {
            self.m_previous = self.m_position;

            if first + i <= self.m_hold {
                continue;
            }

            if self.integrate(step) {
                return;
            }
        }
    }

    fn integrate(&mut self, step: f32) -> bool {
        if self.m_phase == Phase::Vent {
            let landed: bool =
                spring::ventStep(&mut self.m_position, &mut self.m_velocity, self.m_goal, self.m_vent, step);
            if landed {
                self.land();
            }
            return landed;
        }

        let before: f32 = self.m_position - self.m_goal;

        spring::springStep(&mut self.m_position, &mut self.m_velocity, self.m_goal, self.m_omega, self.m_damping, step);

        let after: f32 = self.m_position - self.m_goal;
        let crossed: bool = self.m_endStop && before * after <= 0.0 && before != 0.0;
        let near: bool = after.abs() < self.m_rest && self.m_velocity.abs() < self.m_rest * self.m_omega;
        if crossed || near {
            self.land();
            return true;
        }

        false
    }

    fn land(&mut self) {
        self.m_position = self.m_goal;
        self.m_previous = self.m_goal;
        self.m_velocity = 0.0;
        self.m_hold = 0;
        self.m_phase = Phase::Rest;
    }
}
