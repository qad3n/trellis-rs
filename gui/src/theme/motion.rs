use super::within;
use crate::error::GuiError;
use serde::{Deserialize, Serialize};

mod limits {
    pub const EXTENT_MAX: f32 = 1024.0;
    pub const SECONDS_MAX: f32 = 30.0;
    pub const STEP_MIN: f32 = 1.0 / 2000.0;
    pub const STEP_MAX: f32 = 0.1;
    pub const STRETCH_MAX: f32 = 0.5;
    pub const REST_MAX: f32 = 8.0;
    pub const SHORTEST: f32 = 0.001;
}

// the trellis tuning
mod defaults {
    pub const EXTENT: f32 = 16.0;
    pub const SETTLE: f32 = 0.1;
    pub const VENT: f32 = 0.05;
    pub const LIGHT_VENT: f32 = 0.1;
    pub const STEP: f32 = 1.0 / 360.0;
    pub const CATCH_UP: f32 = 1.0;
    pub const REST: f32 = 0.5;
    // one step of an 8 bit channel doubled
    pub const REST_LIGHT: f32 = 1.0 / 510.0;
    pub const FIXATION: f32 = 0.225;
    pub const RADIUS: f32 = 4.0;
    pub const STRETCH: f32 = 0.02;
    pub const TIP: f32 = FIXATION;
    pub const TOAST: f32 = 5.0;
}

// the size one profile is tuned on, how long it takes to settle there and how long it takes to leave
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Load {
    pub extent: f32,
    pub settle: f32,
    pub vent: f32,
}

impl Load {
    fn validate(&self, name: &str) -> Result<(), GuiError> {
        within(&format!("{name}.extent"), self.extent, 1.0, limits::EXTENT_MAX)?;
        within(&format!("{name}.settle"), self.settle, limits::SHORTEST, limits::SECONDS_MAX)?;
        within(&format!("{name}.vent"), self.vent, limits::SHORTEST, limits::SECONDS_MAX)
    }
}

impl Default for Load {
    fn default() -> Self { Self { extent: defaults::EXTENT, settle: defaults::SETTLE, vent: defaults::VENT } }
}

// the fixed solver step, the most time one frame catches up, and when a value counts as at rest
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Solver {
    pub step: f32,
    pub catch_up: f32,
    pub rest: f32,
    pub rest_light: f32,
}

impl Default for Solver {
    fn default() -> Self {
        Self {
            step: defaults::STEP,
            catch_up: defaults::CATCH_UP,
            rest: defaults::REST,
            rest_light: defaults::REST_LIGHT,
        }
    }
}

// how long the eye rests on something before a change to it reads as more than flicker
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Dwell {
    pub seconds: f32,
    pub radius: f32,
}

impl Default for Dwell {
    fn default() -> Self { Self { seconds: defaults::FIXATION, radius: defaults::RADIUS } }
}

// every motion token, one row each, plus the tooltip delay and how long a toast stays
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tokens {
    // how far a cable spring overshoots, wire rope stretches about 2 percent under shock
    pub stretch: f32,
    pub anchor: Load,
    // light fades out as slowly as it fades in or a fast body vent reads as a pop
    pub light: Load,
    pub solver: Solver,
    pub fixation: Dwell,
    pub tip: f32,
    pub toast: f32,
}

impl Default for Tokens {
    fn default() -> Self {
        Self {
            stretch: defaults::STRETCH,
            anchor: Load::default(),
            light: Load { vent: defaults::LIGHT_VENT, ..Load::default() },
            solver: Solver::default(),
            fixation: Dwell::default(),
            tip: defaults::TIP,
            toast: defaults::TOAST,
        }
    }
}

impl Tokens {
    pub(super) fn validate(&self) -> Result<(), GuiError> {
        within("motion.stretch", self.stretch, 0.0, limits::STRETCH_MAX)?;

        self.anchor.validate("motion.anchor")?;

        self.light.validate("motion.light")?;

        within("motion.solver.step", self.solver.step, limits::STEP_MIN, limits::STEP_MAX)?;
        within("motion.solver.catch_up", self.solver.catch_up, self.solver.step, limits::SECONDS_MAX)?;
        within("motion.solver.rest", self.solver.rest, limits::SHORTEST, limits::REST_MAX)?;
        within("motion.solver.rest_light", self.solver.rest_light, limits::SHORTEST, 1.0)?;
        within("motion.fixation.seconds", self.fixation.seconds, 0.0, limits::SECONDS_MAX)?;
        within("motion.fixation.radius", self.fixation.radius, 0.0, limits::EXTENT_MAX)?;
        within("motion.tip", self.tip, 0.0, limits::SECONDS_MAX)?;
        within("motion.toast", self.toast, 0.0, limits::SECONDS_MAX)
    }
}
