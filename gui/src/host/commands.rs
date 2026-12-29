use std::time::{Duration, Instant};
use trellis_core::math::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowKey(pub(crate) u64);

// the pointer shape a window shows, mapped to the system cursor by the host
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Default,
    Pointer,
    Text,
    Grab,
    Grabbing,
    Move,
    ResizeColumn,
    ResizeRow,
    // top left and bottom right corners
    ResizeFall,
    // bottom left and top right corners
    ResizeRise,
    NotAllowed,
    Crosshair,
    Wait,
}

// sizes are logical pixels and the host scales them by the monitor
#[derive(Clone, Debug, PartialEq)]
pub struct WindowSpec {
    pub m_title: String,
    pub m_width: u32,
    pub m_height: u32,
    // false for an app that draws its own title band
    pub m_decorated: bool,
    pub m_resizable: bool,
    // opens in the middle of the screen where the system allows it
    pub m_centered: bool,
    // wayland has no such request
    pub m_topmost: bool,
    pub m_icon: Option<WindowIcon>,
}

impl Default for WindowSpec {
    fn default() -> Self {
        const SIZE: (u32, u32) = (850, 750);
        Self {
            m_title: String::new(),
            m_width: SIZE.0,
            m_height: SIZE.1,
            m_decorated: true,
            m_resizable: true,
            m_centered: false,
            m_topmost: false,
            m_icon: None,
        }
    }
}

// straight alpha pixels, four bytes each
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowIcon {
    pub m_pixels: Vec<u8>,
    pub m_width: u32,
    pub m_height: u32,
}

// what one window asked for since the last drain
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    pub m_redraw: bool,
    pub m_wake: Option<Instant>,
    pub m_cursor: Option<Cursor>,
}

// what the app asks of the host during a call, applied once the call returns
#[derive(Debug, Default)]
pub struct Commands {
    m_next: u64,
    pub(crate) m_open: Vec<(WindowKey, WindowSpec)>,
    pub(crate) m_close: Vec<WindowKey>,
    pub(crate) m_redraw: Vec<WindowKey>,
    pub(crate) m_redrawAll: bool,
    pub(crate) m_wake: Vec<(WindowKey, Instant)>,
    pub(crate) m_cursor: Vec<(WindowKey, Cursor)>,
    pub(crate) m_ime: Vec<(WindowKey, Rect)>,
    pub(crate) m_visible: Vec<(WindowKey, bool)>,
    pub(crate) m_drag: Vec<WindowKey>,
    pub(crate) m_minimize: Vec<WindowKey>,
    pub(crate) m_exit: bool,
}

impl Commands {
    pub fn open(&mut self, spec: WindowSpec) -> WindowKey {
        let key: WindowKey = WindowKey(self.m_next);

        self.m_next += 1;

        self.m_open.push((key, spec));
        key
    }

    pub fn close(&mut self, window: WindowKey) { self.m_close.push(window); }

    pub fn redraw(&mut self, window: WindowKey) { self.m_redraw.push(window); }

    // draws every window again, such as after a theme change
    pub fn redrawAll(&mut self) { self.m_redrawAll = true; }

    // draws the window again once the delay passes even with no input
    pub fn wake(&mut self, window: WindowKey, after: Duration) { self.m_wake.push((window, Instant::now() + after)); }

    pub fn cursor(&mut self, window: WindowKey, cursor: Cursor) { self.m_cursor.push((window, cursor)); }

    // where the text caret sits in logical pixels so the input method places its candidate box
    pub fn ime(&mut self, window: WindowKey, area: Rect) { self.m_ime.push((window, area)); }

    // hides or shows a window without closing it
    pub fn setVisible(&mut self, window: WindowKey, visible: bool) { self.m_visible.push((window, visible)); }

    // moves the window with the pointer until the button lets go
    pub fn drag(&mut self, window: WindowKey) { self.m_drag.push(window); }

    pub fn minimize(&mut self, window: WindowKey) { self.m_minimize.push(window); }

    pub fn exit(&mut self) { self.m_exit = true; }

    // what a host with one window and no event loop has to carry out, taking everything queued
    pub fn drain(&mut self) -> Wanted {
        let wanted: Wanted = Wanted {
            m_redraw: self.m_redrawAll || !self.m_redraw.is_empty(),
            m_wake: self.m_wake.iter().map(|(_, at)| *at).reduce(Instant::min),
            m_cursor: self.m_cursor.last().map(|(_, cursor)| *cursor),
        };
        *self = Self { m_next: self.m_next, ..Self::default() };
        wanted
    }

    // a key the host keeps for itself, such as the headless window
    pub fn reserve(&mut self) -> WindowKey {
        let key: WindowKey = WindowKey(self.m_next);

        self.m_next += 1;
        key
    }
}

// keeps the earlier of a pending wake and a new one
#[cfg(feature = "desktop")]
pub(crate) fn earliest(current: Option<Instant>, next: Instant) -> Instant {
    match current {
        Some(current) => current.min(next),
        None => next,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> WindowSpec { WindowSpec { m_width: 1, m_height: 1, ..WindowSpec::default() } }

    #[test]
    fn everyOpenGetsItsOwnKey() {
        let mut commands: Commands = Commands::default();
        let first: WindowKey = commands.open(spec());
        let reserved: WindowKey = commands.reserve();
        let second: WindowKey = commands.open(spec());
        assert!(first != second && first != reserved && second != reserved);

        assert_eq!(commands.m_open.len(), 2);
    }

    #[test]
    fn drainingTakesWhatWasAskedAndKeepsKeysApart() {
        let mut commands: Commands = Commands::default();
        let window: WindowKey = commands.reserve();
        commands.redraw(window);
        commands.cursor(window, Cursor::Text);

        let wanted: Wanted = commands.drain();
        assert!(wanted.m_redraw);

        assert_eq!(wanted.m_cursor, Some(Cursor::Text));

        assert_eq!(commands.drain(), Wanted::default());

        assert!(commands.reserve() != window);
    }

    #[cfg(feature = "desktop")]
    #[test]
    fn theSoonerWakeWins() {
        let now: Instant = Instant::now();
        let later: Instant = now + Duration::from_secs(1);
        assert_eq!(earliest(Some(later), now), now);
        assert_eq!(earliest(Some(now), later), now);
        assert_eq!(earliest(None, later), later);
    }
}
