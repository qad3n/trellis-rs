use crate::error::BridgeError;
use crate::text::Text;
use std::fmt::{Debug, Write};
use std::sync::OnceLock;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};
use trellis_gui::host::Pasteboard;

// calls into the host, every one stays valid until the library unloads
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Host {
    // tab and sub tab
    pub m_page: extern "C" fn(i32, i32),
    pub m_block: extern "C" fn(i32),
    // everything over the menu
    pub m_overlay: extern "C" fn(),
    pub m_copy: extern "C" fn(Text),
    pub m_paste: extern "C" fn() -> Text,
    // one is an error and two a warning
    pub m_log: extern "C" fn(i32, Text),
}

pub(crate) struct Board(pub(crate) Host);

impl Pasteboard for Board {
    fn read(&mut self) -> Option<String> { (self.0.m_paste)().maybe() }

    fn write(&mut self, text: &str) { sent(text, |text| (self.0.m_copy)(text)); }
}

fn sent(text: &str, send: impl FnOnce(Text)) {
    let units: Vec<u16> = text.encode_utf16().collect();
    send(Text { m_data: units.as_ptr(), m_length: units.len() as i32 });
}

static SINK: OnceLock<extern "C" fn(i32, Text)> = OnceLock::new();

pub(crate) fn listen(host: &Host) -> Result<(), BridgeError> {
    if SINK.set(host.m_log).is_err() {
        return Ok(());
    }

    tracing::subscriber::set_global_default(Log)?;
    Ok(())
}

// warnings and errors go to the host log
struct Log;

impl Subscriber for Log {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool { *metadata.level() <= Level::WARN }

    fn new_span(&self, _: &Attributes<'_>) -> Id { Id::from_u64(1) }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let Some(sink) = SINK.get() else {
            return;
        };

        let mut line: Line = Line(String::new());
        event.record(&mut line);

        let level: i32 = if *event.metadata().level() == Level::ERROR {
            1
        } else {
            2
        };
        sent(&line.0, |text| sink(level, text));
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

struct Line(String);

impl Visit for Line {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let lead: &str = if self.0.is_empty() { "" } else { " " };
        let written: std::fmt::Result = if field.name() == "message" {
            write!(self.0, "{lead}{value:?}")
        } else {
            write!(self.0, "{lead}{}={value:?}", field.name())
        };
        // a string never refuses text
        debug_assert!(written.is_ok());
    }
}
