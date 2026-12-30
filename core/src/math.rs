pub use color::Color;
use glam::Vec2;
use serde::{Deserialize, Serialize};

mod color;
pub mod easing;
mod hex;
pub mod pack;
pub mod spring;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self { Self { x, y, w, h } }

    pub fn fromPosSize(pos: Vec2, size: Vec2) -> Self { Self::new(pos.x, pos.y, size.x, size.y) }

    pub fn centered(center: Vec2, size: Vec2) -> Self {
        Self::new(center.x - size.x * 0.5, center.y - size.y * 0.5, size.x, size.y)
    }

    pub fn pos(&self) -> Vec2 { Vec2::new(self.x, self.y) }

    pub fn size(&self) -> Vec2 { Vec2::new(self.w, self.h) }

    pub fn right(&self) -> f32 { self.x + self.w }

    pub fn bottom(&self) -> f32 { self.y + self.h }

    pub fn center(&self) -> Vec2 { Vec2::new(self.x + self.w * 0.5, self.y + self.h * 0.5) }

    pub fn contains(&self, point: Vec2) -> bool {
        point.x >= self.x && point.y >= self.y && point.x < self.right() && point.y < self.bottom()
    }

    pub fn intersects(&self, other: &Self) -> bool {
        self.x < other.right() && other.x < self.right() && self.y < other.bottom() && other.y < self.bottom()
    }

    pub fn intersection(&self, other: &Self) -> Self {
        let left: f32 = self.x.max(other.x);
        let top: f32 = self.y.max(other.y);
        let right: f32 = self.right().min(other.right());
        let bottom: f32 = self.bottom().min(other.bottom());
        Self::new(left, top, (right - left).max(0.0), (bottom - top).max(0.0))
    }

    pub fn encloses(&self, other: &Self) -> bool {
        other.x >= self.x && other.y >= self.y && other.right() <= self.right() && other.bottom() <= self.bottom()
    }

    pub fn union(&self, other: &Self) -> Self {
        let left: f32 = self.x.min(other.x);
        let top: f32 = self.y.min(other.y);
        Self::new(left, top, self.right().max(other.right()) - left, self.bottom().max(other.bottom()) - top)
    }

    pub fn overlapArea(&self, other: &Self) -> f32 {
        let width: f32 = self.right().min(other.right()) - self.x.max(other.x);
        let height: f32 = self.bottom().min(other.bottom()) - self.y.max(other.y);
        width.max(0.0) * height.max(0.0)
    }

    pub fn keptInside(&self, bounds: &Self) -> Self {
        Self::new(
            self.x.min(bounds.right() - self.w).max(bounds.x),
            self.y.min(bounds.bottom() - self.h).max(bounds.y),
            self.w,
            self.h,
        )
    }

    pub fn translated(&self, offset: Vec2) -> Self { Self::new(self.x + offset.x, self.y + offset.y, self.w, self.h) }

    // position and size both
    pub fn scaled(&self, by: f32) -> Self { Self::new(self.x * by, self.y * by, self.w * by, self.h * by) }

    pub fn inset(&self, amount: f32) -> Self { self.insetBy(Vec2::splat(amount)) }

    pub fn insetBy(&self, by: Vec2) -> Self {
        Self::new(self.x + by.x, self.y + by.y, (self.w - by.x * 2.0).max(0.0), (self.h - by.y * 2.0).max(0.0))
    }

    pub fn splitTop(&self, height: f32) -> (Self, Self) {
        let topHeight: f32 = height.min(self.h);
        (
            Self::new(self.x, self.y, self.w, topHeight),
            Self::new(self.x, self.y + topHeight, self.w, self.h - topHeight),
        )
    }

    pub fn splitBottom(&self, height: f32) -> (Self, Self) { self.splitTop(self.h - height) }

    pub fn splitLeft(&self, width: f32) -> (Self, Self) {
        let leftWidth: f32 = width.min(self.w);
        (
            Self::new(self.x, self.y, leftWidth, self.h),
            Self::new(self.x + leftWidth, self.y, self.w - leftWidth, self.h),
        )
    }

    pub fn splitRight(&self, width: f32) -> (Self, Self) { self.splitLeft(self.w - width) }

    pub fn snapped(&self) -> Self { Self::new(self.x.round(), self.y.round(), self.w.round(), self.h.round()) }
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

pub fn shortestTurns(from: f32, to: f32) -> f32 { (to - from + 0.5).rem_euclid(1.0) - 0.5 }

// places a value inside the window that starts at start and repeats every span
pub fn wrapFrom(value: f32, start: f32, span: f32) -> f32 { start + (value - start).rem_euclid(span) }

// rises from 0 to 1 and back once per period of seconds
pub fn timeWave(seconds: f64, period: f64) -> f32 {
    if period <= 0.0 {
        return 0.0;
    }

    let turn: f32 = (seconds / period).fract() as f32;
    0.5 - 0.5 * (turn * std::f32::consts::TAU).cos()
}

pub fn inverseLerp(a: f32, b: f32, value: f32) -> f32 {
    if a == b {
        return 0.0;
    }

    ((value - a) / (b - a)).clamp(0.0, 1.0)
}

pub fn approach(current: f32, target: f32, maxDelta: f32) -> f32 {
    if current < target {
        (current + maxDelta).min(target)
    } else {
        (current - maxDelta).max(target)
    }
}

// steps a vector straight toward its target by at most the given length
pub fn approachVec(current: Vec2, target: Vec2, maxDelta: f32) -> Vec2 {
    let gap: Vec2 = target - current;
    let length: f32 = gap.length();
    if length <= maxDelta || length <= f32::EPSILON {
        target
    } else {
        current + gap / length * maxDelta
    }
}

const MAX_ARC_SEGMENTS: usize = 512;

// chords an arc needs so none strays more than the max error from the curve, as imgui does
pub fn arcSegments(radius: f32, sweep: f32, maxError: f32) -> usize {
    if radius <= 0.0 || maxError <= 0.0 {
        return 1;
    }

    let error: f32 = maxError.min(radius);
    let step: f32 = 2.0 * (1.0 - error / radius).acos();
    ((sweep.abs() / step).ceil() as usize).clamp(1, MAX_ARC_SEGMENTS)
}

// points along an arc from start turning by sweep, angles in radians with y down
pub fn arcPoints(center: Vec2, radius: f32, start: f32, sweep: f32, maxError: f32) -> Vec<Vec2> {
    let segments: usize = arcSegments(radius, sweep, maxError);
    let step: f32 = sweep / segments as f32;
    (0..=segments).map(|index| center + Vec2::from_angle(start + step * index as f32) * radius).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectContainsIsHalfOpen() {
        let rect: Rect = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert!(rect.contains(Vec2::new(0.0, 0.0)));
        assert!(!rect.contains(Vec2::new(10.0, 5.0)));
    }

    #[test]
    fn scaledMovesTheCornerToo() {
        assert_eq!(Rect::new(10.0, 20.0, 30.0, 40.0).scaled(0.5), Rect::new(5.0, 10.0, 15.0, 20.0));
    }

    #[test]
    fn arcsTakeMoreChordsAsTheyGrowAndStayOnTheCircle() {
        let small: usize = arcSegments(4.0, std::f32::consts::TAU, 0.3);
        let large: usize = arcSegments(100.0, std::f32::consts::TAU, 0.3);
        assert!(small >= 4 && large > small);

        assert_eq!(arcSegments(0.0, 1.0, 0.3), 1);

        let points: Vec<Vec2> = arcPoints(Vec2::ZERO, 10.0, 0.0, std::f32::consts::PI, 0.3);
        assert!(points.iter().all(|point| (point.length() - 10.0).abs() < 0.001));
        assert!((points[points.len() - 1] - Vec2::new(-10.0, 0.0)).length() < 0.001);
    }
}
