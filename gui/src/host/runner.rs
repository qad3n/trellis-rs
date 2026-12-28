use super::commands::earliest;
use super::{App, Clipboard, Commands, Cursor, Frame, RawInput, WindowKey, WindowSpec};
use crate::error::GuiError;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Instant;
use trellis_core::math::Color;
use trellis_render::{DrawList, Gpu, RenderError, Surface, SurfaceSettings};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{CursorIcon, Window, WindowId};

const VSYNC: bool = true;

struct HostWindow {
    m_surface: Surface,
    m_window: Arc<Window>,
    m_input: RawInput,
    m_draw: DrawList,
    m_wake: Option<Instant>,
}

struct Host<A: App> {
    m_app: A,
    m_gpu: Option<Gpu>,
    m_windows: BTreeMap<WindowKey, HostWindow>,
    m_keys: HashMap<WindowId, WindowKey>,
    m_commands: Commands,
    m_clipboard: Clipboard,
    m_started: bool,
    m_error: Option<GuiError>,
}

impl<A: App> Host<A> {
    fn new(app: A) -> Self {
        Self {
            m_app: app,
            m_gpu: None,
            m_windows: BTreeMap::new(),
            m_keys: HashMap::new(),
            m_commands: Commands::default(),
            m_clipboard: Clipboard::new(),
            m_started: false,
            m_error: None,
        }
    }

    fn fail(&mut self, eventLoop: &ActiveEventLoop, error: GuiError) {
        tracing::error!(%error, "gui host stopped");

        self.m_error = Some(error);

        eventLoop.exit();
    }

    // carries out what the app queued, in the order open, close, redraw, wake, cursor, ime, visibility, exit
    fn apply(&mut self, eventLoop: &ActiveEventLoop) -> Result<(), GuiError> {
        for (key, spec) in std::mem::take(&mut self.m_commands.m_open) {
            self.open(eventLoop, key, &spec)?;
        }

        for key in std::mem::take(&mut self.m_commands.m_close) {
            let Some(closed) = self.m_windows.remove(&key) else {
                continue;
            };

            self.m_keys.remove(&closed.m_window.id());

            self.m_app.closed(key, &mut self.m_commands);
        }

        for key in std::mem::take(&mut self.m_commands.m_redraw) {
            if let Some(window) = self.m_windows.get(&key) {
                window.m_window.request_redraw();
            }
        }

        if std::mem::take(&mut self.m_commands.m_redrawAll) {
            for window in self.m_windows.values() {
                window.m_window.request_redraw();
            }
        }

        for (key, at) in std::mem::take(&mut self.m_commands.m_wake) {
            if let Some(window) = self.m_windows.get_mut(&key) {
                window.m_wake = Some(earliest(window.m_wake, at));
            }
        }

        for (key, cursor) in std::mem::take(&mut self.m_commands.m_cursor) {
            if let Some(window) = self.m_windows.get(&key) {
                window.m_window.set_cursor(cursorIcon(cursor));
            }
        }

        for (key, area) in std::mem::take(&mut self.m_commands.m_ime) {
            if let Some(window) = self.m_windows.get(&key) {
                let position: LogicalPosition<f32> = LogicalPosition::new(area.x, area.y);
                window.m_window.set_ime_cursor_area(position, LogicalSize::new(area.w, area.h));
            }
        }

        for (key, visible) in std::mem::take(&mut self.m_commands.m_visible) {
            if let Some(window) = self.m_windows.get(&key) {
                window.m_window.set_visible(visible);
            }
        }

        let finished: bool = self.m_commands.m_exit || self.m_windows.is_empty();
        if finished {
            eventLoop.exit();
        }
        Ok(())
    }

    fn open(&mut self, eventLoop: &ActiveEventLoop, key: WindowKey, spec: &WindowSpec) -> Result<(), GuiError> {
        let attributes: winit::window::WindowAttributes = Window::default_attributes()
            .with_title(spec.m_title.clone())
            .with_inner_size(LogicalSize::new(spec.m_width, spec.m_height));
        let window: Arc<Window> = Arc::new(eventLoop.create_window(attributes)?);
        window.set_ime_allowed(true);

        let size: PhysicalSize<u32> = window.inner_size();
        let settings: SurfaceSettings = SurfaceSettings { m_width: size.width, m_height: size.height, m_vsync: VSYNC };
        let surface: Surface = match &mut self.m_gpu {
            Some(gpu) => Surface::forWindow(gpu, window.clone(), settings)?,

            None => {
                let (mut gpu, surface): (Gpu, Surface) = Gpu::forWindow(window.clone(), settings)?;
                self.m_app.load(&mut gpu)?;

                self.m_gpu = Some(gpu);
                surface
            }
        };
        let Some(gpu) = &self.m_gpu else {
            return Err(GuiError::App("gpu missing after the first window opened".to_string()));
        };

        let draw: DrawList = DrawList::new(gpu.whiteSprite());
        let input: RawInput = RawInput::new(window.scale_factor() as f32);

        window.request_redraw();

        self.m_keys.insert(window.id(), key);
        self.m_windows.insert(
            key,
            HostWindow { m_surface: surface, m_window: window, m_input: input, m_draw: draw, m_wake: None },
        );
        tracing::info!(window = key.0, title = %spec.m_title, "window opened");
        Ok(())
    }

    fn draw(&mut self, key: WindowKey) -> Result<(), RenderError> {
        let (Some(gpu), Some(window)) = (self.m_gpu.as_mut(), self.m_windows.get_mut(&key)) else {
            return Ok(());
        };

        let (width, height): (u32, u32) = window.m_surface.size();

        window.m_draw.clear();
        let mut frame: Frame<'_> = Frame {
            m_gpu: gpu,
            m_draw: &mut window.m_draw,
            m_input: &window.m_input,
            m_width: width,
            m_height: height,
            m_scale: window.m_input.m_scale,
            m_clear: Color::BLACK,
            m_commands: &mut self.m_commands,
            m_clipboard: &mut self.m_clipboard,
            m_tree: None,
            m_snap: false,
        };
        self.m_app.frame(key, &mut frame);

        let clear: Color = frame.m_clear;

        window.m_input.endFrame();
        window.m_surface.render(gpu, &window.m_draw, clear)
    }

    fn event(&mut self, eventLoop: &ActiveEventLoop, key: WindowKey, event: WindowEvent) -> Result<(), GuiError> {
        let Some(window) = self.m_windows.get_mut(&key) else {
            return Ok(());
        };

        match event {
            WindowEvent::CloseRequested => {
                if self.m_app.closing(key, &mut self.m_commands) {
                    self.m_commands.close(key);
                }
            }

            WindowEvent::Resized(size) => {
                window.m_surface.resize(size.width, size.height);

                window.m_window.request_redraw();
            }

            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                window.m_input.m_scale = scale_factor as f32;

                window.m_window.request_redraw();
            }

            WindowEvent::RedrawRequested => self.draw(key)?,

            other => {
                if window.m_input.apply(&other) {
                    window.m_window.request_redraw();
                }
            }
        }
        self.apply(eventLoop)
    }
}

impl<A: App> ApplicationHandler for Host<A> {
    fn resumed(&mut self, eventLoop: &ActiveEventLoop) {
        if self.m_started {
            return;
        }

        self.m_started = true;

        self.m_app.start(&mut self.m_commands);
        if let Err(error) = self.apply(eventLoop) {
            self.fail(eventLoop, error);
        }
    }

    fn window_event(&mut self, eventLoop: &ActiveEventLoop, windowId: WindowId, event: WindowEvent) {
        let Some(key) = self.m_keys.get(&windowId).copied() else {
            return;
        };

        if let Err(error) = self.event(eventLoop, key, event) {
            self.fail(eventLoop, error);
        }
    }

    // idle windows sleep until input or their wake time so the loop never spins
    fn about_to_wait(&mut self, eventLoop: &ActiveEventLoop) {
        let now: Instant = Instant::now();
        let mut next: Option<Instant> = None;
        for window in self.m_windows.values_mut() {
            let Some(at) = window.m_wake else {
                continue;
            };

            if at <= now {
                window.m_wake = None;

                window.m_window.request_redraw();
                continue;
            }

            next = Some(earliest(next, at));
        }

        let flow: ControlFlow = match next {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        };
        eventLoop.set_control_flow(flow);
    }
}

fn cursorIcon(cursor: Cursor) -> CursorIcon {
    match cursor {
        Cursor::Default => CursorIcon::Default,
        Cursor::Pointer => CursorIcon::Pointer,
        Cursor::Text => CursorIcon::Text,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::Grabbing => CursorIcon::Grabbing,
        Cursor::Move => CursorIcon::Move,
        Cursor::ResizeColumn => CursorIcon::ColResize,
        Cursor::ResizeRow => CursorIcon::RowResize,
        Cursor::NotAllowed => CursorIcon::NotAllowed,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::Wait => CursorIcon::Wait,
    }
}

// runs the app until its last window closes or it asks to exit
pub fn run<A: App>(app: A) -> Result<(), GuiError> {
    let eventLoop: EventLoop<()> = EventLoop::new()?;
    eventLoop.set_control_flow(ControlFlow::Wait);

    let mut host: Host<A> = Host::new(app);
    eventLoop.run_app(&mut host)?;
    match host.m_error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}
