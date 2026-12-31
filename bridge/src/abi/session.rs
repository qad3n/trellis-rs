use super::at;
use crate::array;
use crate::error::BridgeError;
use crate::guard::guard;
use crate::host::Host;
use crate::output::FrameOutput;
use crate::session::{FrameInput, Session};
use crate::text::{Text, answered};
use trellis_gui::{Icons, Theme};

// raised with every change to the interface so a stale library is noticed
const VERSION: i32 = 17;

#[unsafe(no_mangle)]
pub extern "C" fn ui_version() -> i32 { VERSION }

// null when it failed, an empty font takes the one the system has
#[unsafe(no_mangle)]
pub extern "C" fn ui_open(
    host: *const Host,
    title: Text,
    sans: *const u8,
    sansLength: i32,
    bold: *const u8,
    boldLength: i32,
) -> *mut Session {
    let opened: Option<Box<Session>> = guard("ui_open", || {
        // SAFETY: host passes a filled table
        let host: Host = *unsafe { host.as_ref() }?;
        let made: Result<Session, BridgeError> =
            Session::new(host, &title.read(), array::view(sans, sansLength), array::view(bold, boldLength));
        made.map(Box::new).inspect_err(|error| tracing::error!(%error, "session did not open")).ok()
    });
    opened.map_or(std::ptr::null_mut(), Box::into_raw)
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_close(session: *mut Session) {
    guard("ui_close", || {
        if session.is_null() {
            return;
        }

        // SAFETY: made by ui_open and never used again
        drop(unsafe { Box::from_raw(session) });
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_frame(session: *const Session, input: *const FrameInput, output: *mut FrameOutput) {
    let drawn: FrameOutput = at("ui_frame", session, |session| {
        // SAFETY: host passes a filled struct
        unsafe { input.as_ref() }.map_or(FrameOutput::default(), |input| session.frame(input))
    });
    // SAFETY: host passes room for one struct
    if let Some(output) = unsafe { output.as_mut() } {
        *output = drawn;
    }
}

// a theme as toml, one when it was taken
#[unsafe(no_mangle)]
pub extern "C" fn ui_theme(session: *const Session, source: Text) -> i32 {
    at("ui_theme", session, |session| match Theme::parse(&source.read()) {
        Ok(theme) => {
            session.setTheme(theme);
            1
        }

        Err(error) => {
            tracing::error!(%error, "theme does not parse");
            0
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_zoom(session: *const Session, zoom: f32) {
    at("ui_zoom", session, |session| session.ask(move |core| core.m_gui.setZoom(zoom)));
}

// a font whose private characters draw as icons in any text, one when it was taken
#[unsafe(no_mangle)]
pub extern "C" fn ui_icons(session: *const Session, data: *const u8, length: i32) -> i32 {
    at("ui_icons", session, |session| match Icons::load(array::view(data, length)) {
        Ok(icons) => {
            session.ask(move |core| core.m_gui.fonts().setIcons(&icons));
            1
        }

        Err(error) => {
            tracing::error!(%error, "icon font does not load");
            0
        }
    })
}

// the text a field was left with, valid until another field changes
#[unsafe(no_mangle)]
pub extern "C" fn ui_answer() -> Text { answered() }
