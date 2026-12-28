// ln 50 so the envelope is down to 2 percent
const SETTLE_ENVELOPE: f32 = 3.912023;
// solves (1 + x) e^-x = 0.02 for a critically damped settle to 2 percent
const CRITICAL_SETTLE: f32 = 5.8335;
// the usual 1 plus 0.7 zeta rise fit
const RISE_DAMPING: f32 = 0.7;
const CUBE_ROOT: f32 = 1.0 / 3.0;

// damping ratio of a spring that overshoots by the given stretch, critical when there is none
pub fn dampingFor(stretch: f32) -> f32 {
    if stretch <= 0.0 {
        return 1.0;
    }

    let logStretch: f32 = -stretch.ln();
    logStretch / (std::f32::consts::PI * std::f32::consts::PI + logStretch * logStretch).sqrt()
}

// angular frequency that settles to 2 percent of the gap in the given seconds
pub fn settleOmega(seconds: f32, damping: f32) -> f32 { SETTLE_ENVELOPE / (damping * seconds) }

pub fn settleSeconds(omega: f32, damping: f32) -> f32 { SETTLE_ENVELOPE / (damping * omega) }

pub fn criticalOmega(seconds: f32) -> f32 { CRITICAL_SETTLE / seconds }

// bigger things move slower, omega falls with the square root of their size over the anchor's
pub fn massOmega(anchorOmega: f32, anchorExtent: f32, extent: f32) -> f32 {
    anchorOmega * (anchorExtent / extent.max(1.0)).sqrt()
}

// seconds to cover half the gap
pub fn halfRise(omega: f32, damping: f32) -> f32 { (1.0 + RISE_DAMPING * damping) / omega }

// constant acceleration that crosses the span in the given seconds from rest
pub fn ventAcceleration(span: f32, seconds: f32) -> f32 { 2.0 * span / (seconds * seconds) }

pub fn ventSeconds(span: f32, acceleration: f32) -> f32 { (2.0 * span / acceleration).sqrt() }

// a square root read sluggish on a full window and flat read as a pop so frames grow with the cube root
pub fn frameSeconds(anchorSeconds: f32, anchorExtent: f32, extent: f32) -> f32 {
    anchorSeconds * (extent.max(anchorExtent) / anchorExtent).powf(CUBE_ROOT)
}

// one size for a rect, the side of the square with its area
pub fn extent(width: f32, height: f32) -> f32 { (width.max(0.0) * height.max(0.0)).sqrt() }

// one step of a damped spring toward the goal, solved exactly so the stretch and the settle time hold at any step
pub fn springStep(position: &mut f32, velocity: &mut f32, goal: f32, omega: f32, damping: f32, step: f32) {
    let offset: f32 = *position - goal;
    let speed: f32 = *velocity;
    let decay: f32 = (-damping.min(1.0) * omega * step).exp();
    if damping >= 1.0 {
        let drift: f32 = speed + omega * offset;
        *position = goal + decay * (offset + drift * step);
        *velocity = decay * (speed - omega * drift * step);
        return;
    }

    let ring: f32 = omega * (1.0 - damping * damping).sqrt();
    let (sine, cosine): (f32, f32) = (ring * step).sin_cos();
    let pull: f32 = damping * omega;
    *position = goal + decay * (offset * cosine + (speed + pull * offset) / ring * sine);
    *velocity = decay * (speed * cosine - (pull * speed + omega * omega * offset) / ring * sine);
}

// one step of constant acceleration toward the goal, true once it lands there
pub fn ventStep(position: &mut f32, velocity: &mut f32, goal: f32, acceleration: f32, step: f32) -> bool {
    let direction: f32 = if goal >= *position { 1.0 } else { -1.0 };
    *velocity += direction * acceleration * step;

    let next: f32 = *position + *velocity * step;
    if (goal - next) * direction <= 0.0 {
        *position = goal;
        *velocity = 0.0;
        return true;
    }

    *position = next;
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 360.0;
    const STRETCH: f32 = 0.02;
    const SETTLE: f32 = 0.1;
    const GAP: f32 = 100.0;
    const LONG_STEPS: u32 = 36000;
    const SHORT_STEPS: u32 = 3600;
    // a 2 percent stretch damps a little under critical
    const LEAST_DAMPING: f32 = 0.7;
    // settle and overshoot fits may miss by this share
    const SLACK: f32 = 0.1;
    const OVERSHOOT_SLACK: f32 = 0.25;
    const EPSILON: f32 = 1e-4;
    const ANCHOR: f32 = 16.0;
    const QUAD: f32 = 64.0;
    const OCTUPLE_CUBE: f32 = 128.0;
    const SMALL: f32 = 4.0;

    // seconds until the spring stays within 2 percent of the gap
    fn settled(omega: f32, damping: f32) -> f32 {
        let (mut position, mut velocity): (f32, f32) = (0.0, 0.0);
        let mut last: f32 = 0.0;
        for i in 1..=LONG_STEPS {
            springStep(&mut position, &mut velocity, GAP, omega, damping, STEP);
            if (position - GAP).abs() > GAP * STRETCH {
                last = i as f32 * STEP;
            }
        }
        last
    }

    #[test]
    fn criticalSpringsSettleOnTime() {
        let seconds: f32 = settled(criticalOmega(SETTLE), 1.0);
        assert!((seconds - SETTLE).abs() < SETTLE * SLACK, "{seconds}");
    }

    #[test]
    fn stretchedSpringsOvershootByTheirStretch() {
        let damping: f32 = dampingFor(STRETCH);
        assert!(damping < 1.0 && damping > LEAST_DAMPING, "{damping}");

        let omega: f32 = settleOmega(SETTLE, damping);
        let (mut position, mut velocity): (f32, f32) = (0.0, 0.0);
        let mut peak: f32 = 0.0;
        for _ in 0..SHORT_STEPS {
            springStep(&mut position, &mut velocity, GAP, omega, damping, STEP);

            peak = peak.max(position);
        }
        let overshoot: f32 = (peak - GAP) / GAP;
        assert!((overshoot - STRETCH).abs() < STRETCH * OVERSHOOT_SLACK, "{overshoot}");
        assert!(settled(omega, damping) <= SETTLE * (1.0 + SLACK));
    }

    #[test]
    fn ventsLandOnTheGoal() {
        let acceleration: f32 = ventAcceleration(GAP, SETTLE);
        let (mut position, mut velocity): (f32, f32) = (0.0, 0.0);
        let mut steps: u32 = 0;
        while !ventStep(&mut position, &mut velocity, GAP, acceleration, STEP) {
            steps += 1;

            assert!(steps < SHORT_STEPS);
        }
        assert_eq!(position, GAP);
        assert_eq!(velocity, 0.0);

        assert!((steps as f32 * STEP - ventSeconds(GAP, acceleration)).abs() < STEP + STEP);
    }

    #[test]
    fn biggerThingsMoveSlower() {
        let anchor: f32 = settleOmega(SETTLE, 1.0);
        assert_eq!(massOmega(anchor, ANCHOR, ANCHOR), anchor);

        assert!((massOmega(anchor, ANCHOR, QUAD) * 2.0 - anchor).abs() < EPSILON);
        assert!((frameSeconds(SETTLE, ANCHOR, OCTUPLE_CUBE) - SETTLE * 2.0).abs() < EPSILON);

        assert_eq!(frameSeconds(SETTLE, ANCHOR, SMALL), SETTLE);
    }
}
