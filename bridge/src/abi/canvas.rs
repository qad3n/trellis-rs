use super::dress;
use super::menu::slot;
use super::rows::{
    CHANGED, CLICKED, FOCUSED, HOVERED, STYLES, entry, flagged, joined, limited, picked, read, tipped, tone,
};
use crate::guard::guard;
use crate::live::{self, Scope};
use crate::text::{Text, answer, borrowed, bytes, units};
use crate::{array, keys};
use std::cell::RefCell;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_gui::host::{Modifiers, PointerButton};
use trellis_gui::{
    Backdrop, Backing, Button, CodeCaret, CodeFocus, CodeLook, Id, ItemState, LabelLook, Layer, Markup, OpenLayer,
    OpenPlace, OpenWindow, Picked, Response, Scrolled, SelectItem, SelectStyle, Sense, Snug, Sprite, TextStyle, Ui,
};
use trellis_render::TextureId;

// textures of the host carry this bit in their number
const HOST_TEXTURE: u32 = 1 << 31;

// body type of overlays in every style
const OVERLAY_BODY: f32 = 10.0;

// bit of a style whose text shows its tags
const PLAIN: i32 = 1 << 8;

const LAYERS: [Layer; 6] =
    [Layer::Panels, Layer::Windows, Layer::Popups, Layer::Tooltips, Layer::Modals, Layer::Pointer];

const BACKINGS: [Backing; 11] = [
    Backing::Block,
    Backing::Sunk,
    Backing::Sheet,
    Backing::Dialog,
    Backing::Plate,
    Backing::Hover,
    Backing::Status,
    Backing::Lit,
    Backing::Popup,
    Backing::Field,
    Backing::Typing,
];

const SNUGS: [Snug; 4] = [Snug::Shrink, Snug::Cut, Snug::Wrap, Snug::Spill];

const BUTTONS: [PointerButton; 3] = [PointerButton::Primary, PointerButton::Secondary, PointerButton::Middle];

thread_local! {
    // key of the field that takes the keyboard when it is drawn next
    static WANTED: RefCell<Option<String>> = const { RefCell::new(None) };
}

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

fn pick<T: Copy>(rows: &[T], index: i32) -> T { array::row(rows, index).unwrap_or(rows[0]) }

pub(super) fn area(rect: *const [f32; 4]) -> Rect {
    // SAFETY: host passes four floats it pins for the call
    let [x, y, w, h]: [f32; 4] = unsafe { rect.as_ref() }.copied().unwrap_or_default();
    Rect::new(x, y, w, h)
}

fn tint(color: *const [f32; 4]) -> Color { read(color).unwrap_or(Color::WHITE) }

pub(super) fn give(out: *mut [f32; 4], rect: Rect) {
    // SAFETY: host passes room for four floats
    if let Some(out) = unsafe { out.as_mut() } {
        *out = [rect.x, rect.y, rect.w, rect.h];
    }
}

fn pair(out: *mut [f32; 2], size: Vec2) {
    // SAFETY: host passes room for two floats
    if let Some(out) = unsafe { out.as_mut() } {
        *out = [size.x, size.y];
    }
}

fn wrapped(width: f32) -> Option<f32> { (width > 0.0).then_some(width) }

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
            // a press outside a text field ends its typing
            if ui.active() == Some(id) && ui.events().button(PointerButton::Primary).m_pressed {
                ui.setFocus(None);
            }

            joined([
                (state.m_clicked, CLICKED),
                (state.m_hovered, HOVERED),
                (state.m_pressed, FOCUSED),
                (state.m_doubleClicked, CHANGED),
            ])
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tip(rect: *const [f32; 4], text: Text) { draw("ui_tip", |ui| ui.tipAt(area(rect), &text.read())); }

// keeps hover off what lies below
#[unsafe(no_mangle)]
pub extern "C" fn ui_block(rect: *const [f32; 4]) { draw("ui_block", |ui| ui.block(area(rect))); }

#[unsafe(no_mangle)]
pub extern "C" fn ui_fill(rect: *const [f32; 4], color: *const [f32; 4]) {
    draw("ui_fill", |ui| ui.painter().rect(area(rect), tint(color)));
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_outline(rect: *const [f32; 4], thickness: f32, color: *const [f32; 4]) {
    draw("ui_outline", |ui| ui.painter().border(area(rect), thickness, tint(color)));
}

// an outline with a line of one pixel along both sides, arms above zero leave only corners of that length
#[unsafe(no_mangle)]
pub extern "C" fn ui_outline_edged(
    rect: *const [f32; 4],
    thickness: f32,
    arm: f32,
    color: *const [f32; 4],
    edge: *const [f32; 4],
) {
    draw("ui_outline_edged", |ui| {
        let arm: Option<f32> = (arm > 0.0).then_some(arm);
        ui.painter().borderEdged(area(rect), thickness, arm, tint(color), tint(edge));
    });
}

// a bar filled by a share inside its backing, from the bottom up when upright
#[unsafe(no_mangle)]
pub extern "C" fn ui_meter(
    rect: *const [f32; 4],
    share: f32,
    upright: i32,
    color: *const [f32; 4],
    back: *const [f32; 4],
) {
    draw("ui_meter", |ui| ui.painter().meter(area(rect), share, upright != 0, tint(color), tint(back)));
}

// colours of the corners, top left, top right, bottom right, bottom left
#[unsafe(no_mangle)]
pub extern "C" fn ui_gradient(rect: *const [f32; 4], colors: *const [[f32; 4]; 4]) {
    draw("ui_gradient", |ui| {
        // SAFETY: host passes sixteen floats it pins for the call
        let Some(colors) = (unsafe { colors.as_ref() }) else {
            return;
        };

        let colors: [Color; 4] = colors.map(|[r, g, b, a]| Color::rgba(r, g, b, a));
        ui.painter().gradient(area(rect), colors);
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

// solid, corners as x and y pairs
#[unsafe(no_mangle)]
pub extern "C" fn ui_triangle(corners: *const [[f32; 2]; 3], color: *const [f32; 4]) {
    draw("ui_triangle", |ui| {
        // SAFETY: host passes six floats it pins for the call
        let Some(corners) = (unsafe { corners.as_ref() }) else {
            return;
        };

        ui.painter().triangle(corners.map(Vec2::from_array), tint(color));
    });
}

// a circle outline, x and y of its middle and then the radius
#[unsafe(no_mangle)]
pub extern "C" fn ui_ring(circle: *const [f32; 3], thickness: f32, color: *const [f32; 4]) {
    draw("ui_ring", |ui| {
        // SAFETY: host passes three floats it pins for the call
        let [x, y, radius]: [f32; 3] = unsafe { circle.as_ref() }.copied().unwrap_or_default();
        ui.painter().ring(Vec2::new(x, y), radius, thickness, tint(color));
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

// the title band and body inside the frame of ui_pane
#[unsafe(no_mangle)]
pub extern "C" fn ui_pane_room(rect: *const [f32; 4], height: f32, band: *mut [f32; 4], body: *mut [f32; 4]) {
    draw("ui_pane_room", |ui| {
        let (head, room): (Rect, Rect) = ui.paneRoom(area(rect), height);
        give(band, head);
        give(body, room);
    });
}

// the window of the menu at a rect, with the picture of ui_backdrop when asked for
#[unsafe(no_mangle)]
pub extern "C" fn ui_pane(rect: *const [f32; 4], height: f32, picture: i32) {
    draw("ui_pane", |ui| {
        let backdrop: Option<Backdrop> = dress::backdrop().filter(|_| picture != 0);
        ui.paneAt(area(rect), height, backdrop.as_ref());
    });
}

// lit sides of a window, one bit each for left, right, top and bottom
#[unsafe(no_mangle)]
pub extern "C" fn ui_edges(rect: *const [f32; 4], sides: i32, light: f32) {
    draw("ui_edges", |ui| ui.edgesAt(area(rect), [0, 1, 2, 3].map(|bit| sides >> bit & 1 != 0), light));
}

// the card of a notice, the glow from zero to one marks a repeat
#[unsafe(no_mangle)]
pub extern "C" fn ui_notice(rect: *const [f32; 4], color: *const [f32; 4], glow: f32) {
    draw("ui_notice", |ui| ui.noticeAt(area(rect), tint(color), glow));
}

// a box of the theme, the colour only counts for a status and a lit block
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

// text colour of a field being typed in
#[unsafe(no_mangle)]
pub extern "C" fn ui_typed_ink(out: *mut [f32; 4]) {
    draw("ui_typed_ink", |ui| {
        let color: Color = ui.typedInk();
        give(out, Rect::new(color.m_r, color.m_g, color.m_b, color.m_a));
    });
}

// a progress bar at a rect, a share below zero sweeps
#[unsafe(no_mangle)]
pub extern "C" fn ui_progress_at(rect: *const [f32; 4], share: f32) {
    draw("ui_progress_at", |ui| ui.progressAt(area(rect), (share >= 0.0).then_some(share)));
}

// tags of a style with the plain bit show as they are written
fn worded(text: Text, style: i32) -> (String, TextStyle) {
    let text: String = text.read();
    let words: String = if style & PLAIN != 0 {
        Markup::escape(&text)
    } else {
        text
    };
    (words, pick(&STYLES, style & !PLAIN))
}

// text with tags in a rect over a shadow when one is given, one when some was cut
#[unsafe(no_mangle)]
pub extern "C" fn ui_write(
    rect: *const [f32; 4],
    text: Text,
    style: i32,
    alignX: f32,
    alignY: f32,
    snug: i32,
    color: *const [f32; 4],
    shadow: *const [f32; 4],
) -> i32 {
    ask("ui_write", |ui| {
        let (words, style): (String, TextStyle) = worded(text, style);
        let ink: Color = read(color).unwrap_or_else(|| ui.color(trellis_gui::Slot::Text));
        ui.richAt(area(rect), &words, style, Vec2::new(alignX, alignY), pick(&SNUGS, snug), (ink, read(shadow)))
    })
}

// one line without tags over an edge when one is given, place is a point and the share of the text that lies on it
// a size of zero takes the one of the style, out is the rect it took
#[unsafe(no_mangle)]
pub extern "C" fn ui_label(
    place: *const [f32; 4],
    text: Text,
    style: i32,
    size: f32,
    color: *const [f32; 4],
    edge: *const [f32; 4],
    out: *mut [f32; 4],
) {
    draw("ui_label", |ui| {
        let place: Rect = area(place);
        let look: LabelLook = LabelLook {
            m_style: pick(&STYLES, style),
            m_size: (size > 0.0).then_some(size),
            m_ink: tint(color),
            m_edge: read(edge),
        };
        give(out, ui.labelAt(Vec2::new(place.x, place.y), Vec2::new(place.w, place.h), &text.read(), look));
    });
}

// size of text with tags, a width above zero wraps it
#[unsafe(no_mangle)]
pub extern "C" fn ui_measure(text: Text, style: i32, width: f32, out: *mut [f32; 2]) {
    draw("ui_measure", |ui| {
        let (words, style): (String, TextStyle) = worded(text, style);
        pair(out, ui.richSize(&words, style, wrapped(width)));
    });
}

fn marked(text: &str, style: i32) -> (Markup, TextStyle) {
    let markup: Markup = if style & PLAIN != 0 {
        Markup::plain(text)
    } else {
        Markup::parse(text)
    };
    (markup, pick(&STYLES, style & !PLAIN))
}

// top left of the character at a utf 16 offset with tags counted, from the corner of text written in the width
#[unsafe(no_mangle)]
pub extern "C" fn ui_spot(text: Text, style: i32, width: f32, index: i32, out: *mut [f32; 2]) {
    draw("ui_spot", |ui| {
        let text: String = text.read();
        let (markup, style): (Markup, TextStyle) = marked(&text, style);
        pair(out, ui.richSpot(&markup, style, wrapped(width), bytes(&text, index)));
    });
}

// offset of the character under a point of the same text, minus one beside it
#[unsafe(no_mangle)]
pub extern "C" fn ui_index(text: Text, style: i32, width: f32, x: f32, y: f32) -> i32 {
    // one is added so a failure reads as none
    guard("ui_index", || {
        live::with(|ui| {
            let text: String = text.read();
            let (markup, style): (Markup, TextStyle) = marked(&text, style);
            let index: Option<usize> = ui.richIndex(&markup, style, wrapped(width), Vec2::new(x, y));
            index.map_or(0, |index| units(&text, index) + 1)
        })
    }) - 1
}

// light of something shown and let go, from zero to one over its size
#[unsafe(no_mangle)]
pub extern "C" fn ui_presence(key: Text, shown: i32, extent: f32) -> f32 {
    guard("ui_presence", || {
        live::with(|ui| {
            let id: Id = ui.makeId(("presence", key.read()));
            ui.presence(id, shown != 0, extent)
        })
    })
}

// the picture of ui_backdrop in a rect, nothing without one
#[unsafe(no_mangle)]
pub extern "C" fn ui_backdrop_at(rect: *const [f32; 4]) {
    draw("ui_backdrop_at", |ui| {
        if let Some(backdrop) = dress::backdrop() {
            backdrop.draw(ui, area(rect));
        }
    });
}

// a window over the dimmed screen sized by its body, the host fills the band when the title is empty
#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_window(
    key: Text,
    title: Text,
    size: *const [f32; 2],
    band: *mut [f32; 4],
    body: *mut [f32; 4],
) {
    draw("ui_begin_window", |ui| {
        // SAFETY: host passes two floats it pins for the call
        let [width, height]: [f32; 2] = unsafe { size.as_ref() }.copied().unwrap_or_default();
        let open: OpenWindow = ui.beginWindow(&key.read(), &title.read(), Vec2::new(width, height));
        give(band, open.band());
        give(body, open.body());

        live::open(Scope::Window(open));
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_clip(rect: *const [f32; 4]) {
    draw("ui_begin_clip", |ui| {
        ui.painter().pushClip(area(rect));

        live::open(Scope::Clip);
    });
}

// larger or smaller by a factor, rects inside are in units of that size
#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_zoom(factor: f32) {
    draw("ui_begin_zoom", |ui| {
        let open = ui.beginZoom(factor, Some(OVERLAY_BODY));
        live::open(Scope::Zoom(open));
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

// drawing above the page inside a rect without blocking what lies below
#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_layer_free(layer: i32, rect: *const [f32; 4]) {
    draw("ui_begin_layer_free", |ui| {
        let rect: Rect = area(rect);
        let open: OpenLayer = ui.beginLayer(pick(&LAYERS, layer));

        ui.painter().pushClip(rect);

        live::open(Scope::Layer(open));
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_button_at(rect: *const [f32; 4], label: Text, tip: Text, kind: i32, enabled: i32) -> i32 {
    guard("ui_button_at", || {
        live::with(|ui| {
            let response: Response<'_, '_> = ui.enabled(enabled != 0).buttonAt(area(rect), &label.read(), tone(kind));
            let flags: i32 = tipped(response, tip);
            flags
        })
    })
}

// a box to tick at a rect, the caller changes the value
#[unsafe(no_mangle)]
pub extern "C" fn ui_check_at(rect: *const [f32; 4], on: i32, hovered: i32) {
    draw("ui_check_at", |ui| ui.checkAt(area(rect), on != 0, hovered != 0));
}

// one labelled box to tick in a rect
#[unsafe(no_mangle)]
pub extern "C" fn ui_toggle_at(
    key: Text,
    rect: *const [f32; 4],
    value: *mut i32,
    label: Text,
    tip: Text,
    enabled: i32,
) -> i32 {
    placed("ui_toggle_at", key, rect, |ui| {
        // SAFETY: host pins the flag for the call
        let Some(value) = (unsafe { value.as_mut() }) else {
            return 0;
        };

        let mut on: bool = *value != 0;
        let flags: i32 = tipped(ui.enabled(enabled != 0).checkbox(&mut on, &label.read()), tip);

        *value = i32::from(on);
        flags
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_dropdown_at(
    key: Text,
    rect: *const [f32; 4],
    index: *mut i32,
    options: Text,
    tip: Text,
    enabled: i32,
) -> i32 {
    placed("ui_dropdown_at", key, rect, |ui| {
        // SAFETY: host pins the number for the call
        let Some(index) = (unsafe { index.as_mut() }) else {
            return 0;
        };

        picked(index, options, |chosen, options| tipped(ui.enabled(enabled != 0).fill().dropdown(chosen, options), tip))
    })
}

// the new text waits in ui_answer after a change
#[unsafe(no_mangle)]
pub extern "C" fn ui_field_at(
    key: Text,
    rect: *const [f32; 4],
    value: Text,
    hint: Text,
    tip: Text,
    enabled: i32,
    kind: i32,
    limit: i32,
) -> i32 {
    let lines: f32 = area(rect).h;
    let name: String = key.read();
    placed("ui_field_at", key, rect, |ui| {
        let (mut text, hint): (String, String) = (value.read(), hint.read());
        let line: f32 = ui.fonts().lineHeight(TextStyle::Body.face(), TextStyle::Body.size(&ui.theme().fonts));
        let ui: &mut Ui<'_> = ui.enabled(enabled != 0).fill();
        let response: Response<'_, '_> = match kind {
            entry::SECRET => ui.secret(&mut text, &hint),
            entry::AREA => ui.textArea(&mut text, (lines / line.max(1.0)) as usize),
            _ => ui.input(&mut text, &hint),
        };
        let id: Id = response.state().m_id;
        let flags: i32 = tipped(response, tip);
        if flags & CHANGED != 0 {
            limited(&mut text, limit);

            answer(&text);
        }

        if WANTED.with_borrow_mut(|wanted| wanted.take_if(|wanted| *wanted == name)).is_some() {
            ui.setFocus(Some(id));

            ui.repaint();
        }
        flags
    })
}

// the next field drawn with the key takes the keyboard
#[unsafe(no_mangle)]
pub extern "C" fn ui_field_focus(key: Text) { guard("ui_field_focus", || WANTED.set(Some(key.read()))); }

// utf 16 offsets, focus is two to take the keyboard, one to keep it as it was and zero to let it go
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Caret {
    pub m_caret: i32,
    pub m_anchor: i32,
    pub m_focus: i32,
}

// one line of code whose caret the host keeps, the new text waits in ui_answer after a change
#[unsafe(no_mangle)]
pub extern "C" fn ui_code_at(key: Text, rect: *const [f32; 4], value: Text, limit: i32, caret: *mut Caret) -> i32 {
    guard("ui_code_at", || typed(key, area(rect), value, limit, caret, CodeLook::default()))
}

// the same in a text style, a size of zero takes the one of the style and a clear ink hides the letters
#[unsafe(no_mangle)]
pub extern "C" fn ui_line_at(
    key: Text,
    rect: *const [f32; 4],
    value: Text,
    limit: i32,
    caret: *mut Caret,
    style: i32,
    size: f32,
    ink: *const [f32; 4],
) -> i32 {
    let look: CodeLook =
        CodeLook { m_style: pick(&STYLES, style), m_size: (size > 0.0).then_some(size), m_ink: read(ink) };
    guard("ui_line_at", || typed(key, area(rect), value, limit, caret, look))
}

fn typed(key: Text, rect: Rect, value: Text, limit: i32, caret: *mut Caret, look: CodeLook) -> i32 {
    live::with(|ui| {
        // SAFETY: host pins the struct for the call
        let Some(caret) = (unsafe { caret.as_mut() }) else {
            return 0;
        };

        let mut text: String = value.read();
        let mut held: CodeCaret = CodeCaret {
            m_caret: bytes(&text, caret.m_caret),
            m_anchor: bytes(&text, caret.m_anchor),
            m_focus: pick(&[CodeFocus::Free, CodeFocus::Held, CodeFocus::Take], caret.m_focus),
        };
        let limit: Option<usize> = usize::try_from(limit).ok().filter(|limit| *limit > 0);
        let state: ItemState = ui.codeAt(key.read(), rect, &mut text, limit, &mut held, look);
        if state.m_changed {
            answer(&text);
        }

        *caret = Caret {
            m_caret: units(&text, held.m_caret),
            m_anchor: units(&text, held.m_anchor),
            m_focus: i32::from(held.m_focus == CodeFocus::Held),
        };
        flagged(&state)
    })
}

// a control that fills a rect
pub(super) fn placed(name: &str, key: Text, rect: *const [f32; 4], add: impl FnOnce(&mut Ui<'_>) -> i32) -> i32 {
    guard(name, || {
        live::with(|ui| {
            let open: OpenPlace = ui.beginPlace(&key.read(), area(rect));
            let flags: i32 = add(ui);

            ui.endPlace(open);
            flags
        })
    })
}

// a dropdown box that opens the popup of its key
#[unsafe(no_mangle)]
pub extern "C" fn ui_popup_box(key: Text, rect: *const [f32; 4], text: Text, tip: Text, enabled: i32) -> i32 {
    placed("ui_popup_box", key, rect, |ui| {
        tipped(ui.enabled(enabled != 0).fill().popupBox(&key.read(), &text.read()), tip)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_popup_opened(key: Text) -> i32 {
    guard("ui_popup_opened", || live::with(|ui| i32::from(ui.popupOpened(&key.read()))))
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_popup_set(key: Text, open: i32) { draw("ui_popup_set", |ui| ui.setPopup(&key.read(), open != 0)); }

// one while its rows have to be drawn in the rect given back, closed by ui_end only then
#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_popup(
    key: Text,
    anchor: *const [f32; 4],
    width: f32,
    height: f32,
    out: *mut [f32; 4],
) -> i32 {
    guard("ui_begin_popup", || {
        live::with(|ui| {
            let Some(open) = ui.beginPopup(&key.read(), area(anchor), Vec2::new(width, height)) else {
                return 0;
            };

            give(out, open.rect());

            live::open(Scope::Popup(open));
            1
        })
    })
}

// one when the key went down with these modifiers and nobody else took it, bits as in Pointer
// typing also takes it from a text field drawn later
#[unsafe(no_mangle)]
pub extern "C" fn ui_take_key(code: i32, mods: i32, typing: i32) -> i32 {
    guard("ui_take_key", || {
        let held: Modifiers =
            Modifiers { m_shift: mods & 1 != 0, m_ctrl: mods & 2 != 0, m_alt: mods & 4 != 0, m_logo: false };
        live::with(|ui| i32::from(ui.takeKey(&keys::input(code, true, false), held, typing != 0)))
    })
}

// one when text was typed with no field to go to, it waits in ui_answer
#[unsafe(no_mangle)]
pub extern "C" fn ui_take_text() -> i32 {
    ask("ui_take_text", |ui| ui.takeText().inspect(|text| answer(text)).is_some())
}

// the sub tab strip at a rect, returns the tab pressed or minus one
#[unsafe(no_mangle)]
pub extern "C" fn ui_strip_at(key: Text, rect: *const [f32; 4], labels: Text, selected: i32) -> i32 {
    guard("ui_strip_at", || {
        live::with(|ui| {
            let labels: Vec<String> = labels.list();
            let selected: usize = usize::try_from(selected).unwrap_or(0);
            ui.stripAt(key.read(), area(rect), &borrowed(&labels), selected).map_or(0, |place| place as i32 + 1)
        })
    }) - 1
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tag_at(rect: *const [f32; 4], text: Text, color: *const [f32; 4]) {
    draw("ui_tag_at", |ui| ui.tagAt(area(rect), &text.read(), tint(color)));
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tag_size(text: Text, out: *mut [f32; 2]) {
    draw("ui_tag_size", |ui| {
        pair(out, ui.tagSize(&text.read()));
    });
}

// a card for an area with nothing in it, one when its button was pressed
#[unsafe(no_mangle)]
pub extern "C" fn ui_empty_at(rect: *const [f32; 4], title: Text, message: Text, action: Text) -> i32 {
    ask("ui_empty_at", |ui| {
        let action: Option<String> = action.maybe();
        let clicked: bool = ui.emptyCard(area(rect), &title.read(), &message.read(), action.as_deref()).clicked();
        clicked && action.is_some()
    })
}

// offset, target, held and wheeled of a view whose rows the host draws
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Reel {
    pub m_offset: f32,
    pub m_target: f32,
    pub m_held: i32,
    pub m_wheeled: i32,
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_scroll_at(key: Text, rect: *const [f32; 4], content: f32, bar: i32, reel: *mut Reel) {
    draw("ui_scroll_at", |ui| {
        // SAFETY: host pins the struct for the call
        let Some(reel) = (unsafe { reel.as_mut() }) else {
            return;
        };

        let mut at: Scrolled = Scrolled { m_offset: reel.m_offset, m_target: reel.m_target, ..Scrolled::default() };
        ui.scrollAt(key.read(), area(rect), content, &mut at, bar != 0);
        *reel = Reel {
            m_offset: at.m_offset,
            m_target: at.m_target,
            m_held: i32::from(at.m_held),
            m_wheeled: i32::from(at.m_wheeled),
        };
    });
}

// rows with a title, a line below, a switch and tags, returns the row pressed or minus one
#[unsafe(no_mangle)]
pub extern "C" fn ui_select_list(
    titles: Text,
    details: Text,
    enabled: *const u8,
    chips: *const u32,
    count: i32,
    selected: i32,
    names: Text,
    compact: i32,
    reveal: i32,
    toggled: *mut i32,
) -> i32 {
    guard("ui_select_list", || {
        live::with(|ui| {
            let (enabled, chips): (&[u8], &[u32]) = (array::view(enabled, count), array::view(chips, count));
            if enabled.is_empty() || chips.is_empty() {
                return 0;
            }

            let (titles, details, names): (Vec<String>, Vec<String>, Vec<String>) =
                (titles.list(), details.list(), names.list());
            let at = |list: &[String], index: usize| list.get(index).cloned().unwrap_or_default();
            let item = |index: usize| SelectItem {
                m_title: at(&titles, index),
                m_detail: at(&details, index),
                m_enabled: enabled[index] != 0,
                m_chips: chips[index],
            };
            let names: Vec<&str> = borrowed(&names);
            let style: SelectStyle<'_> =
                SelectStyle { m_chips: &names, m_compact: compact != 0, m_reveal: usize::try_from(reveal).ok() };
            match ui.selectList(enabled.len(), usize::try_from(selected).ok(), &style, item) {
                Some(Picked::Select(row)) => row as i32 + 1,

                Some(Picked::Toggle(row)) => {
                    // SAFETY: host passes room for one number
                    if let Some(toggled) = unsafe { toggled.as_mut() } {
                        *toggled = row as i32;
                    }
                    0
                }

                None => 0,
            }
        })
    }) - 1
}
