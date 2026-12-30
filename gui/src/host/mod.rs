#[cfg(feature = "desktop")]
use crate::error::GuiError;
use crate::headless::WidgetTree;
pub use clipboard::{Clipboard, Pasteboard};
pub use commands::{Commands, Cursor, Wanted, WindowIcon, WindowKey, WindowSpec};
#[cfg(feature = "desktop")]
pub use headless::Headless;
pub use input::{ButtonInput, KeyInput, Modifiers, PointerButton, RawInput};
#[cfg(feature = "desktop")]
pub use runner::run;
use trellis_core::math::Color;
#[cfg(feature = "desktop")]
use trellis_render::Gpu;
use trellis_render::{DrawList, Textures};

mod clipboard;
mod commands;
#[cfg(feature = "desktop")]
mod headless;
mod input;
#[cfg(feature = "desktop")]
mod runner;

// everything one window frame may read or draw into, sizes are physical pixels
pub struct Frame<'a> {
    pub m_gpu: &'a mut dyn Textures,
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

impl<'a> Frame<'a> {
    // on black at the scale of the input with no tree
    pub fn new(
        gpu: &'a mut dyn Textures,
        draw: &'a mut DrawList,
        input: &'a RawInput,
        (width, height): (u32, u32),
        commands: &'a mut Commands,
        clipboard: &'a mut Clipboard,
    ) -> Self {
        Self {
            m_gpu: gpu,
            m_draw: draw,
            m_input: input,
            m_width: width,
            m_height: height,
            m_scale: input.m_scale,
            m_clear: Color::BLACK,
            m_commands: commands,
            m_clipboard: clipboard,
            m_tree: None,
            m_snap: false,
        }
    }
}

#[cfg(feature = "desktop")]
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
