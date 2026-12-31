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
mod tracks;
mod widgets;

pub use context::{
    Exit, Gui, Id, OpenBox, OpenFade, OpenInset, OpenLayer, OpenPage, OpenPlace, OpenReveal, OpenStack, OpenZoom,
    Shared, Storage, Ui,
};
pub use dock::{Dock, Home, View};
pub use error::GuiError;
pub use host::Cursor;
pub use input::{Bind, Button, Input, Key, KeyPress, Shortcut, Tap};
pub use layout::{Align, Axis, Size, Stack};
pub use menu::{Backdrop, Menu, MenuMotion, MenuTab, MenuView, Scrolled, Sticky};
pub use motion::{Clock, Fade, Motion, Part, Parts, Phase, Prefs, Profile};
pub use paint::{BoxMetrics, Layer, Mark, Painter, Plane};
pub use pictures::{Cut, Picture, Source};
pub use response::{ItemState, Response, Sense};
pub use text::{CharFilter, EditResult, Face, Faces, Fitted, FontSet, Markup, Move, TextEdit, TextStyle};
pub use theme::shape::{HeaderShape, TabMark, ThumbShape};
pub use theme::{
    Chrome, Coat, Control, Controls, Dress, Dwell, Few, Fonts, Load, Look, Paint, Palette, Pattern, Preset, Shade,
    Sizes, Skin, Slot, Solver, Space, Spacing, Style, Theme, Tint, Tokens, shade, style,
};
pub use tracks::{Track, fit};
pub use trellis_render::{Icons, PixelCanvas, Sprite};
pub use widgets::{
    Action, Backing, Board, BoardView, Cell, Choice, Choices, CodeCaret, CodeFocus, CodeLook, Column, FilePicker,
    FileTag, Fit, Hint, KeyChord, KeyMode, LabelLook, Level, List, Marks, Number, OpenPopup, OpenSection, OpenWindow,
    PickMode, Picked, Place, Rainbow, Reorder, Rolled, RowAction, Scale, Scroll, SelectItem, SelectStyle, Selection,
    Shell, ShellAction, Snug, Sort, Status, Tab, TabBar, Table, Tag, Tone, Tree, Unit,
};
