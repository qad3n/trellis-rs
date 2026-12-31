use super::{BoxMetrics, Painter, Shape, grid};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_render::Sprite;

impl Painter {
    // a box whose fill stops where its border starts
    pub fn framed(&mut self, rect: Rect, thickness: f32, fill: Color, edge: Color) {
        let metrics: BoxMetrics = self.metrics(rect, thickness);
        let bordered: bool = edge.m_a > 0.0 && metrics.m_border > 0.0;
        if !bordered {
            self.rect(rect, fill);
            return;
        }

        if fill.m_a <= 0.0 {
            self.border(rect, thickness, edge);
            return;
        }

        // unsnapped edges are soft and would show a seam
        if !self.snapping() {
            self.rect(rect, fill);

            self.border(rect, thickness, edge);
            return;
        }

        self.fillCore(&metrics, fill);

        self.border(rect, thickness, edge.over(fill));
    }

    // a box whose fill blends from top to foot under its border
    pub fn blended(&mut self, rect: Rect, thickness: f32, [top, foot]: [Color; 2], edge: Color) {
        if top == foot {
            self.framed(rect, thickness, top, edge);
            return;
        }

        // solid edge hides fill below
        let area: Rect = if edge.m_a >= 1.0 && self.snapping() {
            self.metrics(rect, thickness).inner()
        } else {
            rect
        };
        self.gradient(area, [top, top, foot, foot]);

        self.border(rect, thickness, edge);
    }

    // part of box inside border
    pub(crate) fn part(&mut self, metrics: &BoxMetrics, part: Rect, color: Color) {
        let area: Rect = self.snap(part).intersection(&metrics.inner());
        if area.w <= 0.0 || area.h <= 0.0 || color.m_a <= 0.0 {
            return;
        }

        self.fill(area, color);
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
        self.across(metrics, top, thickness, color);
    }

    // a one pixel shade of a surface across a box
    pub(crate) fn shade(&mut self, metrics: &BoxMetrics, top: f32, surface: Color) {
        let thickness: f32 = grid::snapSize(self.shading().line, self.scale());
        self.across(metrics, top, thickness, surface.scaled(self.shading().factor));
    }

    // the shade at the foot of a floating box
    pub(crate) fn footShade(&mut self, metrics: &BoxMetrics, surface: Color) {
        let thickness: f32 = grid::snapSize(self.shading().line, self.scale());
        self.shade(metrics, metrics.inner().bottom() - thickness, surface);
    }

    // stripe along top edge
    pub(crate) fn stripe(&mut self, metrics: &BoxMetrics, thickness: f32, color: Color) {
        let outer: Rect = metrics.m_outer;
        let thickness: f32 = grid::snapSize(thickness, self.scale());
        self.stroke(Rect::new(outer.x, outer.y, outer.w, thickness), color);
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
    pub(crate) fn halo(&mut self, rect: Rect, thickness: f32, color: Color) {
        let metrics: BoxMetrics = self.metrics(rect, thickness);
        if metrics.empty() || color.m_a <= 0.0 {
            return;
        }

        self.border(metrics.m_outer.inset(-metrics.m_border), metrics.m_border, color);
    }

    // a ring one device pixel wide just outside a rect
    pub(crate) fn outline(&mut self, rect: Rect, color: Color) {
        let pixel: f32 = self.pixel();
        let ring: Rect = self.snap(rect).inset(-pixel);
        self.border(ring, pixel, color);
    }

    // one device pixel right and down
    pub(crate) fn shadowOffset(&self) -> Vec2 { Vec2::splat(self.pixel()) }

    pub(crate) fn pixel(&self) -> f32 { 1.0 / self.scale().max(f32::EPSILON) }

    fn across(&mut self, metrics: &BoxMetrics, top: f32, thickness: f32, color: Color) {
        let inner: Rect = metrics.inner();
        self.stroke(Rect::new(inner.x, top, inner.w, thickness), color);
    }

    fn fillCore(&mut self, metrics: &BoxMetrics, color: Color) {
        if metrics.empty() || color.m_a <= 0.0 {
            return;
        }

        self.fill(metrics.inner(), color);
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
        painter.framed(RECT, 1.0, FILL, EDGE);

        let shapes: Vec<Shape> = shapes(&painter);
        assert_eq!(shapes.len(), 5);

        assert!(matches!(shapes[0], Shape::Fill { rect, .. } if rect == Rect::new(1.0, 1.0, 38.0, 18.0)));
        assert!(matches!(shapes[1], Shape::Fill { color, .. } if color == Color::rgba(0.5, 0.0, 0.5, 1.0)));
    }

    #[test]
    fn aBandRuleStopsAtTheBorder() {
        let mut painter: Painter = Painter::new();
        let metrics: BoxMetrics = painter.metrics(RECT, 1.0);
        painter.bandRule(&metrics, 10.0, 2.0, FILL);

        assert!(matches!(shapes(&painter)[0], Shape::Fill { rect, .. } if rect == Rect::new(1.0, 8.0, 38.0, 2.0)));
    }
}
