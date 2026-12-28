use super::field::{self, Field, Spec};
use super::number::{self, Bounds, Scrub};
use super::popup::{self, Side};
use super::{Look, check, slider};
use crate::context::{Id, Ui};
use crate::layout::Align;
use crate::paint::{Painter, grid};
use crate::response::{ItemState, Response, Sense};
use crate::text::{CharFilter, EditResult, TextStyle};
use crate::theme::{Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::easing::rainbowHue;
use trellis_core::math::{Color, Rect, inverseLerp, lerp};
use trellis_render::{PixelCanvas, Sprite};

mod layout {
    pub const PAD: f32 = 12.0;
    pub const SQUARE: f32 = 120.0;
    pub const BAR: f32 = 14.0;
    pub const PREVIEW: f32 = 40.0;
    pub const PREVIEW_GAP: f32 = 14.0;
    pub const GAP: f32 = 8.0;
    pub const HEX: f32 = 20.0;
    pub const RAINBOW: f32 = 22.0;
    pub const CHECK: f32 = 16.0;
    pub const SPEED: f32 = 18.0;
    pub const SPEED_GAP: f32 = 6.0;
    pub const SPEED_LABEL: f32 = 56.0;
    pub const SPEED_VALUE: f32 = 48.0;
    pub const TRACK_GAP: f32 = 4.0;
    pub const INNER: f32 = SQUARE + GAP + BAR + PREVIEW_GAP + PREVIEW;
    pub const WIDTH: f32 = INNER + PAD * 2.0;
}

mod cross {
    pub const CORE: f32 = 1.0;
    pub const CORE_ARM: f32 = 4.0;
    pub const HALO_ARM: f32 = 5.0;
    pub const BAR: f32 = 2.0;
    // how far a bar cursor stays from the ends
    pub const INSET: f32 = 2.0;
}

mod checker {
    pub const SIDE: i32 = 64;
    pub const CELL: i32 = 4;
    pub const LIGHT: u32 = 0x666666;
    pub const DARK: u32 = 0x404040;
}

const SPEED_STEP: f32 = 0.01;
const HEX_DIGITS: usize = 8;
const HEX_PLAIN: usize = 6;
// hue stops of the hue bar in sixths
const HUES: usize = 6;

// a colour that runs through every hue over time
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rainbow {
    pub m_on: bool,
    pub m_speed: f32,
}

impl Rainbow {
    pub const SPEED_MIN: f32 = 0.1;
    pub const SPEED_MAX: f32 = 5.0;

    pub fn new() -> Self { Self { m_on: false, m_speed: 1.0 } }

    // the colour to show at a time and the stored one while it is off
    pub fn shown(self, stored: Color, time: f64) -> Color {
        if !self.m_on {
            return stored;
        }

        Color::fromHsv(rainbowHue(time, self.m_speed), 1.0, 1.0, stored.m_a)
    }

    // the same in whole hue steps
    pub fn stepped(self, stored: Color, time: f64, step: f32) -> Color {
        if !self.m_on || step <= 0.0 {
            return self.shown(stored, time);
        }

        let hue: f32 = (rainbowHue(time, self.m_speed) / step).floor() * step;
        Color::fromHsv(hue, 1.0, 1.0, stored.m_a)
    }
}

impl Default for Rainbow {
    fn default() -> Self { Self::new() }
}

// hue saturation and value kept apart so hue survives a grey
#[derive(Clone, Debug, Default)]
struct Picking {
    m_hsv: (f32, f32, f32),
    m_seen: Option<[u8; 4]>,
    m_hex: String,
    // the pointer was inside since it opened
    m_entered: bool,
}

// where each part of the open picker sits
#[derive(Clone, Copy, Debug)]
struct Parts {
    m_popup: Rect,
    m_square: Rect,
    m_hue: Rect,
    m_alpha: Rect,
    m_preview: Rect,
    m_hex: Rect,
    m_rainbow: Rect,
    m_speed: Rect,
}

impl Parts {
    fn new(popup: Rect) -> Self {
        let left: f32 = popup.x + layout::PAD;
        let square: Rect = Rect::new(left, popup.y + layout::PAD, layout::SQUARE, layout::SQUARE);
        let hue: Rect = Rect::new(square.right() + layout::GAP, square.y, layout::BAR, square.h);
        let line = |top: f32, height: f32| Rect::new(left, top, layout::INNER, height);
        let alpha: Rect = line(square.bottom() + layout::GAP, layout::BAR);
        let hex: Rect = line(alpha.bottom() + layout::GAP, layout::HEX);
        let rainbow: Rect = line(hex.bottom() + layout::GAP, layout::RAINBOW);
        Self {
            m_popup: popup,
            m_square: square,
            m_hue: hue,
            m_alpha: alpha,
            m_preview: Rect::new(hue.right() + layout::PREVIEW_GAP, square.y, layout::PREVIEW, square.h),
            m_hex: hex,
            m_rainbow: rainbow,
            m_speed: line(rainbow.bottom() + layout::SPEED_GAP, layout::SPEED),
        }
    }

    // height with the rainbow rows that show
    fn height(rainbow: Option<Rainbow>) -> f32 {
        let parts: Self = Self::new(Rect::new(0.0, 0.0, layout::WIDTH, 0.0));
        let last: Rect = match rainbow {
            Some(Rainbow { m_on: true, .. }) => parts.m_speed,
            Some(_) => parts.m_rainbow,
            None => parts.m_hex,
        };
        last.bottom() + layout::PAD
    }

    fn check(&self) -> Rect {
        let row: Rect = self.m_rainbow;
        Rect::new(row.x, row.y + (row.h - layout::CHECK) * 0.5, layout::CHECK, layout::CHECK)
    }

    fn track(&self) -> Rect {
        let row: Rect = self.m_speed;
        let left: f32 = row.x + layout::SPEED_LABEL;
        let width: f32 = row.right() - layout::SPEED_VALUE - left - layout::TRACK_GAP;
        Rect::new(left, row.y, width, row.h)
    }
}

// saturation across and value down a square, both 0 to 1
fn svAt(point: Vec2, square: Rect) -> (f32, f32) {
    let saturation: f32 = inverseLerp(square.x, square.right(), point.x);
    let value: f32 = 1.0 - inverseLerp(square.y, square.bottom(), point.y);
    (saturation, value)
}

// hue in turns up a bar
fn hueAt(y: f32, bar: Rect) -> f32 { 1.0 - inverseLerp(bar.y, bar.bottom(), y) }

fn cleaned(text: &str) -> String {
    text.chars().filter(char::is_ascii_hexdigit).take(HEX_DIGITS).map(|digit| digit.to_ascii_uppercase()).collect()
}

// six digits leave the alpha alone and other lengths are still being typed
fn typed(text: &str, alpha: f32) -> Option<Color> {
    let color: Color = Color::parseHex(text)?;
    match text.len() {
        HEX_PLAIN => Some(color.withAlpha(alpha)),
        HEX_DIGITS => Some(color),
        _ => None,
    }
}

fn checkerCanvas() -> PixelCanvas {
    let mut canvas: PixelCanvas = PixelCanvas::new(checker::SIDE as u32, checker::SIDE as u32);
    for y in 0..checker::SIDE {
        for x in 0..checker::SIDE {
            let light: bool = (x / checker::CELL + y / checker::CELL) % 2 == 0;
            canvas.set(x, y, Color::hex(if light { checker::LIGHT } else { checker::DARK }));
        }
    }
    canvas
}

impl<'f> Ui<'f> {
    // a swatch that opens a picker with a saturation and value square, hue bar, alpha bar and hex field
    pub fn colorPicker(&mut self, color: &mut Color) -> Response<'_, 'f> { self.pick(color, None) }

    // the same with a switch that runs the colour through every hue
    pub fn colorPickerRainbow(&mut self, color: &mut Color, rainbow: &mut Rainbow) -> Response<'_, 'f> {
        self.pick(color, Some(rainbow))
    }

    fn pick(&mut self, color: &mut Color, mut rainbow: Option<&mut Rainbow>) -> Response<'_, 'f> {
        let id: Id = self.makeId("color");
        let side: Vec2 = Vec2::splat(super::color::SWATCH);
        let rect: Rect = Rect::fromPosSize(self.place(side).pos(), side);
        let mut state: ItemState = self.interact(id, rect, Sense::click().focusable());
        if state.m_clicked {
            let open: bool = popup::opened(self, id);
            popup::set(self, id, !open);

            self.state::<Picking>(id).m_entered = false;
        }

        let before: (Color, Option<Rainbow>) = (*color, rainbow.as_deref().copied());
        popup::show(self, id, rect, Side::Beside, layout::WIDTH, |ui| {
            ui.colorEditor(id, color, rainbow.as_deref_mut())
        });

        let after: (Color, Option<Rainbow>) = (*color, rainbow.as_deref().copied());
        state.m_changed = after != before;

        let shown: Color = after.1.unwrap_or_default().shown(*color, self.time());
        self.add(state, Look::Swatch(shown))
    }

    fn colorEditor(&mut self, id: Id, color: &mut Color, rainbow: Option<&mut Rainbow>) {
        let theme: Theme = *self.theme();
        let edge: Vec2 = Vec2::new(theme.sizes.border, theme.sizes.border.max(theme.rounding.popup));
        let size: Vec2 = Vec2::new(layout::WIDTH, Parts::height(rainbow.as_deref().copied()));
        let area: Rect = self.place(size - edge * 2.0);
        let parts: Parts = Parts::new(Rect::fromPosSize(area.pos() - edge, size));

        self.readColor(id, *color);

        let held: bool = self.dragColor(id, &parts, color);
        let hsv: (f32, f32, f32) = self.state::<Picking>(id).m_hsv;
        let shown: Color = rainbow.as_deref().copied().unwrap_or_default().shown(*color, self.time());
        self.paintPicker(&parts, hsv, *color, shown);

        self.hexField(id, parts.m_hex, color);

        let sped: bool = rainbow.is_some_and(|rainbow| self.rainbowRows(id, &parts, rainbow));
        self.depart(id, parts.m_popup, held || sped);
    }

    // takes over a colour changed from outside
    fn readColor(&mut self, id: Id, color: Color) {
        let seen: Option<[u8; 4]> = Some(color.toRgba8());
        let picking: &mut Picking = self.state::<Picking>(id);
        if picking.m_seen != seen {
            picking.m_hsv = color.toHsv();
            picking.m_seen = seen;
        }
    }

    // true while a hand holds the square or a bar
    fn dragColor(&mut self, id: Id, parts: &Parts, color: &mut Color) -> bool {
        let square: ItemState = self.interact(id.with("square"), parts.m_square, Sense::drag());
        let hues: ItemState = self.interact(id.with("hue"), parts.m_hue, Sense::drag());
        let alphas: ItemState = self.interact(id.with("alpha"), parts.m_alpha, Sense::drag());
        let held: bool = square.m_pressed || hues.m_pressed || alphas.m_pressed;
        let Some(point) = self.events().pointer().filter(|_| held) else {
            return held;
        };

        let picking: &mut Picking = self.state::<Picking>(id);
        let (mut hue, mut saturation, mut value): (f32, f32, f32) = picking.m_hsv;
        let mut alpha: f32 = color.m_a;
        if square.m_pressed {
            (saturation, value) = svAt(point, parts.m_square);
        } else if hues.m_pressed {
            hue = hueAt(point.y, parts.m_hue);
        } else {
            alpha = inverseLerp(parts.m_alpha.x, parts.m_alpha.right(), point.x);
        }
        *color = Color::fromHsv(hue, saturation, value, alpha);
        picking.m_hsv = (hue, saturation, value);
        picking.m_seen = Some(color.toRgba8());
        true
    }

    fn hexField(&mut self, id: Id, row: Rect, color: &mut Color) {
        let ink: Color = self.color(Slot::Text);
        self.caption(Rect::new(row.x, row.y, layout::BAR, row.h), "#", TextStyle::Body, Align::Start, ink);

        let field: Id = id.with("hex");
        let focused: bool = self.focused() == Some(field);
        let mut text: String = std::mem::take(&mut self.state::<Picking>(id).m_hex);
        if !focused {
            text = color.toHex();
        }

        let spec: Spec = Spec::line(CharFilter::Hex);
        let rect: Rect = Rect::new(row.x + layout::BAR, row.y, row.w - layout::BAR, row.h);
        let (state, result): (ItemState, EditResult) = field::edit(self, field, rect, &mut text, spec);

        text = cleaned(&text);
        if let Some(parsed) = typed(&text, color.m_a).filter(|_| result.m_changed) {
            *color = parsed;
        }

        let look: Look = Look::Field(Field::new(&text, "", spec));

        self.state::<Picking>(id).m_hex = text;

        self.add(state, look).tip("Hex colour in six or eight digits");
    }

    // true while a hand holds the speed track
    fn rainbowRows(&mut self, id: Id, parts: &Parts, rainbow: &mut Rainbow) -> bool {
        let theme: Theme = *self.theme();
        let ink: Color = theme.palette.get(Slot::Text);
        let square: Rect = parts.check();
        let row: Rect = parts.m_rainbow;
        let over: bool = self.interact(id.with("rainbow row"), row, Sense::hover()).m_hovered;
        let state: ItemState = self.interact(id.with("rainbow"), square, Sense::click().focusable());
        if state.m_clicked {
            rainbow.m_on = !rainbow.m_on;
        }

        let body: crate::theme::Paint = check::body(self, state.m_id, rainbow.m_on, over || state.m_hovered);
        super::frame(self.painter(), &theme, square, body.m_fill, body.m_border);

        let left: f32 = square.right() + layout::GAP;
        let label: Rect = Rect::new(left, row.y, row.right() - left, row.h);
        self.caption(label, "Rainbow", TextStyle::Strong, Align::Start, ink);

        if !rainbow.m_on {
            return false;
        }

        self.animate();
        self.speedRow(id.with("speed"), parts, &mut rainbow.m_speed)
    }

    fn speedRow(&mut self, id: Id, parts: &Parts, speed: &mut f32) -> bool {
        let row: Rect = parts.m_speed;
        let bar: Rect = parts.track();
        let bounds: Bounds = Bounds::new(&(Rainbow::SPEED_MIN..=Rainbow::SPEED_MAX), SPEED_STEP);
        let ink: Color = self.color(Slot::Text);
        let label: Rect = Rect::new(row.x, row.y, layout::SPEED_LABEL, row.h);
        let caption: ItemState = self.interact(id.with("label"), label, Sense::click());
        if caption.m_doubleClicked {
            number::startEdit(self, id, &speed.to_string());
        }

        self.caption(label, "Speed", TextStyle::Strong, Align::Start, ink);

        if self.state::<Scrub>(id).m_editing {
            let rect: Rect = Rect::new(bar.x, row.y, row.right() - bar.x, row.h);
            let mut value: f64 = f64::from(*speed);
            let (state, look): (ItemState, Look) = number::editValue(self, id, rect, &mut value, bounds);

            *speed = value as f32;

            self.add(state, look);
            return true;
        }

        let state: ItemState = self.interact(id, bar, Sense::drag().focusable());
        if let Some(pointer) = self.events().pointer().filter(|_| state.m_pressed) {
            let ratio: f32 = slider::ratioAt(bar, self.theme().sizes.thumb, pointer.x);
            *speed = lerp(Rainbow::SPEED_MIN, Rainbow::SPEED_MAX, ratio);
        }

        let ratio: f32 = inverseLerp(Rainbow::SPEED_MIN, Rainbow::SPEED_MAX, *speed);
        slider::paintTrack(self, &state, bar, ratio);

        let muted: Color = self.color(Slot::MutedText);
        let shown: String = format!("{}x", bounds.format(f64::from(*speed)));
        let value: Rect = Rect::new(row.right() - layout::SPEED_VALUE, row.y, layout::SPEED_VALUE, row.h);
        self.caption(value, &shown, TextStyle::Compact, Align::End, muted);
        state.m_pressed
    }

    // shuts the picker once the pointer was in and left
    fn depart(&mut self, id: Id, popup: Rect, held: bool) {
        let Some(point) = self.events().pointer().filter(|_| !held) else {
            return;
        };

        let inside: bool = popup.contains(point);
        let picking: &mut Picking = self.state::<Picking>(id);
        let left: bool = picking.m_entered && !inside;

        picking.m_entered |= inside;

        if left {
            popup::set(self, id, false);

            self.repaint();
        }
    }

    pub(crate) fn checker(&mut self) -> Option<Sprite> {
        let id: Id = Id::new("picker checker");
        self.m_gui.m_common.borrow_mut().m_pictures.made(self.m_gpu, id, 0, checkerCanvas)
    }

    fn paintPicker(&mut self, parts: &Parts, hsv: (f32, f32, f32), color: Color, shown: Color) {
        let checker: Option<Sprite> = self.checker();
        let edge: Color = self.color(Slot::WidgetPressed);
        let (hue, saturation, value): (f32, f32, f32) = hsv;
        let pure: Color = Color::fromHsv(hue, 1.0, 1.0, 1.0);
        let opaque: Color = Color::fromHsv(hue, saturation, value, 1.0);
        let clear: Color = Color::CLEAR;
        let (square, bar, strip): (Rect, Rect, Rect) = (parts.m_square, parts.m_hue, parts.m_alpha);
        let painter: &mut Painter = self.painter();
        painter.gradient(square, [Color::WHITE, pure, pure, Color::WHITE]);
        painter.gradient(square, [clear, clear, Color::BLACK, Color::BLACK]);

        let at: Vec2 = Vec2::new(square.x + saturation * square.w, square.y + (1.0 - value) * square.h);
        svCursor(painter, at);

        let span: f32 = bar.h / HUES as f32;
        for index in 0..HUES {
            let stop = |step: usize| Color::fromHsv(1.0 - step as f32 / HUES as f32, 1.0, 1.0, 1.0);
            let (top, bottom): (Color, Color) = (stop(index), stop(index + 1));
            painter.gradient(Rect::new(bar.x, bar.y + index as f32 * span, bar.w, span), [top, top, bottom, bottom]);
        }

        let level: f32 = (bar.y + (1.0 - hue) * bar.h).clamp(bar.y + cross::INSET, bar.bottom() - cross::INSET);
        for (thick, color) in halo(painter, cross::BAR) {
            painter.stroke(Rect::new(bar.x, level - thick * 0.5, bar.w, thick), color);
        }

        for rect in [strip, parts.m_preview] {
            if let Some(checker) = checker {
                painter.sprite(checker, rect, Color::WHITE);
            }
        }
        painter.gradient(strip, [opaque.withAlpha(0.0), opaque, opaque, opaque.withAlpha(0.0)]);

        let level: f32 = (strip.x + color.m_a * strip.w).clamp(strip.x + cross::INSET, strip.right() - cross::INSET);
        for (thick, color) in halo(painter, cross::BAR) {
            painter.stroke(Rect::new(level - thick * 0.5, strip.y, thick, strip.h), color);
        }
        painter.rect(parts.m_preview, shown);
        for rect in [square, bar, strip, parts.m_preview] {
            painter.outline(rect, edge);
        }
    }
}

// a white core inside black that is a device pixel wider each side
fn halo(painter: &Painter, core: f32) -> [(f32, Color); 2] {
    let core: f32 = grid::snapSize(core, painter.scale());
    let wide: f32 = core + painter.shadowOffset().x * 2.0;
    [(wide, Color::BLACK), (core, Color::WHITE)]
}

fn svCursor(painter: &mut Painter, at: Vec2) {
    let arms: [f32; 2] = [cross::HALO_ARM, cross::CORE_ARM];
    for ((thick, color), arm) in halo(painter, cross::CORE).into_iter().zip(arms) {
        painter.stroke(Rect::new(at.x - arm, at.y - thick * 0.5, arm * 2.0, thick), color);
        painter.stroke(Rect::new(at.x - thick * 0.5, at.y - arm, thick, arm * 2.0), color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STORED: Color = Color::rgba(0.2, 0.4, 0.6, 0.5);

    #[test]
    fn pickerPositionsMapToHsv() {
        let square: Rect = Rect::new(10.0, 10.0, 20.0, 20.0);
        assert_eq!(svAt(Vec2::new(10.0, 10.0), square), (0.0, 1.0));
        assert_eq!(svAt(Vec2::new(30.0, 30.0), square), (1.0, 0.0));
        assert_eq!(svAt(Vec2::new(20.0, 0.0), square), (0.5, 1.0));
        assert_eq!(hueAt(20.0, square), 0.5);
        assert_eq!(hueAt(50.0, square), 0.0);
    }

    #[test]
    fn typedHexKeepsTheAlphaUntilItIsSpelled() {
        assert_eq!(cleaned("#12xz34abCDef99"), "1234ABCD");
        assert_eq!(typed("FF0000", 0.5), Some(Color::rgba(1.0, 0.0, 0.0, 0.5)));
        assert_eq!(typed("FF000000", 0.5), Some(Color::rgba(1.0, 0.0, 0.0, 0.0)));
        assert_eq!(typed("FFF", 0.5), None);
    }

    #[test]
    fn theRainbowRowsGrowThePopup() {
        let on: Rainbow = Rainbow { m_on: true, ..Rainbow::new() };

        assert_eq!(Parts::height(None), 194.0);
        assert_eq!(Parts::height(Some(Rainbow::new())), 224.0);
        assert_eq!(Parts::height(Some(on)), 248.0);
    }

    #[test]
    fn aRainbowRunsThroughTheHuesOnlyWhileOn() {
        assert_eq!(Rainbow::new().shown(STORED, 1.0), STORED);

        let on: Rainbow = Rainbow { m_on: true, ..Rainbow::new() };
        assert_eq!(on.shown(STORED, 2.0), Color::rgba(0.0, 1.0, 1.0, 0.5));
        assert_eq!(on.stepped(STORED, 2.4, 0.5), Color::rgba(0.0, 1.0, 1.0, 0.5));
    }
}
