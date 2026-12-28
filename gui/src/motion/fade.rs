use super::{Clock, Motion, Profile};

// how a light comes and goes, by what took it away
pub struct Fade;

impl Fade {
    // the person took it away so it is cut fast
    pub fn cut(light: &mut Motion, on: bool, clock: &Clock) -> f32 {
        Self::drive(light, on, clock.light(), clock.light(), clock)
    }

    // the system let it go so it fades over the size of what it lit
    pub fn release(light: &mut Motion, on: bool, extent: f32, clock: &Clock) -> f32 {
        Self::drive(light, on, clock.light(), clock.release(extent), clock)
    }

    // window and sheet edges light over their own size both ways
    pub fn frame(light: &mut Motion, on: bool, extent: f32, clock: &Clock) -> f32 {
        let profile: Profile = clock.frameLight(extent);
        Self::drive(light, on, profile, profile, clock)
    }

    // an occlusion flickers so it only dims to the level once the change outlasts a reading fixation
    pub fn settle(light: &mut Motion, on: bool, level: f32, clock: &Clock) -> f32 {
        if on {
            light.reel(1.0, clock.light(), clock);
        } else {
            light.ventAfter(level, clock.light(), clock.fixation(), clock);
        }
        light.light(clock)
    }

    // a light that starts full, holds for the given seconds and then releases
    pub fn spawn(hold: f32, extent: f32, clock: &Clock) -> Motion {
        let mut light: Motion = Motion::at(1.0, clock);
        light.ventAfter(0.0, clock.release(extent), hold, clock);
        light
    }

    fn drive(light: &mut Motion, on: bool, rising: Profile, falling: Profile, clock: &Clock) -> f32 {
        if on {
            light.reel(1.0, rising, clock);
        } else {
            light.vent(0.0, falling, clock);
        }
        light.light(clock)
    }
}
