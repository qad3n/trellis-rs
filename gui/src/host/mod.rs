use crate::error::GuiError;
use crate::headless::WidgetTree;
pub use clipboard::Clipboard;
pub use commands::{Commands, Cursor, WindowIcon, WindowKey, WindowSpec};
pub use headless::Headless;
pub use input::{ButtonInput, KeyInput, Modifiers, PointerButton, RawInput};
pub use runner::run;
use trellis_core::math::Color;
use trellis_render::{DrawList, Gpu};

mod clipboard;
mod commands;
mod headless;
mod input;
mod runner;

// everything one window frame may read or draw into, sizes are physical pixels
pub struct Frame<'a> {
    pub m_gpu: &'a mut Gpu,
    pub m_draw: &'a mut DrawList,
    pub m_input: &'a RawInput,
    pub m_width: u32,
    pub m_height: u32,
    pub m_scale: f32,
    pub m_clear: Color,
    pub m_commands: &'a mut Commands,
    pub m_clipboard: &'a mut Clipboard,
    // filled with every described widget of the frame when a headless run asks for it
    pub m_tree: Option<&'a mut WidgetTree>,
    // every motion jumps to its goal, as headless runs do unless asked to step real time
    pub m_snap: bool,
}

pub trait App {
    // runs once before any window exists so the app can open its first ones
    fn start(&mut self, commands: &mut Commands);

    // runs once the shared gpu exists and before the first frame, for fonts and textures
    fn load(&mut self, _gpu: &mut Gpu) -> Result<(), GuiError> { Ok(()) }

    fn frame(&mut self, window: WindowKey, frame: &mut Frame<'_>);

    // the close button was pressed and false keeps the window open
    fn closing(&mut self, _window: WindowKey, _commands: &mut Commands) -> bool { true }

    fn closed(&mut self, _window: WindowKey, _commands: &mut Commands) {}
}
