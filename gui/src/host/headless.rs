use super::{App, Clipboard, Commands, Frame, RawInput, WindowKey, WindowSpec};
use crate::error::GuiError;
use crate::headless::WidgetTree;
use std::collections::BTreeMap;
use trellis_core::math::Color;
use trellis_render::{DrawList, Gpu, PixelCanvas, Surface};

// a window the app opened during a run, drawn offscreen beside the main one
struct Offscreen {
    m_surface: Surface,
    m_draw: DrawList,
    m_input: RawInput,
    m_clear: Color,
}

// one window drawn offscreen for tests and captures, the caller feeds input by hand
pub struct Headless {
    m_gpu: Gpu,
    m_surface: Surface,
    m_draw: DrawList,
    m_input: RawInput,
    m_commands: Commands,
    m_clipboard: Clipboard,
    m_key: WindowKey,
    m_windows: BTreeMap<WindowKey, Offscreen>,
    // motion steps real time instead of snapping, for motion shots
    m_live: bool,
}

impl Headless {
    pub fn new<A: App>(app: &mut A, width: u32, height: u32, scale: f32) -> Result<Self, GuiError> {
        let mut gpu: Gpu = Gpu::headless()?;
        let surface: Surface = Surface::offscreen(&mut gpu, width, height);

        app.load(&mut gpu)?;

        let draw: DrawList = DrawList::new(gpu.whiteSprite());
        let mut commands: Commands = Commands::default();
        let key: WindowKey = commands.reserve();
        Ok(Self {
            m_gpu: gpu,
            m_surface: surface,
            m_draw: draw,
            m_input: RawInput::new(scale),
            m_commands: commands,
            m_clipboard: Clipboard::local(),
            m_key: key,
            m_windows: BTreeMap::new(),
            m_live: false,
        })
    }

    pub fn key(&self) -> WindowKey { self.m_key }

    // steps motion in real time instead of snapping it to its goals
    pub fn setLive(&mut self, live: bool) { self.m_live = live; }

    pub fn input(&mut self) -> &mut RawInput { &mut self.m_input }

    pub fn gpu(&mut self) -> &mut Gpu { &mut self.m_gpu }

    pub fn clipboard(&mut self) -> &mut Clipboard { &mut self.m_clipboard }

    pub fn resize(&mut self, width: u32, height: u32) { self.m_surface.resize(width, height); }

    // the windows the app opened besides the main one, such as popped out views
    pub fn windows(&self) -> Vec<WindowKey> { self.m_windows.keys().copied().collect() }

    // the pixels of an opened window as its last frame drew them
    pub fn captureWindow(&mut self, key: WindowKey) -> Result<PixelCanvas, GuiError> {
        let window: &mut Offscreen = self
            .m_windows
            .get_mut(&key)
            .ok_or_else(|| GuiError::App(format!("headless run has no window {}", key.0)))?;
        Ok(window.m_surface.capture(&self.m_gpu, &window.m_draw, window.m_clear)?)
    }

    // runs one frame of the app and reads the pixels back
    pub fn frame<A: App>(&mut self, app: &mut A) -> Result<PixelCanvas, GuiError> { self.capture(app, None) }

    // runs one frame without reading pixels back, filling the widget tree when one is given
    pub fn step<A: App>(&mut self, app: &mut A, tree: Option<&mut WidgetTree>) { self.draw(app, tree); }

    // runs one frame, fills the widget tree when one is given and reads the pixels back
    pub fn capture<A: App>(&mut self, app: &mut A, tree: Option<&mut WidgetTree>) -> Result<PixelCanvas, GuiError> {
        let clear: Color = self.draw(app, tree);
        Ok(self.m_surface.capture(&self.m_gpu, &self.m_draw, clear)?)
    }

    fn draw<A: App>(&mut self, app: &mut A, tree: Option<&mut WidgetTree>) -> Color {
        let (width, height): (u32, u32) = self.m_surface.size();

        self.m_draw.clear();
        let mut frame: Frame<'_> = Frame {
            m_gpu: &mut self.m_gpu,
            m_draw: &mut self.m_draw,
            m_input: &self.m_input,
            m_width: width,
            m_height: height,
            m_scale: self.m_input.m_scale,
            m_clear: Color::BLACK,
            m_commands: &mut self.m_commands,
            m_clipboard: &mut self.m_clipboard,
            m_tree: tree,
            m_snap: !self.m_live,
        };
        app.frame(self.m_key, &mut frame);

        let clear: Color = frame.m_clear;

        self.m_input.endFrame();

        self.drawWindows(app);

        self.applyCommands(app);
        clear
    }

    // every opened window draws each step with no input of its own
    fn drawWindows<A: App>(&mut self, app: &mut A) {
        for (key, window) in &mut self.m_windows {
            let (width, height): (u32, u32) = window.m_surface.size();

            window.m_draw.clear();
            let mut frame: Frame<'_> = Frame {
                m_gpu: &mut self.m_gpu,
                m_draw: &mut window.m_draw,
                m_input: &window.m_input,
                m_width: width,
                m_height: height,
                m_scale: window.m_input.m_scale,
                m_clear: Color::BLACK,
                m_commands: &mut self.m_commands,
                m_clipboard: &mut self.m_clipboard,
                m_tree: None,
                m_snap: !self.m_live,
            };
            app.frame(*key, &mut frame);

            window.m_clear = frame.m_clear;

            window.m_input.endFrame();
        }
    }

    // opens and closes offscreen windows, there are no timers offscreen so the rest is dropped
    fn applyCommands<A: App>(&mut self, app: &mut A) {
        for (key, spec) in std::mem::take(&mut self.m_commands.m_open) {
            let window: Offscreen = self.offscreen(&spec);
            self.m_windows.insert(key, window);
        }

        for key in std::mem::take(&mut self.m_commands.m_close) {
            if self.m_windows.remove(&key).is_some() {
                app.closed(key, &mut self.m_commands);
                continue;
            }

            tracing::debug!(window = key.0, "headless host keeps its main window open");
        }

        let commands: &mut Commands = &mut self.m_commands;
        commands.m_redraw.clear();

        commands.m_redrawAll = false;

        commands.m_wake.clear();

        commands.m_cursor.clear();

        commands.m_ime.clear();

        commands.m_visible.clear();

        commands.m_drag.clear();

        commands.m_minimize.clear();

        commands.m_exit = false;
    }

    // an offscreen window at the main window's scale
    fn offscreen(&mut self, spec: &WindowSpec) -> Offscreen {
        let scale: f32 = self.m_input.m_scale;
        let width: u32 = (spec.m_width as f32 * scale).round().max(1.0) as u32;
        let height: u32 = (spec.m_height as f32 * scale).round().max(1.0) as u32;
        Offscreen {
            m_surface: Surface::offscreen(&mut self.m_gpu, width, height),
            m_draw: DrawList::new(self.m_gpu.whiteSprite()),
            m_input: RawInput::new(scale),
            m_clear: Color::BLACK,
        }
    }
}
