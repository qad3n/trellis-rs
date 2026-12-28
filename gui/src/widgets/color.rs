use super::popup::{self, Side};
use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::theme::{Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, inverseLerp};

// hue stops a hue bar blends between, red to red in sixths
const HUES: [f32; 7] = [0.0, 1.0 / 6.0, 2.0 / 6.0, 3.0 / 6.0, 4.0 / 6.0, 5.0 / 6.0, 1.0];
// checker squares across an alpha bar's height
const CHECKS: f32 = 2.0;
// the light key of a swatch's chosen edge
const CHOSEN: &str = "chosen";

// hue, saturation and value kept apart from the colour so hue survives a grey
#[derive(Clone, Debug, Default)]
struct Picking {
    m_hsv: (f32, f32, f32),
    m_seen: Option<[u8; 4]>,
    m_hex: String,
}

// saturation across and value down a square, both 0 to 1
fn svAt(point: Vec2, square: Rect) -> (f32, f32) {
    let saturation: f32 = inverseLerp(square.x, square.right(), point.x);
    let value: f32 = 1.0 - inverseLerp(square.y, square.bottom(), point.y);
    (saturation, value)
}

// hue in turns down a bar
fn hueAt(y: f32, bar: Rect) -> f32 { inverseLerp(bar.y, bar.bottom(), y) }

// the colour as hex text, alpha only when it is not opaque
fn hexText(color: Color) -> String {
    let [r, g, b, a]: [u8; 4] = color.toRgba8();
    if a == u8::MAX {
        return format!("#{r:02x}{g:02x}{b:02x}");
    }
    format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
}

impl<'f> Ui<'f> {
    // a swatch that opens a picker with a saturation and value square, hue bar, alpha bar and hex field
    pub fn colorPicker(&mut self, color: &mut Color) -> Response<'_, 'f> {
        let id: Id = self.makeId("color");
        let theme: Theme = *self.theme();
        let rect: Rect = self.place(Vec2::new(theme.sizes.control * 2.0, theme.sizes.control));
        let mut state: ItemState = self.interact(id, rect, Sense::click().focusable());
        if state.m_clicked {
            let open: bool = popup::opened(self, id);
            popup::set(self, id, !open);
        }

        let before: Color = *color;
        let width: f32 = theme.sizes.picker + theme.spacing.sm + theme.sizes.control;
        popup::show(self, id, rect, Side::Below, width, |ui| ui.colorEditor(id, color));

        state.m_changed = *color != before;
        self.add(state, Look::Swatch(*color))
    }

    // one colour to pick from a set, its edge lights while it is the chosen one
    pub fn swatch(&mut self, color: Color, chosen: bool) -> Response<'_, 'f> {
        let id: Id = self.makeId("swatch");
        let side: f32 = self.theme().sizes.control;
        let rect: Rect = self.place(Vec2::new(side, side));
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        self.add(state, Look::Ink { color, chosen })
    }

    fn colorEditor(&mut self, id: Id, color: &mut Color) {
        let theme: Theme = *self.theme();
        let seen: [u8; 4] = color.toRgba8();
        let picking: &mut Picking = self.state::<Picking>(id);
        if picking.m_seen != Some(seen) {
            picking.m_hsv = color.toHsv();
            picking.m_hex = hexText(*color);
            picking.m_seen = Some(seen);
        }

        let (mut hue, mut saturation, mut value): (f32, f32, f32) = picking.m_hsv;
        let mut alpha: f32 = color.m_a;
        let side: f32 = theme.sizes.picker;
        let row: Rect = self.place(Vec2::new(side + theme.spacing.sm + theme.sizes.control, side));
        let square: Rect = Rect::new(row.x, row.y, side, side);
        let bar: Rect = Rect::new(square.right() + theme.spacing.sm, row.y, theme.sizes.control, side);
        let width: f32 = self.available().w;
        let strip: Rect = self.place(Vec2::new(width, theme.sizes.thumb));

        let pointer: Option<Vec2> = self.events().pointer();
        let sv: ItemState = self.interact(id.with("square"), square, Sense::drag());
        let hues: ItemState = self.interact(id.with("hue"), bar, Sense::drag());
        let alphas: ItemState = self.interact(id.with("alpha"), strip, Sense::drag());
        if let Some(point) = pointer {
            if sv.m_pressed {
                (saturation, value) = svAt(point, square);
            }

            if hues.m_pressed {
                hue = hueAt(point.y, bar);
            }

            if alphas.m_pressed {
                alpha = inverseLerp(strip.x, strip.right(), point.x);
            }
        }

        let moved: bool = sv.m_pressed || hues.m_pressed || alphas.m_pressed;
        if moved {
            *color = Color::fromHsv(hue, saturation, value, alpha);
        }

        let mut hex: String = std::mem::take(&mut self.state::<Picking>(id).m_hex);
        let typed: bool = self.input(&mut hex, "#rrggbbaa").tip("Hex colour, six or eight digits").changed();
        if let Some(parsed) = Color::parseHex(hex.trim()).filter(|_| typed) {
            *color = parsed;
        }

        let picking: &mut Picking = self.state::<Picking>(id);
        picking.m_hex = if moved { hexText(*color) } else { hex };
        if moved {
            picking.m_hsv = (hue, saturation, value);
            picking.m_seen = Some(color.toRgba8());
        }
        self.paintPicker(square, bar, strip, (hue, saturation, value), *color);
    }

    fn paintPicker(&mut self, square: Rect, bar: Rect, strip: Rect, hsv: (f32, f32, f32), color: Color) {
        let theme: Theme = *self.theme();
        let (hue, saturation, value): (f32, f32, f32) = hsv;
        let pure: Color = Color::fromHsv(hue, 1.0, 1.0, 1.0);
        let clear: Color = Color::BLACK.withAlpha(0.0);
        let ring: f32 = theme.sizes.thumb * 0.5;
        let edge: Color = theme.palette.get(Slot::Border);
        let ink: Color = theme.palette.get(Slot::Text);
        let marker: Vec2 = Vec2::new(square.x + saturation * square.w, square.y + (1.0 - value) * square.h);
        let level: f32 = bar.y + hue * bar.h;
        let opaque: Color = color.withAlpha(1.0);
        let check: f32 = strip.h / CHECKS;

        let painter: &mut Painter = self.painter();
        painter.gradient(square, [Color::WHITE, pure, pure, Color::WHITE]);
        painter.gradient(square, [clear, clear, Color::BLACK, Color::BLACK]);
        painter.border(square, 0.0, theme.sizes.border, edge);
        painter.ring(marker, ring, theme.sizes.border, ink);

        let span: f32 = bar.h / (HUES.len() - 1) as f32;
        for (index, pair) in HUES.windows(2).enumerate() {
            let top: Color = Color::fromHsv(pair[0], 1.0, 1.0, 1.0);
            let bottom: Color = Color::fromHsv(pair[1], 1.0, 1.0, 1.0);
            let band: Rect = Rect::new(bar.x, bar.y + index as f32 * span, bar.w, span);
            painter.gradient(band, [top, top, bottom, bottom]);
        }
        painter.border(bar, 0.0, theme.sizes.border, edge);
        painter.hline(bar.x, bar.right(), level, theme.sizes.bar, ink);

        let columns: usize = (strip.w / check).ceil() as usize;
        for column in 0..columns {
            for line in 0..CHECKS as usize {
                let dark: bool = (column + line) % 2 == 0;
                let tile: Rect =
                    Rect::new(strip.x + column as f32 * check, strip.y + line as f32 * check, check, check);
                let slot: Slot = if dark { Slot::Widget } else { Slot::MutedText };
                painter.rect(tile.intersection(&strip), theme.palette.get(slot));
            }
        }
        painter.gradient(strip, [opaque.withAlpha(0.0), opaque, opaque, opaque.withAlpha(0.0)]);
        painter.border(strip, 0.0, theme.sizes.border, edge);
        painter.vline(strip.x + color.m_a * strip.w, strip.y, strip.bottom(), theme.sizes.bar, ink);
    }
}

pub(crate) fn paintSwatch(ui: &mut Ui<'_>, item: &Item, color: Color) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let edge: Color = super::edge(ui, state);
    let inner: Rect = rect.inset(theme.spacing.xs);
    let half: Rect = Rect::new(inner.center().x, inner.y, inner.w * 0.5, inner.h);
    let fill: Color = super::fill(ui, state, super::Tone::Normal.fills(&theme));
    let painter: &mut Painter = ui.painter();
    super::frame(painter, &theme, rect, fill, edge);

    painter.rect(inner, color.withAlpha(1.0));
    painter.rect(half, color);
}

pub(crate) fn paintInk(ui: &mut Ui<'_>, item: &Item, color: Color, chosen: bool) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let lit: f32 = ui.light(state.m_id.with(CHOSEN), chosen);
    let edge: Color = super::edge(ui, state).lerp(ui.color(Slot::Accent), lit);
    let fill: Color = super::fill(ui, state, super::Tone::Normal.fills(&theme));
    let inner: Rect = state.m_rect.inset(theme.spacing.xs);
    let painter: &mut Painter = ui.painter();
    super::frame(painter, &theme, state.m_rect, fill, edge);

    painter.rect(inner, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    const SKY: Color = Color::hex(0x00AAFF);
    const NAVY: Color = Color::hex(0x123456);

    #[test]
    fn pickerPositionsMapToHsv() {
        let square: Rect = Rect::new(10.0, 10.0, 20.0, 20.0);
        assert_eq!(svAt(Vec2::new(10.0, 10.0), square), (0.0, 1.0));
        assert_eq!(svAt(Vec2::new(30.0, 30.0), square), (1.0, 0.0));
        assert_eq!(svAt(Vec2::new(20.0, 0.0), square), (0.5, 1.0));
        assert_eq!(hueAt(20.0, square), 0.5);
        assert_eq!(hueAt(50.0, square), 1.0);
    }

    #[test]
    fn hexKeepsAlphaOnlyWhenSeeThrough() {
        assert_eq!(hexText(SKY), "#00aaff");
        assert_eq!(hexText(SKY.withAlpha(0.0)), "#00aaff00");
        assert_eq!(Color::parseHex(&hexText(NAVY)).map(Color::toRgba8), Some(NAVY.toRgba8()));
    }
}
