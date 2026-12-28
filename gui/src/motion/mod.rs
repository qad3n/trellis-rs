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
    pub const AMOUNT_MAX: f32 = 2.0;
    pub const DIM_MAX: f32 = 1.5;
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

// a group of motions with its own switch
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Hover,
    Press,
    Tabs,
    // blocks of a page that follow each other in
    Stagger,
    Shuffle,
    Popups,
    Sections,
    Scroll,
    Window,
    Tooltips,
    Toasts,
}

// the switch of every part
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts {
    pub m_hover: bool,
    pub m_press: bool,
    pub m_tabs: bool,
    pub m_stagger: bool,
    pub m_shuffle: bool,
    pub m_popups: bool,
    pub m_sections: bool,
    pub m_scroll: bool,
    pub m_window: bool,
    pub m_tooltips: bool,
    pub m_toasts: bool,
}

impl Parts {
    pub const ALL: Self = Self {
        m_hover: true,
        m_press: true,
        m_tabs: true,
        m_stagger: true,
        m_shuffle: true,
        m_popups: true,
        m_sections: true,
        m_scroll: true,
        m_window: true,
        m_tooltips: true,
        m_toasts: true,
    };
}

impl Default for Parts {
    fn default() -> Self { Self::ALL }
}

// what the person asked of animation
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prefs {
    pub m_on: bool,
    pub m_reduced: bool,
    pub m_speed: f32,
    // share of the distance staggered blocks travel
    pub m_amount: f32,
    // share of the dim behind dialogs
    pub m_dim: f32,
    pub m_parts: Parts,
}

impl Prefs {
    pub const SPEED_MIN: f32 = limits::SPEED_MIN;
    pub const SPEED_MAX: f32 = limits::SPEED_MAX;

    pub const AMOUNT_MAX: f32 = limits::AMOUNT_MAX;
    pub const DIM_MAX: f32 = limits::DIM_MAX;

    pub fn new() -> Self {
        Self { m_on: true, m_reduced: false, m_speed: 1.0, m_amount: 1.0, m_dim: 1.0, m_parts: Parts::ALL }
    }

    pub fn clamped(self) -> Self {
        Self {
            m_speed: self.m_speed.clamp(limits::SPEED_MIN, limits::SPEED_MAX),
            m_amount: self.m_amount.clamp(0.0, limits::AMOUNT_MAX),
            m_dim: self.m_dim.clamp(0.0, limits::DIM_MAX),
            ..self
        }
    }

    // true when animation and the part are on
    pub fn allows(&self, part: Part) -> bool {
        let parts: &Parts = &self.m_parts;
        let on: bool = match part {
            Part::Hover => parts.m_hover,
            Part::Press => parts.m_press,
            Part::Tabs => parts.m_tabs,
            Part::Stagger => parts.m_tabs && parts.m_stagger,
            Part::Shuffle => parts.m_shuffle,
            Part::Popups => parts.m_popups,
            Part::Sections => parts.m_sections,
            Part::Scroll => parts.m_scroll,
            Part::Window => parts.m_window,
            Part::Tooltips => parts.m_tooltips,
            Part::Toasts => parts.m_toasts,
        };
        self.m_on && on
    }
}

impl Default for Prefs {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests;
