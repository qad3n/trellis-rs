#![deny(clippy::unwrap_used, clippy::expect_used)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod context;
mod dock;
mod error;
pub mod headless;
pub mod host;
mod input;
mod layout;
mod menu;
mod motion;
mod paint;
mod pictures;
mod response;
mod text;
mod theme;
mod widgets;

pub use context::{Exit, Gui, Id, Shared, Storage, Ui};
pub use dock::{Dock, Home, View};
pub use error::GuiError;
pub use host::Cursor;
pub use input::{Button, Input, Key, KeyPress, Shortcut};
pub use layout::{Align, Axis, Size, Stack};
pub use menu::{Backdrop, Menu, MenuMotion, MenuTab, MenuView, Sticky};
pub use motion::{Clock, Fade, Motion, Phase, Prefs, Profile};
pub use paint::{BoxMetrics, Layer, Mark, Painter, Plane};
pub use pictures::{Cut, Picture, Source};
pub use response::{ItemState, Response, Sense};
pub use text::{CharFilter, EditResult, Face, Faces, Fitted, FontSet, Move, TextEdit, TextStyle};
pub use theme::{
    Chrome, Control, Dwell, Fonts, Load, Look, Paint, Palette, Rounding, Shade, Sizes, Slot, Solver, Space, Spacing,
    Theme, Tokens, shade,
};
pub use trellis_render::{PixelCanvas, Sprite};
pub use widgets::{
    Board, BoardView, Cell, Choice, Column, FilePicker, FileTag, Fit, Level, List, Marks, Number, PickMode, Place,
    Reorder, RowAction, Scale, Scroll, Selection, Shell, ShellAction, Sort, Status, Tab, TabBar, Table, Tone, Tree,
};
