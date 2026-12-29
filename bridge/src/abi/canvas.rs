use super::menu::slot;
use super::rows::{CHANGED, CLICKED, FOCUSED, HOVERED, STYLES, entry, limited, read, tipped};
use crate::guard::guard;
use crate::live::{self, Scope};
use crate::text::{Text, answer, borrowed};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_gui::host::PointerButton;
use trellis_gui::{
    Backing, Button, ItemState, Layer, OpenLayer, OpenPlace, Picked, Response, Scrolled, SelectItem, SelectStyle,
    Sense, Snug, Sprite, TextStyle, Tone, Ui,
};
use trellis_render::TextureId;

// textures of the host carry this bit in their number
const HOST_TEXTURE: u32 = 1 << 31;

const LAYERS: [Layer; 5] = [Layer::Panels, Layer::Windows, Layer::Popups, Layer::Tooltips, Layer::Modals];

const BACKINGS: [Backing; 7] =
    [Backing::Block, Backing::Sunk, Backing::Sheet, Backing::Dialog, Backing::Plate, Backing::Hover, Backing::Status];

const SNUGS: [Snug; 4] = [Snug::Shrink, Snug::Cut, Snug::Wrap, Snug::Spill];

const BUTTONS: [PointerButton; 3] = [PointerButton::Primary, PointerButton::Secondary, PointerButton::Middle];

// what the pointer does this frame, one bit per button
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Pointer {
    pub m_at: [f32; 2],
    pub m_wheel: [f32; 2],
    pub m_inside: i32,
    pub m_pressed: i32,
    pub m_held: i32,
    pub m_released: i32,
    pub m_doubled: i32,
    pub m_mods: i32,
    // nothing lies above the pointer in this layer and clip
    pub m_reaches: i32,
}

fn pick<T: Copy>(rows: &[T], index: i32) -> T {
    usize::try_from(index).ok().and_then(|index| rows.get(index).copied()).unwrap_or(rows[0])
}

fn area(rect: *const [f32; 4]) -> Rect {
    // SAFETY: host passes four floats it pins for the call
    let [x, y, w, h]: [f32; 4] = unsafe { rect.as_ref() }.copied().unwrap_or_default();
    Rect::new(x, y, w, h)
}

fn tint(color: *const [f32; 4]) -> Color { read(color).unwrap_or(Color::WHITE) }

fn give(out: *mut [f32; 4], rect: Rect) {
    // SAFETY: host passes room for four floats
    if let Some(out) = unsafe { out.as_mut() } {
        *out = [rect.x, rect.y, rect.w, rect.h];
    }
}

fn draw(name: &str, run: impl FnOnce(&mut Ui<'_>)) { guard(name, || live::with(run)); }

fn ask(name: &str, run: impl FnOnce(&mut Ui<'_>) -> bool) -> i32 { guard(name, || live::with(|ui| i32::from(run(ui)))) }

// room of a height across the page
#[unsafe(no_mangle)]
pub extern "C" fn ui_canvas(height: f32, out: *mut [f32; 4]) {
    draw("ui_canvas", |ui| {
        let width: f32 = ui.available().w;
        give(out, ui.place(Vec2::new(width, height)));
    });
}

// room left without taking it
#[unsafe(no_mangle)]
pub extern "C" fn ui_room(out: *mut [f32; 4]) { draw("ui_room", |ui| give(out, ui.available())); }

#[unsafe(no_mangle)]
pub extern "C" fn ui_screen(out: *mut [f32; 4]) { draw("ui_screen", |ui| give(out, ui.screen())); }

#[unsafe(no_mangle)]
pub extern "C" fn ui_pointer_state(out: *mut Pointer) {
    draw("ui_pointer_state", |ui| {
        let point: Rect = ui.events().pointer().map_or(Rect::default(), |at| Rect::new(at.x, at.y, 1.0, 1.0));
        let reaches: bool = ui.over(point);
        let input = ui.events();
        let at: Option<Vec2> = input.pointer();
        let bits = |test: fn(&Button) -> bool| -> i32 {
            BUTTONS
                .iter()
                .enumerate()
                .fold(0, |bits, (index, button)| bits | i32::from(test(input.button(*button))) << index)
        };
        let mods = input.mods();
        let state: Pointer = Pointer {
            m_at: at.map_or([f32::NEG_INFINITY; 2], |at| [at.x, at.y]),
            m_wheel: [input.wheel().x, input.wheel().y],
            m_inside: i32::from(at.is_some()),
            m_pressed: bits(|button| button.m_pressed),
            m_held: bits(|button| button.m_down),
            m_released: bits(|button| button.m_released),
            m_doubled: bits(|button| button.m_double),
            m_mods: i32::from(mods.m_shift) | i32::from(mods.m_ctrl) << 1 | i32::from(mods.m_alt) << 2,
            m_reaches: i32::from(reaches),
        };
        // SAFETY: host passes room for one struct
        if let Some(out) = unsafe { out.as_mut() } {
            *out = state;
        }
    });
}

// the wheel goes to who asked first
#[unsafe(no_mangle)]
pub extern "C" fn ui_take_wheel() {
    draw("ui_take_wheel", |ui| {
        ui.eventsMut().takeWheel();
    });
}

// one when the pointer reaches the rect with nothing above
#[unsafe(no_mangle)]
pub extern "C" fn ui_over(rect: *const [f32; 4]) -> i32 { ask("ui_over", |ui| ui.over(area(rect))) }

// a rect that takes presses, by a key of its own
#[unsafe(no_mangle)]
pub extern "C" fn ui_touch(key: Text, rect: *const [f32; 4]) -> i32 {
    guard("ui_touch", || {
        live::with(|ui| {
            let id = ui.makeId(key.read());
            let state: ItemState = ui.interact(id, area(rect), Sense::drag());
            [
                (state.m_clicked, CLICKED),
                (state.m_hovered, HOVERED),
                (state.m_pressed, FOCUSED),
                (state.m_doubleClicked, CHANGED),
            ]
            .into_iter()
            .filter(|(on, _)| *on)
            .fold(0, |flags, (_, flag)| flags | flag)
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tip(rect: *const [f32; 4], text: Text) { draw("ui_tip", |ui| ui.tipAt(area(rect), &text.read())); }

// keeps hover off what lies below
#[unsafe(no_mangle)]
pub extern "C" fn ui_block(rect: *const [f32; 4]) { draw("ui_block", |ui| ui.block(area(rect))); }

#[unsafe(no_mangle)]
pub extern "C" fn ui_fill(rect: *const [f32; 4], radius: f32, color: *const [f32; 4]) {
    draw("ui_fill", |ui| ui.painter().roundRect(area(rect), radius, tint(color)));
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_outline(rect: *const [f32; 4], radius: f32, thickness: f32, color: *const [f32; 4]) {
    draw("ui_outline", |ui| ui.painter().border(area(rect), radius, thickness, tint(color)));
}

// colours of the corners, top left, top right, bottom right, bottom left
#[unsafe(no_mangle)]
pub extern "C" fn ui_gradient(rect: *const [f32; 4], radius: f32, colors: *const [[f32; 4]; 4]) {
    draw("ui_gradient", |ui| {
        // SAFETY: host passes sixteen floats it pins for the call
        let Some(colors) = (unsafe { colors.as_ref() }) else {
            return;
        };

        let colors: [Color; 4] = colors.map(|[r, g, b, a]| Color::rgba(r, g, b, a));
        ui.painter().roundGradient(area(rect), radius, colors);
    });
}

// from the first two numbers to the last two
#[unsafe(no_mangle)]
pub extern "C" fn ui_line(ends: *const [f32; 4], thickness: f32, color: *const [f32; 4]) {
    draw("ui_line", |ui| {
        // SAFETY: host passes four floats it pins for the call
        let [x, y, right, bottom]: [f32; 4] = unsafe { ends.as_ref() }.copied().unwrap_or_default();
        ui.painter().line(Vec2::new(x, y), Vec2::new(right, bottom), thickness, tint(color));
    });
}

// a texture of the host, uv is left, top, width and height in shares of it
#[unsafe(no_mangle)]
pub extern "C" fn ui_picture(rect: *const [f32; 4], texture: u32, uv: *const [f32; 4], color: *const [f32; 4]) {
    draw("ui_picture", |ui| {
        let sprite: Sprite =
            Sprite { m_texture: TextureId::new(texture | HOST_TEXTURE), m_uv: area(uv), m_size: Vec2::ONE };
        ui.painter().sprite(sprite, area(rect), tint(color));
    });
}

// a box of the theme, the colour only counts for a status
#[unsafe(no_mangle)]
pub extern "C" fn ui_backing(rect: *const [f32; 4], backing: i32, color: *const [f32; 4]) {
    draw("ui_backing", |ui| ui.backingAt(area(rect), pick(&BACKINGS, backing), tint(color)));
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_slot(index: i32, out: *mut [f32; 4]) {
    draw("ui_slot", |ui| {
        let color: Color = ui.color(slot(index));
        give(out, Rect::new(color.m_r, color.m_g, color.m_b, color.m_a));
    });
}

// text with tags in a rect, one when some was cut
#[unsafe(no_mangle)]
pub extern "C" fn ui_write(
    rect: *const [f32; 4],
    text: Text,
    style: i32,
    alignX: f32,
    alignY: f32,
    snug: i32,
    color: *const [f32; 4],
) -> i32 {
    ask("ui_write", |ui| {
        let style: TextStyle = pick(&STYLES, style);
        let ink: Color = read(color).unwrap_or_else(|| ui.color(trellis_gui::Slot::Text));
        ui.richAt(area(rect), &text.read(), style, Vec2::new(alignX, alignY), pick(&SNUGS, snug), ink)
    })
}

// size of text with tags, a width above zero wraps it
#[unsafe(no_mangle)]
pub extern "C" fn ui_measure(text: Text, style: i32, width: f32, out: *mut [f32; 2]) {
    draw("ui_measure", |ui| {
        let size: Vec2 = ui.richSize(&text.read(), pick(&STYLES, style), (width > 0.0).then_some(width));
        // SAFETY: host passes room for two floats
        if let Some(out) = unsafe { out.as_mut() } {
            *out = [size.x, size.y];
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_clip(rect: *const [f32; 4]) {
    draw("ui_begin_clip", |ui| {
        ui.painter().pushClip(area(rect));

        live::open(Scope::Clip);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_fade(light: f32) {
    draw("ui_begin_fade", |ui| {
        let open = ui.beginFade(light);
        live::open(Scope::Fade(open));
    });
}

// one row of widgets in a rect, or rows from its top down
#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_place(key: Text, rect: *const [f32; 4], rows: i32) {
    draw("ui_begin_place", |ui| {
        let (key, rect): (String, Rect) = (key.read(), area(rect));
        let open: OpenPlace = if rows != 0 {
            ui.beginPanel(&key, rect)
        } else {
            ui.beginPlace(&key, rect)
        };
        live::open(Scope::Place(open));
    });
}

// drawing above the page inside a rect that blocks what lies below
#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_layer(layer: i32, rect: *const [f32; 4]) {
    draw("ui_begin_layer", |ui| {
        let rect: Rect = area(rect);
        let open: OpenLayer = ui.beginLayer(pick(&LAYERS, layer));

        ui.block(rect);
        ui.painter().pushClip(rect);

        live::open(Scope::Layer(open));
    });
}
