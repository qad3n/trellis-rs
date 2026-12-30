use crate::context::{Id, Ui};
use crate::menu::Backdrop;
use crate::paint::{Painter, grid};
use crate::theme::style::{CrownStyle, TextureStyle};
use crate::theme::{Palette, Slot, Style, Theme};
use trellis_core::math::{Color, Rect};
use trellis_render::{PixelCanvas, Sprite};

// device pixels one texture sprite aims to span
const SPAN: usize = 256;

// room a window style leaves for content
pub(crate) fn within(rect: Rect, skin: &Style, scale: f32) -> Rect {
    let rings: f32 = skin.frame.rings.iter().map(|ring| grid::snapSize(ring.width, scale)).sum();
    rect.inset(rings).splitTop(crownHeight(&skin.crown)).1
}

fn crownHeight(crown: &CrownStyle) -> f32 {
    if crown.colors.is_empty() {
        0.0
    } else {
        crown.inset + crown.height
    }
}

fn weave(texture: &TextureStyle, shades: &[Color], cell: usize) -> PixelCanvas {
    let (wide, tall): (usize, usize) = (texture.rows.width() * cell, texture.rows.height() * cell);
    let (width, height): (usize, usize) = ((SPAN / wide).max(1) * wide, (SPAN / tall).max(1) * tall);
    let mut canvas: PixelCanvas = PixelCanvas::new(width as u32, height as u32);
    for y in 0..height {
        for x in 0..width {
            canvas.set(x as i32, y as i32, shades[texture.rows.cell(x / cell, y / cell)]);
        }
    }
    canvas
}

impl Ui<'_> {
    // window colour with its texture on top
    pub(crate) fn backing(&mut self, rect: Rect, radius: f32) {
        let theme: Theme = *self.theme();
        self.painter().roundRect(rect, radius, theme.palette.get(Slot::Window));

        let Some(sprite) = self.texture() else {
            return;
        };

        // round corners keep plain colour
        let middle: Rect = Rect::new(rect.x + radius, rect.y, rect.w - radius * 2.0, rect.h);
        self.painter().tiled(&sprite, middle);

        if radius <= 0.0 {
            return;
        }

        for x in [rect.x, rect.right() - radius] {
            self.painter().tiled(&sprite, Rect::new(x, rect.y + radius, radius, rect.h - radius * 2.0));
        }
    }

    // everything of a window below its content and frame
    pub(crate) fn windowBase(&mut self, rect: Rect, band: Rect, backdrop: Option<&Backdrop>) {
        let theme: Theme = *self.theme();
        let radius: f32 = theme.windowRadius();
        self.backing(rect, radius);

        if let Some(backdrop) = backdrop {
            backdrop.draw(self, rect.inset(theme.sizes.border));
        }

        if band.h > 0.0 {
            super::headBand(self.painter(), &theme, band, (radius - band.x + rect.x).max(0.0));
        }
    }

    // window texture alone over a plain area
    pub(crate) fn cloth(&mut self, rect: Rect) {
        if let Some(sprite) = self.texture() {
            self.painter().tiled(&sprite, rect);
        }
    }

    fn texture(&mut self) -> Option<Sprite> {
        let theme: &Theme = self.theme();
        let (texture, palette): (TextureStyle, Palette) = (theme.style.texture, theme.palette);
        if texture.rows.empty() {
            return None;
        }

        let scale: f32 = self.painter().scale();
        let cell: usize = grid::roundHalfUp(texture.cell * scale).max(1.0) as usize;
        let shades: Vec<Color> = texture.colors.iter().map(|tint| tint.color(&palette)).collect();
        let bytes: Vec<[u8; 4]> = shades.iter().map(|shade| shade.toRgba8()).collect();
        let id: Id = Id::new(("texture", texture.rows, bytes, cell));
        let make = || weave(&texture, &shades, cell);
        self.m_gui.m_common.borrow_mut().m_pictures.made(self.m_gpu, id, 0, make)
    }

    // frame rings or the plain border with the crown inside
    pub(crate) fn surround(&mut self, rect: Rect, radius: f32) {
        let theme: Theme = *self.theme();
        let painter: &mut Painter = self.painter();
        if theme.style.frame.rings.is_empty() {
            painter.border(rect, radius, theme.sizes.border, theme.palette.get(Slot::Border));

            crown(painter, &theme, rect);
            return;
        }

        let (mut room, mut radius): (Rect, f32) = (rect, radius);
        for ring in theme.style.frame.rings.iter() {
            let width: f32 = grid::snapSize(ring.width, painter.scale());
            painter.border(room, radius, width, ring.color.color(&theme.palette));

            room = room.inset(width);
            radius = (radius - width).max(0.0);
        }
        crown(painter, &theme, room);
    }
}

fn crown(painter: &mut Painter, theme: &Theme, rect: Rect) {
    let look: CrownStyle = theme.style.crown;
    if look.colors.is_empty() {
        return;
    }

    if let Some(back) = look.back {
        let area: Rect = Rect::new(rect.x, rect.y, rect.w, crownHeight(&look));
        painter.rect(area, back.color(&theme.palette));
    }

    let strip: Rect = Rect::new(rect.x + look.inset, rect.y + look.inset, rect.w - look.inset * 2.0, look.height);
    let colors: Vec<Color> = look.colors.iter().map(|tint| tint.color(&theme.palette)).collect();
    painter.sweep(strip, &colors);

    let foot: Rect = strip.splitBottom(look.foot).1;
    painter.rect(foot, look.foot_color.color(&theme.palette));
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Rect = Rect::new(10.0, 10.0, 200.0, 100.0);
    const FRAMED: &str = "[style.frame]\nrings = [{ color = \"border\", width = 1.0 }, { color = \"text\", width = 3.0 }]\n\
         [style.crown]\ncolors = [\"accent\"]\ninset = 1.0\n";

    #[test]
    fn contentStartsInsideTheFrameAndBelowTheCrown() {
        assert_eq!(within(WINDOW, &Style::default(), 1.0), WINDOW);

        let skin: Style = Theme::parse(FRAMED).unwrap().style;
        assert_eq!(within(WINDOW, &skin, 1.0), Rect::new(14.0, 17.0, 192.0, 89.0));
        assert_eq!(within(WINDOW, &skin, 2.0), Rect::new(14.0, 17.0, 192.0, 89.0));
    }

    #[test]
    fn aWeaveHoldsWholeTilesOfWholeCells() {
        let skin: Style =
            Theme::parse("[style.texture]\nrows = [\"001\"]\ncolors = [\"#000000\", \"#ffffff\"]\n").unwrap().style;
        let canvas: PixelCanvas = weave(&skin.texture, &[Color::BLACK, Color::WHITE], 2);
        assert_eq!((canvas.width(), canvas.height()), (252, 256));
        assert_eq!([3, 4, 5, 6].map(|x| canvas.get(x, 0)[0]), [0, 255, 255, 0]);
    }
}
