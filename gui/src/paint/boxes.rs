use super::{BoxMetrics, Painter, Shape, grid};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_render::Sprite;

mod trim {
    // device pixels off the fill radius under a border
    pub const RADIUS: f32 = 0.25;
    // device pixels a rounded tint stays inside its box
    pub const TINT: f32 = 0.49;
}

impl Painter {
    // a box whose fill stops where its border starts
    pub fn framed(&mut self, rect: Rect, radius: f32, thickness: f32, fill: Color, edge: Color) {
        let metrics: BoxMetrics = self.metrics(rect, radius, thickness);
        let bordered: bool = edge.m_a > 0.0 && metrics.m_border > 0.0;
        if !bordered {
            self.roundRect(rect, radius, fill);
            return;
        }

        if fill.m_a <= 0.0 {
            self.border(rect, radius, thickness, edge);
            return;
        }

        // unsnapped edges are soft and would show a seam
        if !self.snapping() {
            self.roundRect(rect, radius, fill);

            self.border(rect, radius, thickness, edge);
            return;
        }

        self.fillCore(&metrics, fill);

        self.border(rect, radius, thickness, edge.over(fill));
    }

    // a box whose fill blends from top to foot under its border
    pub fn blended(&mut self, rect: Rect, radius: f32, thickness: f32, [top, foot]: [Color; 2], edge: Color) {
        if top == foot {
            self.framed(rect, radius, thickness, top, edge);
            return;
        }

        self.roundGradient(rect, radius, [top, top, foot, foot]);

        self.border(rect, radius, thickness, edge);
    }

    // a light film over a whole box
    pub(crate) fn tint(&mut self, rect: Rect, radius: f32, color: Color) {
        let metrics: BoxMetrics = self.metrics(rect, radius, 0.0);
        if metrics.empty() || color.m_a <= 0.0 {
            return;
        }

        if metrics.m_radius <= 0.0 {
            self.fill(metrics.m_outer, color);
            return;
        }

        let inset: f32 = trim::TINT * self.pixel();
        self.soft(metrics.m_outer.inset(inset), (metrics.m_radius - inset).max(0.0), 0.0, color);
    }

    // a part of a box that follows its rounded corners
    pub(crate) fn part(&mut self, metrics: &BoxMetrics, part: Rect, color: Color) {
        let area: Rect = self.snap(part).intersection(&metrics.inner());
        if area.w <= 0.0 || area.h <= 0.0 || color.m_a <= 0.0 {
            return;
        }

        if metrics.m_radius <= 0.0 {
            self.fill(area, color);
            return;
        }

        self.pushClip(area);

        self.fillCore(metrics, color);

        self.popClip();
    }

    // the title band of a box, returns its foot
    pub(crate) fn band(&mut self, metrics: &BoxMetrics, height: f32, color: Color) -> f32 {
        let outer: Rect = metrics.m_outer;
        let band: Rect = self.snap(Rect::new(outer.x, outer.y, outer.w, height));
        self.part(metrics, band, color);
        band.bottom()
    }

    // a rule along the foot of a title band
    pub(crate) fn bandRule(&mut self, metrics: &BoxMetrics, foot: f32, thickness: f32, color: Color) {
        let thickness: f32 = grid::snapSize(thickness, self.scale());
        let top: f32 = foot - thickness;
        let clear: bool = top >= metrics.m_outer.y + metrics.m_radius;
        self.across(metrics, top, thickness, clear, color);
    }

    // a one pixel shade of a surface across a box
    pub(crate) fn shade(&mut self, metrics: &BoxMetrics, top: f32, surface: Color) {
        let thickness: f32 = grid::snapSize(self.shading().line, self.scale());
        let outer: Rect = metrics.m_outer;
        let clear: bool = top >= outer.y + metrics.m_radius && top + thickness <= outer.bottom() - metrics.m_radius;
        self.across(metrics, top, thickness, clear, surface.scaled(self.shading().factor));
    }

    // the shade at the foot of a floating box
    pub(crate) fn footShade(&mut self, metrics: &BoxMetrics, surface: Color) {
        let thickness: f32 = grid::snapSize(self.shading().line, self.scale());
        self.shade(metrics, metrics.inner().bottom() - thickness, surface);
    }

    // a stripe along the top edge of a box between its corners
    pub(crate) fn stripe(&mut self, metrics: &BoxMetrics, thickness: f32, color: Color) {
        let outer: Rect = metrics.m_outer;
        let thickness: f32 = grid::snapSize(thickness, self.scale());
        let width: f32 = outer.w - metrics.m_radius * 2.0;
        self.stroke(Rect::new(outer.x + metrics.m_radius, outer.y, width, thickness), color);
    }

    // a rule inside the bottom edge of a rect
    pub(crate) fn underline(&mut self, rect: Rect, thickness: f32, color: Color) {
        let snapped: Rect = self.snap(rect);
        let thickness: f32 = grid::snapSize(thickness, self.scale());
        self.stroke(Rect::new(snapped.x, snapped.bottom() - thickness, snapped.w, thickness), color);
    }

    // colours blending from left to right at even steps
    pub(crate) fn sweep(&mut self, rect: Rect, colors: &[Color]) {
        let [first, rest @ ..] = colors else {
            return;
        };

        if rest.is_empty() {
            self.rect(rect, *first);
            return;
        }

        let step: f32 = rect.w / rest.len() as f32;
        for (index, pair) in colors.windows(2).enumerate() {
            let part: Rect = Rect::new(rect.x + step * index as f32, rect.y, step, rect.h);
            self.gradient(part, [pair[0], pair[1], pair[1], pair[0]]);
        }
    }

    // a sprite repeated from the top left at one texel per device pixel
    pub(crate) fn tiled(&mut self, sprite: &Sprite, rect: Rect) {
        let area: Rect = self.deviceRect(self.snap(rect));
        let tint: Color = self.faded(Color::WHITE);
        for rect in grid::tiles(area, sprite.m_size) {
            let part: Sprite = sprite.sub(Rect::fromPosSize(Vec2::ZERO, rect.size()));
            self.push(Shape::Sprite { sprite: part, rect, tint });
        }
    }

    // a ring just outside a box
    pub(crate) fn halo(&mut self, rect: Rect, radius: f32, thickness: f32, color: Color) {
        let metrics: BoxMetrics = self.metrics(rect, radius, thickness);
        if metrics.empty() || color.m_a <= 0.0 {
            return;
        }

        let radius: f32 = if metrics.m_radius > 0.0 {
            metrics.m_radius + metrics.m_border
        } else {
            0.0
        };
        self.border(metrics.m_outer.inset(-metrics.m_border), radius, metrics.m_border, color);
    }

    // a ring one device pixel wide just outside a rect
    pub(crate) fn outline(&mut self, rect: Rect, color: Color) {
        let pixel: f32 = self.pixel();
        let ring: Rect = self.snap(rect).inset(-pixel);
        self.border(ring, 0.0, pixel, color);
    }

    // one device pixel right and down
    pub(crate) fn shadowOffset(&self) -> Vec2 { Vec2::splat(self.pixel()) }

    pub(crate) fn pixel(&self) -> f32 { 1.0 / self.scale().max(f32::EPSILON) }

    fn across(&mut self, metrics: &BoxMetrics, top: f32, thickness: f32, clear: bool, color: Color) {
        let inset: f32 = if clear {
            metrics.m_border
        } else {
            metrics.m_border.max(metrics.m_radius)
        };
        let outer: Rect = metrics.m_outer;
        self.stroke(Rect::new(outer.x + inset, top, outer.w - inset * 2.0, thickness), color);
    }

    fn fillCore(&mut self, metrics: &BoxMetrics, color: Color) {
        if metrics.empty() || color.m_a <= 0.0 {
            return;
        }

        let radius: f32 = if metrics.m_border > 0.0 {
            (metrics.innerRadius() - trim::RADIUS * self.pixel()).max(0.0)
        } else {
            metrics.m_radius
        };
        if metrics.m_radius <= 0.0 {
            self.fill(metrics.inner(), color);
            return;
        }

        self.soft(metrics.inner(), radius, 0.0, color);
    }
}

#[cfg(test)]
mod tests {
    use super::super::Layer;
    use super::*;

    const RECT: Rect = Rect::new(0.0, 0.0, 40.0, 20.0);
    const FILL: Color = Color::rgba(0.0, 0.0, 1.0, 1.0);
    const EDGE: Color = Color::rgba(1.0, 0.0, 0.0, 0.5);

    fn shapes(painter: &Painter) -> Vec<Shape> {
        painter.m_commands[Layer::Panels as usize].iter().map(|command| command.m_shape.clone()).collect()
    }

    #[test]
    fn aFillStopsAtItsBorder() {
        let mut painter: Painter = Painter::new();
        painter.framed(RECT, 0.0, 1.0, FILL, EDGE);

        let shapes: Vec<Shape> = shapes(&painter);
        assert_eq!(shapes.len(), 5);

        assert!(matches!(shapes[0], Shape::Fill { rect, .. } if rect == Rect::new(1.0, 1.0, 38.0, 18.0)));
        assert!(matches!(shapes[1], Shape::Fill { color, .. } if color == Color::rgba(0.5, 0.0, 0.5, 1.0)));
    }

    #[test]
    fn aRoundedFillTrimsItsRadius() {
        let mut painter: Painter = Painter::new();
        painter.framed(RECT, 6.0, 1.0, FILL, EDGE);

        assert!(matches!(shapes(&painter)[0], Shape::Soft { radius, .. } if radius == 4.75));
    }

    #[test]
    fn aBandRuleClearsTheCornersOnlyBelowThem() {
        let mut painter: Painter = Painter::new();
        let metrics: BoxMetrics = painter.metrics(RECT, 6.0, 1.0);
        painter.bandRule(&metrics, 6.0, 2.0, FILL);
        painter.bandRule(&metrics, 10.0, 2.0, FILL);

        let shapes: Vec<Shape> = shapes(&painter);
        assert!(matches!(shapes[0], Shape::Fill { rect, .. } if rect == Rect::new(6.0, 4.0, 28.0, 2.0)));
        assert!(matches!(shapes[1], Shape::Fill { rect, .. } if rect == Rect::new(1.0, 8.0, 38.0, 2.0)));
    }
}
