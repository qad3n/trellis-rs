mod defaults {
    pub const IDLE: f64 = 2.0;
    pub const EPSILON: f32 = 4.0;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sticky {
    m_idle: f64,
    m_epsilon: f32,
    m_stuck: bool,
    m_moved: f64,
}

impl Sticky {
    pub fn new() -> Self { Self::withIdle(defaults::IDLE, defaults::EPSILON) }

    // growth pulls an idle view back
    pub fn withIdle(idle: f64, epsilon: f32) -> Self {
        Self { m_idle: idle, m_epsilon: epsilon, m_stuck: true, m_moved: f64::NEG_INFINITY }
    }

    pub fn stuck(&self) -> bool { self.m_stuck }

    pub fn reset(&mut self) { *self = Self::withIdle(self.m_idle, self.m_epsilon); }

    // the hand scrolled to an offset
    pub fn note(&mut self, offset: f32, limit: f32, now: f64) {
        self.m_moved = now;
        self.m_stuck = limit <= 0.0 || offset >= limit - self.m_epsilon;
    }

    pub fn follow(&self, offset: f32, limit: f32) -> f32 {
        if self.m_stuck {
            limit
        } else {
            offset.clamp(0.0, limit.max(0.0))
        }
    }

    // the offset after the content grew
    pub fn grow(&mut self, offset: f32, limit: f32, now: f64) -> f32 {
        if !self.m_stuck && now - self.m_moved < self.m_idle {
            return offset;
        }

        self.m_stuck = true;
        limit
    }
}

impl Default for Sticky {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growthFollowsUntilTheHandScrollsAway() {
        let mut sticky: Sticky = Sticky::new();
        assert_eq!(sticky.grow(0.0, 100.0, 1.0), 100.0);

        sticky.note(40.0, 100.0, 1.0);

        assert_eq!(sticky.grow(40.0, 120.0, 2.0), 40.0);
        assert_eq!(sticky.grow(40.0, 120.0, 3.0), 120.0);

        assert!(sticky.stuck());
    }

    #[test]
    fn nearTheEndCountsAsTheEnd() {
        let mut sticky: Sticky = Sticky::new();
        sticky.note(96.0, 100.0, 1.0);

        assert!(sticky.stuck());

        sticky.note(95.0, 100.0, 1.0);

        assert_eq!(sticky.follow(200.0, 100.0), 100.0);
        assert_eq!(sticky.follow(50.0, 100.0), 50.0);
    }
}
