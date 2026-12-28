use super::*;
use crate::theme::Tokens;

const FRAME: f64 = 1.0 / 60.0;
const FRAMES: u32 = 600;
const GAP: f32 = 100.0;
// the 2 percent band a settle counts to
const BAND: f32 = 0.02;
// how far a measured settle may miss the anchor seconds
const SLACK: f32 = 0.1;
const SMALL: f32 = 16.0;
const LARGE: f32 = 512.0;

fn clock(prefs: Prefs, snap: bool) -> Clock {
    let mut clock: Clock = Clock::default();
    clock.sync(0.0, Tokens::default(), prefs, snap);
    clock
}

// runs frames until the value rests and returns the seconds it took to stay inside the band
fn settle(motion: &mut Motion, clock: &mut Clock, goal: f32) -> f32 {
    let mut last: f32 = 0.0;
    for frame in 1..=FRAMES {
        let now: f64 = f64::from(frame) * FRAME;
        clock.sync(now, Tokens::default(), clock.prefs(), false);

        let value: f32 = motion.sample(clock);
        if (value - goal).abs() > GAP * BAND {
            last = now as f32;
        }

        if motion.rest() {
            break;
        }
    }
    last
}

#[test]
fn bodiesSettleWithinTwoPercentOnTheAnchorTime() {
    let mut clock: Clock = clock(Prefs::new(), false);
    let mut motion: Motion = Motion::at(0.0, &clock);
    motion.reel(GAP, clock.body(Tokens::default().anchor.extent, 1.0), &clock);

    let seconds: f32 = settle(&mut motion, &mut clock, GAP);
    let anchor: f32 = Tokens::default().anchor.settle;
    // the envelope bounds the settle from above, a stretched spring crosses into the band sooner
    assert!(seconds <= anchor * (1.0 + SLACK) + FRAME as f32, "{seconds}");
    assert!(seconds > 0.0, "{seconds}");
    assert!(motion.rest());

    assert_eq!(motion.sample(&clock), GAP);
}

#[test]
fn ventsReachTheirGoalAndRest() {
    let mut clock: Clock = clock(Prefs::new(), false);
    let mut light: Motion = Motion::at(1.0, &clock);
    light.vent(0.0, clock.light(), &clock);

    settle(&mut light, &mut clock, 0.0);

    assert!(light.rest());
    assert!(light.dark());

    assert_eq!(light.sample(&clock), 0.0);
}

#[test]
fn biggerBodiesMoveSlower() {
    let mut clock: Clock = clock(Prefs::new(), false);
    let mut small: Motion = Motion::at(0.0, &clock);
    small.reel(GAP, clock.body(SMALL, 1.0), &clock);

    let quick: f32 = settle(&mut small, &mut clock, GAP);

    let mut clock: Clock = self::clock(Prefs::new(), false);
    let mut large: Motion = Motion::at(0.0, &clock);
    large.reel(GAP, clock.body(LARGE, 1.0), &clock);

    let slow: f32 = settle(&mut large, &mut clock, GAP);
    assert!(slow > quick, "{slow} {quick}");
    assert!(clock.body(LARGE, 1.0).m_omega < clock.body(SMALL, 1.0).m_omega);
}

#[test]
fn restingValuesStayPutAndAskForNothing() {
    let mut clock: Clock = clock(Prefs::new(), false);
    let mut motion: Motion = Motion::at(GAP, &clock);
    motion.reel(GAP, clock.body(SMALL, 1.0), &clock);

    assert!(motion.rest());

    clock.sync(FRAME, Tokens::default(), Prefs::new(), false);

    assert_eq!(motion.sample(&clock), GAP);

    assert!(motion.rest());
}

#[test]
fn reducedMotionSnapsBodiesButFadesLight() {
    let reduced: Prefs = Prefs { m_reduced: true, ..Prefs::new() };
    let clock: Clock = clock(reduced, false);
    let mut body: Motion = Motion::at(0.0, &clock);
    body.reel(GAP, clock.body(SMALL, 1.0), &clock);

    assert!(body.rest());

    assert_eq!(body.sample(&clock), GAP);

    let mut light: Motion = Motion::at(0.0, &clock);
    light.reel(1.0, clock.light(), &clock);

    assert!(!light.rest());
}

#[test]
fn offOrHeadlessSnapsEverything() {
    let off: Prefs = Prefs { m_on: false, ..Prefs::new() };
    for clock in [clock(off, false), clock(Prefs::new(), true)] {
        let mut light: Motion = Motion::at(0.0, &clock);
        light.reel(1.0, clock.light(), &clock);

        assert!(light.rest());

        assert_eq!(light.sample(&clock), 1.0);
    }
}

#[test]
fn retuningInFlightKeepsThePlace() {
    let mut clock: Clock = clock(Prefs::new(), false);
    let mut motion: Motion = Motion::at(0.0, &clock);
    motion.reel(GAP, clock.body(SMALL, 1.0), &clock);

    clock.sync(FRAME, Tokens::default(), Prefs::new(), false);

    let before: f32 = motion.sample(&clock);

    motion.retune(clock.body(LARGE, 1.0));

    assert_eq!(motion.sample(&clock), before);
}

#[test]
fn speedIsKeptInsideItsLimits() {
    let fast: Prefs = Prefs { m_speed: Prefs::SPEED_MAX * 2.0, ..Prefs::new() };
    assert_eq!(fast.clamped().m_speed, Prefs::SPEED_MAX);
}
