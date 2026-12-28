use trellis_core::math::pack::{Packing, pack};
use trellis_core::math::{Color, spring};

// values printed by the c# source
const GOLDEN: &str = include_str!("../../golden/trellis.txt");
const EPSILON: f32 = 2e-5;
const STEP: f32 = 1.0 / 360.0;
const PACK_GAP: f32 = 12.0;

fn rows(kind: &str) -> impl Iterator<Item = Vec<&'static str>> {
    let kind: String = kind.to_string();
    GOLDEN.lines().map(|line| line.split(' ').collect::<Vec<&str>>()).filter(move |row| row[0] == kind)
}

fn numbers(text: &str) -> Vec<f32> { text.split(',').filter_map(|part| part.parse().ok()).collect() }

fn color(text: &str) -> Color {
    let channels: Vec<f32> = numbers(text);
    Color::rgba(channels[0], channels[1], channels[2], channels[3])
}

fn same(found: Color, want: Color, what: &str) {
    let gaps: [f32; 4] =
        [found.m_r - want.m_r, found.m_g - want.m_g, found.m_b - want.m_b, found.m_a - want.m_a].map(f32::abs);
    assert!(gaps.iter().all(|gap| *gap < EPSILON), "{what}: {found:?} is not {want:?}");
}

#[test]
fn springsStepLikeTheSource() {
    let mut run: (String, usize, f32, f32) = (String::new(), 0, 0.0, 0.0);
    for row in rows("spring") {
        let key: String = format!("{} {}", row[1], row[2]);
        if run.0 != key {
            run = (key, 0, 0.0, 0.0);
        }

        let (omega, damping): (f32, f32) = (row[1].parse().unwrap(), row[2].parse().unwrap());
        while run.1 < row[3].parse().unwrap() {
            spring::springStep(&mut run.2, &mut run.3, 100.0, omega, damping, STEP);

            run.1 += 1;
        }
        assert_eq!((run.2, run.3), (row[4].parse().unwrap(), row[5].parse().unwrap()), "{row:?}");
    }
}

#[test]
fn hsvConvertsLikeTheSource() {
    for row in rows("hsv") {
        let [hue, saturation, value]: [f32; 3] = [row[1], row[2], row[3]].map(|part| part.parse().unwrap());
        let found: Color = Color::fromHsv(hue, saturation, value, 0.5);
        same(found, color(row[4]), &row.join(" "));

        let (hue, saturation, value): (f32, f32, f32) = found.toHsv();
        let want: Vec<f32> = numbers(row[5]);
        let close: bool = [(hue, want[0]), (saturation, want[1]), (value, want[2])]
            .iter()
            .all(|(found, want)| (found - want).abs() < EPSILON);
        assert!(close, "{row:?}");
    }
}

#[test]
fn mixesLikeTheSource() {
    let (top, bottom): (Color, Color) = (Color::rgba(0.2, 0.6, 0.9, 0.4), Color::rgba(0.1, 0.1, 0.1, 0.7));
    for row in rows("lerp") {
        let share: f32 = row[1].parse().unwrap();
        same(top.lerp(bottom, share), color(row[2]), "lerp");
        same(top.lerpUnclamped(bottom, share), color(row[3]), "lerp unclamped");
        same(top.withAlpha(0.0).lerpVisible(bottom, share), color(row[4]), "lerp visible");
    }

    let over: &str = GOLDEN.lines().find_map(|line| line.strip_prefix("mix=")).unwrap();
    same(top.over(bottom), color(over.trim_end_matches(" over")), "over");

    let row: Vec<&str> = rows("lum").next().unwrap();
    assert!((top.luminance() - row[1].parse::<f32>().unwrap()).abs() < EPSILON);
    assert!((Color::WHITE.contrastAlpha(bottom, 4.5) - row[2].parse::<f32>().unwrap()).abs() < EPSILON);

    same(Color::atLuminance(0.55, 1.0, 0.55, 1.0), color(row[3]), "at luminance");
}

#[test]
fn blocksPackLikeTheSource() {
    for row in rows("pack") {
        let packing: Packing = pack(&numbers(row[2]), row[1].parse().unwrap(), PACK_GAP);
        let assigned: Vec<usize> = row[4].split(',').map(|part| part.parse().unwrap()).collect();
        let want: Packing =
            Packing { m_columns: row[3].parse().unwrap(), m_assigned: assigned, m_height: row[5].parse().unwrap() };
        assert_eq!(packing, want, "{row:?}");
    }
}
