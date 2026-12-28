use bytemuck::{Pod, Zeroable};
use trellis_core::Vec2;
use trellis_core::math::Rect;

// coverage fades over one device pixel centred on the edge so every quad grows by this much
const FEATHER: f32 = 1.0;

mod coverage {
    pub const PIXEL: f32 = 1.0;
    pub const HALF_PIXEL: f32 = 0.5;
}

mod path {
    // shorter segments carry no direction worth joining
    pub const MIN_SEGMENT: f32 = 0.5;
    // secant clamp so a hairpin widens at most about three times
    pub const MIN_MITRE_COS: f32 = 0.35;
    pub const MIN_MITRE: f32 = 1e-3;
    // rows across a stroke from the outer fringe through the solid core to the other fringe
    pub const ROWS: usize = 4;
    pub const ROW_ALPHA: [f32; ROWS] = [0.0, 1.0, 1.0, 0.0];
    pub const ROW_SIDE: [f32; ROWS] = [1.0, 1.0, -1.0, -1.0];
}
const CORNER_SIGNS: [[f32; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct ShapeVertex {
    pub position: [f32; 2],
    pub local: [f32; 2],
    pub half: [f32; 2],
    pub params: [f32; 2],
    pub color: [u8; 4],
}

// a box the shape shader cuts with a signed distance and border zero means filled
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shape {
    pub(crate) m_center: Vec2,
    pub(crate) m_axis: Vec2,
    pub(crate) m_half: Vec2,
    pub(crate) m_radius: f32,
    pub(crate) m_border: f32,
}

impl Shape {
    pub(crate) fn rounded(dest: Rect, radius: f32, border: f32) -> Self {
        let half: Vec2 = (dest.size() * 0.5).max(Vec2::ZERO);
        let limit: f32 = half.x.min(half.y);
        Self {
            m_center: dest.center(),
            m_axis: Vec2::X,
            m_half: half,
            m_radius: radius.clamp(0.0, limit),
            m_border: border.clamp(0.0, limit),
        }
    }

    // a line never thins below one device pixel, a thinner one fades instead, and its ends pull in
    // so the fade reaches zero half a pixel past each point
    pub(crate) fn line(from: Vec2, to: Vec2, thickness: f32) -> Option<(Self, f32)> {
        let delta: Vec2 = to - from;
        let length: f32 = delta.length();
        if length <= f32::EPSILON || thickness <= 0.0 {
            return None;
        }

        let (width, alpha): (f32, f32) = hairline(thickness);
        let pull: f32 = pullback(length);
        let half: f32 = length * 0.5 + (coverage::HALF_PIXEL - pull) * 0.5;
        let shape: Self = Self {
            m_center: (from + to) * 0.5,
            m_axis: delta / length,
            m_half: Vec2::new(half, width * 0.5),
            m_radius: 0.0,
            m_border: 0.0,
        };
        Some((shape, alpha))
    }

    pub(crate) fn corners(&self, color: [u8; 4]) -> [ShapeVertex; 4] {
        let normal: Vec2 = self.m_axis.perp();
        let extent: Vec2 = self.m_half + Vec2::splat(FEATHER);
        CORNER_SIGNS.map(|sign| {
            let local: Vec2 = Vec2::from_array(sign) * extent;
            let position: Vec2 = self.m_center + self.m_axis * local.x + normal * local.y;
            ShapeVertex {
                position: position.to_array(),
                local: local.to_array(),
                half: self.m_half.to_array(),
                params: [self.m_radius, self.m_border],
                color,
            }
        })
    }

    // the screen box around every corner for clip culling
    pub(crate) fn bounds(&self) -> Rect {
        let corners: [ShapeVertex; 4] = self.corners([0; 4]);
        let first: Vec2 = Vec2::from_array(corners[0].position);
        let (low, high): (Vec2, Vec2) = corners.iter().fold((first, first), |(low, high), corner| {
            let position: Vec2 = Vec2::from_array(corner.position);
            (low.min(position), high.max(position))
        });
        Rect::fromPosSize(low, high - low)
    }
}

// width a stroke draws at and the alpha that stands in for what it lost under one pixel
pub(crate) fn hairline(thickness: f32) -> (f32, f32) {
    (thickness.max(coverage::PIXEL), thickness.min(coverage::PIXEL))
}

// how far a stroke end pulls in before its fade
pub(crate) fn pullback(length: f32) -> f32 { coverage::HALF_PIXEL.min(length * 0.5) }

// triangles with alpha per vertex for a stroked path, the fade lives in the outer rows
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Mesh {
    pub(crate) m_points: Vec<Vec2>,
    pub(crate) m_alphas: Vec<f32>,
    pub(crate) m_indices: Vec<u32>,
}

impl Mesh {
    fn row(&mut self, center: Vec2, offset: Vec2, core: f32, outer: f32) {
        for row in 0..path::ROWS {
            let reach: f32 = if path::ROW_ALPHA[row] > 0.0 {
                core
            } else {
                outer
            };
            self.m_points.push(center + offset * reach * path::ROW_SIDE[row]);

            self.m_alphas.push(path::ROW_ALPHA[row]);
        }
    }

    // joins two rows with one quad per band between neighbouring rows
    fn bridge(&mut self, from: usize, to: usize) {
        for band in 0..path::ROWS - 1 {
            let (a, b): (u32, u32) = ((from * path::ROWS + band) as u32, (from * path::ROWS + band + 1) as u32);
            let (c, d): (u32, u32) = ((to * path::ROWS + band + 1) as u32, (to * path::ROWS + band) as u32);
            self.m_indices.extend([a, b, c, a, c, d]);
        }
    }

    // a mitred stroke through the points, open paths pull their ends in and fade past them
    pub(crate) fn polyline(points: &[Vec2], thickness: f32, closed: bool) -> Option<Self> {
        let kept: Vec<Vec2> = distinct(points, closed);
        let closed: bool = closed && kept.len() > 2;
        if kept.len() < 2 || thickness <= 0.0 {
            return None;
        }

        let (width, _): (f32, f32) = hairline(thickness);
        let core: f32 = width * 0.5 - coverage::HALF_PIXEL;
        let outer: f32 = width * 0.5 + coverage::HALF_PIXEL;
        let count: usize = kept.len();
        let segments: usize = if closed { count } else { count - 1 };
        let directions: Vec<Vec2> =
            (0..segments).map(|index| (kept[(index + 1) % count] - kept[index]).normalize_or_zero()).collect();

        let mut mesh: Self = Self::default();
        for index in 0..count {
            let before: usize = if closed {
                (index + segments - 1) % segments
            } else {
                index.saturating_sub(1)
            };
            let after: usize = if closed {
                index % segments
            } else {
                index.min(segments - 1)
            };
            let offset: Vec2 = join(directions[before].perp(), directions[after].perp());
            let center: Vec2 = match (closed, index) {
                (false, 0) => kept[0] + directions[0] * pullback(kept[0].distance(kept[1])),

                (false, last) if last == count - 1 => {
                    kept[last] - directions[segments - 1] * pullback(kept[last].distance(kept[last - 1]))
                }

                _ => kept[index],
            };
            mesh.row(center, offset, core, outer);
        }

        for segment in 0..segments {
            mesh.bridge(segment, (segment + 1) % count);
        }

        if !closed {
            mesh.cap(0, -directions[0], pullback(kept[0].distance(kept[1])));
            mesh.cap(count - 1, directions[segments - 1], pullback(kept[count - 1].distance(kept[count - 2])));
        }
        Some(mesh)
    }

    // a fade row past an open end so the cap ramps out like every other edge
    fn cap(&mut self, row: usize, outward: Vec2, pull: f32) {
        let tip: usize = self.m_points.len() / path::ROWS;
        let start: usize = row * path::ROWS;
        for index in start..start + path::ROWS {
            self.m_points.push(self.m_points[index] + outward * (pull + coverage::HALF_PIXEL));

            self.m_alphas.push(0.0);
        }
        self.bridge(row, tip);
    }
}

// the mitre offset at a joint, its length grows with the turn up to the secant clamp
fn join(incoming: Vec2, outgoing: Vec2) -> Vec2 {
    let incoming: Vec2 = if incoming == Vec2::ZERO {
        outgoing
    } else {
        incoming
    };
    let outgoing: Vec2 = if outgoing == Vec2::ZERO {
        incoming
    } else {
        outgoing
    };
    let sum: Vec2 = incoming + outgoing;
    let length: f32 = sum.length();
    if length < path::MIN_MITRE {
        return outgoing;
    }

    let normal: Vec2 = sum / length;
    normal / normal.dot(outgoing).max(path::MIN_MITRE_COS)
}

// drops points closer than the shortest segment to the one before
fn distinct(points: &[Vec2], closed: bool) -> Vec<Vec2> {
    let mut kept: Vec<Vec2> = Vec::with_capacity(points.len());
    for point in points {
        let near: bool = kept.last().is_some_and(|last: &Vec2| last.distance(*point) < path::MIN_SEGMENT);
        if !near {
            kept.push(*point);
        }
    }

    let wraps: bool = closed && kept.len() > 2 && kept[0].distance(kept[kept.len() - 1]) < path::MIN_SEGMENT;
    if wraps {
        kept.pop();
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(value: f32, want: f32) -> bool { (value - want).abs() < 0.001 }

    #[test]
    fn radiusAndBorderClampToTheShortSide() {
        let shape: Shape = Shape::rounded(Rect::new(0.0, 0.0, 10.0, 4.0), 9.0, 7.0);
        assert_eq!((shape.m_radius, shape.m_border), (2.0, 2.0));
        assert_eq!(shape.m_half, Vec2::new(5.0, 2.0));
    }

    #[test]
    fn roundedCornersGrowByTheFeather() {
        let shape: Shape = Shape::rounded(Rect::new(0.0, 0.0, 10.0, 4.0), 1.0, 0.0);
        assert_eq!(shape.bounds(), Rect::new(-1.0, -1.0, 12.0, 6.0));
        assert_eq!(shape.corners([0; 4])[0].local, [-6.0, -3.0]);
    }

    #[test]
    fn aVerticalLineTurnsItsBox() {
        let bounds: Option<Rect> =
            Shape::line(Vec2::new(5.0, 0.0), Vec2::new(5.0, 10.0), 2.0).map(|(shape, _)| shape.bounds());
        assert!(bounds.is_some_and(|bounds| near(bounds.x, 3.0) && near(bounds.w, 4.0)));
        assert!(bounds.is_some_and(|bounds| near(bounds.y, -1.0) && near(bounds.h, 12.0)));
    }

    #[test]
    fn emptyLinesDrawNothing() {
        assert!(Shape::line(Vec2::ONE, Vec2::ONE, 2.0).is_none());
        assert!(Shape::line(Vec2::ZERO, Vec2::ONE, 0.0).is_none());
    }

    #[test]
    fn thinLinesStayOnePixelWideAndFade() {
        let thin: Option<(Shape, f32)> = Shape::line(Vec2::ZERO, Vec2::new(10.0, 0.0), 0.25);
        assert!(thin.is_some_and(|(shape, alpha)| near(shape.m_half.y, 0.5) && near(alpha, 0.25)));

        assert_eq!(hairline(3.0), (3.0, 1.0));
    }

    #[test]
    fn shortLinesPullTheirEndsInByHalfTheirLength() {
        assert_eq!(pullback(10.0), 0.5);
        assert_eq!(pullback(0.4), 0.2);

        let short: Option<(Shape, f32)> = Shape::line(Vec2::ZERO, Vec2::new(0.4, 0.0), 1.0);
        assert!(short.is_some_and(|(shape, _)| near(shape.m_half.x, 0.35)));
    }

    #[test]
    fn aStraightPolylineHasCoreFringeAndCaps() {
        let mesh: Option<Mesh> = Mesh::polyline(&[Vec2::ZERO, Vec2::new(10.0, 0.0)], 2.0, false);
        assert!(mesh.is_some());

        let mesh: Mesh = mesh.unwrap_or_default();
        assert_eq!(mesh.m_points.len(), path::ROWS * 4);
        assert_eq!(mesh.m_points[0], Vec2::new(0.5, 1.5));
        assert_eq!(mesh.m_points[1], Vec2::new(0.5, 0.5));
        assert_eq!(mesh.m_points[path::ROWS + 3], Vec2::new(9.5, -1.5));
        assert_eq!(mesh.m_points[path::ROWS * 2], Vec2::new(-0.5, 1.5));
        assert_eq!(mesh.m_indices.len(), 3 * 6 * 3);
    }

    #[test]
    fn mitresGrowWithTheTurnUpToTheClamp() {
        let corner: Vec2 = join(Vec2::new(0.0, 1.0), Vec2::new(-1.0, 0.0));
        assert!(near(corner.length(), std::f32::consts::SQRT_2));

        let hairpin: Vec2 = join(Vec2::new(0.0, 1.0), Vec2::new(0.02, -1.0).normalize());
        assert!(hairpin.length() <= 1.0 / path::MIN_MITRE_COS + 0.001);
    }

    #[test]
    fn tinySegmentsAreSkipped() {
        let points: [Vec2; 4] = [Vec2::ZERO, Vec2::new(0.2, 0.0), Vec2::new(5.0, 0.0), Vec2::new(5.1, 0.0)];
        assert_eq!(distinct(&points, false), vec![Vec2::ZERO, Vec2::new(5.0, 0.0)]);

        assert!(Mesh::polyline(&[Vec2::ZERO, Vec2::new(0.1, 0.1)], 1.0, false).is_none());
    }

    #[test]
    fn aClosedSquareHasNoCaps() {
        let square: [Vec2; 4] = [Vec2::ZERO, Vec2::new(4.0, 0.0), Vec2::new(4.0, 4.0), Vec2::new(0.0, 4.0)];
        let mesh: Option<Mesh> = Mesh::polyline(&square, 1.0, true);
        assert!(mesh.is_some_and(|mesh| mesh.m_points.len() == path::ROWS * 4 && mesh.m_indices.len() == 4 * 6 * 3));
    }
}
