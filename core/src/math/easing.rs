use super::inverseLerp;

const HERMITE: f32 = 3.0;

pub fn smoothStep(t: f32) -> f32 {
    let t: f32 = t.clamp(0.0, 1.0);
    t * t * (HERMITE - 2.0 * t)
}

// falls from 1 to 0 fast then slow
pub fn cubicFalloff(t: f32) -> f32 {
    let left: f32 = 1.0 - t.clamp(0.0, 1.0);
    left * left * left
}

pub fn wrap01(value: f32) -> f32 {
    let remainder: f32 = value % 1.0;
    if remainder < 0.0 {
        remainder + 1.0
    } else {
        remainder
    }
}

pub fn expDecay(seconds: f32, rate: f32) -> f32 { 1.0 - (-seconds * rate).exp() }

pub fn snapStep(value: f32, low: f32, high: f32, step: f32) -> f32 {
    ((value / step).round_ties_even() * step).max(low).min(high)
}

pub fn floorTo(value: f32, step: f32) -> f32 { (value / step).floor() * step }

pub fn fadeOut(elapsed: f32, hold: f32, fade: f32) -> f32 {
    if elapsed <= hold {
        return 1.0;
    }

    (1.0 - (elapsed - hold) / fade).clamp(0.0, 1.0)
}

pub fn pulse(seconds: f32, hertz: f32) -> f32 { 0.5 + 0.5 * (seconds * hertz * std::f32::consts::TAU).sin() }

// hue in turns of a rainbow that runs at a speed
pub fn rainbowHue(time: f64, speed: f32) -> f32 {
    const SCALE: f64 = 0.25;
    (time * f64::from(speed) * SCALE).rem_euclid(1.0) as f32
}

// weight of an edge fade at a share of its depth
pub fn edgeWeight(distance: f32) -> f32 {
    const CORE: f32 = 0.12;
    1.0 - smoothStep(inverseLerp(CORE, 1.0, distance))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easingsClampOutsideTheirRange() {
        assert_eq!((smoothStep(-1.0), smoothStep(0.5), smoothStep(2.0)), (0.0, 0.5, 1.0));
        assert_eq!((cubicFalloff(-1.0), cubicFalloff(0.5), cubicFalloff(2.0)), (1.0, 0.125, 0.0));
        assert_eq!(wrap01(-0.25), 0.75);
        assert_eq!((edgeWeight(0.1), edgeWeight(1.0)), (1.0, 0.0));
    }

    #[test]
    fn stepsRoundHalvesToEven() {
        assert_eq!(snapStep(2.5, 0.0, 10.0, 1.0), 2.0);
        assert_eq!(snapStep(3.5, 0.0, 10.0, 1.0), 4.0);
        assert_eq!(snapStep(99.0, 0.0, 10.0, 1.0), 10.0);
    }
}
