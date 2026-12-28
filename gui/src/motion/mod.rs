pub use clock::Clock;
pub use fade::Fade;
pub(crate) use flow::Flow;
pub use value::{Motion, Phase};

mod clock;
mod fade;
pub(crate) mod flow;
mod value;

mod limits {
    pub const SPEED_MIN: f32 = 0.5;
    pub const SPEED_MAX: f32 = 2.5;
}

// how a motion moves toward its goal, built by the clock from tokens and preferences
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Profile {
    pub m_omega: f32,
    pub m_damping: f32,
    pub m_vent: f32,
    pub m_rest: f32,
    pub m_endStop: bool,
    pub m_instant: bool,
}

impl Profile {
    // jumps straight to its goal
    pub const INSTANT: Self =
        Self { m_omega: 0.0, m_damping: 1.0, m_vent: 0.0, m_rest: 0.0, m_endStop: false, m_instant: true };
}

// what the person asked of animation: on or off, reduced motion and speed
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prefs {
    pub m_on: bool,
    pub m_reduced: bool,
    pub m_speed: f32,
}

impl Prefs {
    pub const SPEED_MIN: f32 = limits::SPEED_MIN;
    pub const SPEED_MAX: f32 = limits::SPEED_MAX;

    pub fn new() -> Self { Self { m_on: true, m_reduced: false, m_speed: 1.0 } }

    pub fn clamped(self) -> Self { Self { m_speed: self.m_speed.clamp(limits::SPEED_MIN, limits::SPEED_MAX), ..self } }
}

impl Default for Prefs {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests;
