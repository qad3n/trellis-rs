use super::{Part, Prefs, Profile};
use crate::theme::{Load, Tokens};
use trellis_core::math::spring;

// one window's fixed step clock and the profiles its preferences and tokens give this frame
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clock {
    m_step: u64,
    m_blend: f32,
    m_spare: f32,
    m_last: Option<f64>,
    m_tokens: Tokens,
    m_prefs: Prefs,
    m_snap: bool,
    m_cable: f32,
    m_anchor: f32,
    m_vent: f32,
    m_lightVent: f32,
}

impl Clock {
    // runs the fixed steps the time since the last frame holds, catching up at most the solver's limit
    pub fn sync(&mut self, now: f64, tokens: Tokens, prefs: Prefs, snap: bool) {
        let elapsed: f32 = self.m_last.map_or(0.0, |last| (now - last) as f32);

        self.m_last = Some(now);

        self.tune(tokens, prefs, snap);

        let seconds: f32 = self.seconds();

        self.m_spare += elapsed.clamp(0.0, tokens.solver.catch_up);

        let steps: u64 = (self.m_spare / seconds) as u64;
        self.m_spare -= steps as f32 * seconds;
        self.m_step += steps;
        self.m_blend = self.m_spare / seconds;
    }

    fn tune(&mut self, tokens: Tokens, prefs: Prefs, snap: bool) {
        self.m_tokens = tokens;
        self.m_prefs = prefs.clamped();
        self.m_snap = snap;
        self.m_cable = spring::dampingFor(tokens.stretch);
        self.m_anchor = spring::settleOmega(tokens.anchor.settle, self.m_cable);
        self.m_vent = spring::ventAcceleration(tokens.anchor.extent, tokens.anchor.vent);
        self.m_lightVent = spring::ventAcceleration(tokens.light.extent, tokens.light.vent);
    }

    pub fn step(&self) -> u64 { self.m_step }

    // how far between the last two steps this frame lands
    pub fn blend(&self) -> f32 { self.m_blend }

    // seconds one solver step covers
    pub fn seconds(&self) -> f32 { self.m_tokens.solver.step }

    pub fn tokens(&self) -> &Tokens { &self.m_tokens }

    pub fn prefs(&self) -> Prefs { self.m_prefs }

    // the same clock with every motion instant while the part is off
    pub fn of(&self, part: Part) -> Self { Self { m_snap: self.m_snap || !self.m_prefs.allows(part), ..*self } }

    // a frame that waited longer than this lands every motion
    pub fn maxSteps(&self) -> u64 { (self.m_tokens.solver.catch_up / self.seconds()) as u64 }

    pub(crate) fn holdUntil(&self, delay: f32) -> u64 {
        if delay <= 0.0 {
            return 0;
        }

        self.m_step + (delay / self.seconds()) as u64
    }

    // false when animation is off or a headless run snaps
    pub fn animates(&self) -> bool { self.m_prefs.m_on && !self.m_snap }

    // reduced motion stops bodies moving while light still fades
    pub fn moves(&self) -> bool { self.animates() && !self.m_prefs.m_reduced }

    pub fn fixation(&self) -> f32 { self.m_tokens.fixation.seconds }

    // blocks, rows and panels, slower as they grow
    pub fn body(&self, extent: f32, unit: f32) -> Profile {
        let omega: f32 = spring::massOmega(self.m_anchor, self.m_tokens.anchor.extent, extent);
        self.cable(omega, unit, false)
    }

    // reveals and slides with an end stop so no tail crawls below a pixel a frame
    pub fn payout(&self, extent: f32, span: f32) -> Profile { self.cable(self.land(extent), span, true) }

    pub fn glide(&self, extent: f32) -> Profile { self.cable(self.land(extent), 1.0, true) }

    // things that follow the pointer
    pub fn hand(&self, unit: f32) -> Profile {
        let unit: f32 = unit.max(1.0);
        let speed: f32 = self.m_prefs.m_speed;
        Profile {
            m_omega: self.m_anchor * speed,
            m_damping: 1.0,
            m_vent: self.m_vent * speed * speed / unit,
            m_rest: self.m_tokens.solver.rest / unit,
            m_endStop: false,
            m_instant: !self.moves(),
        }
    }

    // alpha and highlight
    pub fn light(&self) -> Profile { self.lightOver(self.m_tokens.light.extent) }

    // a system dismissal fades over the size of what it lit
    pub fn release(&self, extent: f32) -> Profile { self.lightOver(extent.max(self.m_tokens.light.extent)) }

    // window and sheet light grows its time with the cube root of their size
    pub fn frameLight(&self, extent: f32) -> Profile {
        let anchor: Load = self.m_tokens.anchor;
        let speed: f32 = self.m_prefs.m_speed;
        let seconds: f32 = spring::frameSeconds(anchor.vent, anchor.extent, extent) / speed;
        Profile {
            m_omega: (self.m_anchor * speed).min(spring::criticalOmega(seconds)),
            m_damping: 1.0,
            m_vent: spring::ventAcceleration(1.0, seconds),
            m_rest: self.m_tokens.solver.rest_light,
            m_endStop: false,
            m_instant: !self.animates(),
        }
    }

    // seconds a release over the given size takes, 0 when nothing animates
    pub fn releaseSeconds(&self, extent: f32) -> f32 {
        if !self.animates() {
            return 0.0;
        }

        let speed: f32 = self.m_prefs.m_speed;
        spring::ventSeconds(extent.max(self.m_tokens.light.extent), self.m_lightVent * speed * speed)
    }

    fn cable(&self, omega: f32, unit: f32, endStop: bool) -> Profile {
        let unit: f32 = unit.max(1.0);
        let speed: f32 = self.m_prefs.m_speed;
        Profile {
            m_omega: omega * speed,
            m_damping: self.m_cable,
            m_vent: self.m_vent * speed * speed / unit,
            m_rest: self.m_tokens.solver.rest / unit,
            m_endStop: endStop,
            m_instant: !self.moves(),
        }
    }

    fn lightOver(&self, span: f32) -> Profile {
        let speed: f32 = self.m_prefs.m_speed;
        Profile {
            m_omega: self.m_anchor * speed,
            m_damping: 1.0,
            m_vent: self.m_lightVent * speed * speed / span,
            m_rest: self.m_tokens.solver.rest_light,
            m_endStop: false,
            m_instant: !self.animates(),
        }
    }

    // reveals span the whole content so the square root mass law left them hanging
    fn land(&self, extent: f32) -> f32 {
        let anchor: Load = self.m_tokens.anchor;
        spring::settleOmega(spring::frameSeconds(anchor.settle, anchor.extent, extent), self.m_cable)
    }
}
