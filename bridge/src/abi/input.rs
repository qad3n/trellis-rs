use super::at;
use crate::keys;
use crate::session::Session;
use crate::text::Text;
use trellis_core::Vec2;

// one wheel notch in pixels before the scale
const NOTCH: f32 = 40.0;

#[unsafe(no_mangle)]
pub extern "C" fn ui_pointer(session: *const Session, x: f32, y: f32, inside: i32) {
    at("ui_pointer", session, |session| {
        session.feed(|input| input.m_pointer = (inside != 0).then_some(Vec2::new(x, y)));
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_mouse(session: *const Session, button: i32, pressed: i32) {
    at("ui_mouse", session, |session| {
        if let Some(button) = keys::button(button) {
            session.feed(|input| input.button(button, pressed != 0));
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_wheel(session: *const Session, x: f32, y: f32) {
    at("ui_wheel", session, |session| {
        session.feed(|input| input.m_wheel += Vec2::new(x, y) * NOTCH * input.m_scale);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_key(session: *const Session, code: i32, pressed: i32, repeat: i32) {
    at("ui_key", session, |session| {
        let pressed: bool = pressed != 0;
        keys::note(code, pressed);

        session.feed(|input| input.m_keys.push(keys::input(code, pressed, repeat != 0)));
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_type(session: *const Session, text: Text) {
    at("ui_type", session, |session| session.feed(|input| input.m_text.push_str(&text.read())));
}

// everything held lets go when the focus is lost
#[unsafe(no_mangle)]
pub extern "C" fn ui_focus(session: *const Session, focused: i32) {
    at("ui_focus", session, |session| {
        let focused: bool = focused != 0;
        if !focused {
            keys::clear();
        }

        session.feed(|input| input.focus(focused));
    });
}
