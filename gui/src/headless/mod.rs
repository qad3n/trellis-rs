use crate::context::{Gui, Ui};
use crate::error::GuiError;
use crate::host::{App, Commands, Frame, Headless, KeyInput, Modifiers, PointerButton, RawInput, WindowKey};
use crate::theme::Theme;
pub use script::{Chord, Script, Step, Target};
use std::path::Path;
pub use tree::{Role, Widget, WidgetTree};
use trellis_core::Vec2;
use trellis_render::{Gpu, PixelCanvas};
use winit::keyboard::{NativeKeyCode, PhysicalKey};

mod script;
mod tree;

mod pace {
    // frames drawn after every step so layouts settle and popups open
    pub const SETTLE: u32 = 4;
    // a drag moves in this many frames so it passes the drag threshold on the way
    pub const DRAG_FRAMES: u32 = 8;
}

// the window a headless run draws, sizes in logical pixels
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub m_width: u32,
    pub m_height: u32,
    pub m_scale: f32,
    pub m_settle: u32,
    // motion steps real time instead of snapping, for motion shots
    pub m_live: bool,
}

impl Shot {
    pub fn new(width: u32, height: u32) -> Self {
        Self { m_width: width, m_height: height, m_scale: 1.0, m_settle: pace::SETTLE, m_live: false }
    }

    pub fn withScale(mut self, scale: f32) -> Self {
        self.m_scale = scale;
        self
    }

    pub fn withLive(mut self, live: bool) -> Self {
        self.m_live = live;
        self
    }
}

// the last frame of a run as pixels and as a widget tree
pub struct Capture {
    pub m_image: PixelCanvas,
    pub m_tree: WidgetTree,
}

impl Capture {
    pub fn savePng(&self, path: &Path) -> Result<(), GuiError> { Ok(self.m_image.savePng(path)?) }

    pub fn saveTree(&self, path: &Path) -> Result<(), GuiError> {
        std::fs::write(path, self.m_tree.text()).map_err(|source| GuiError::Io { path: path.to_path_buf(), source })
    }
}

// drives one app offscreen through scripted input and records each frame's widget tree
pub struct Runner<'a, A: App> {
    m_app: &'a mut A,
    m_host: Headless,
    m_tree: WidgetTree,
    m_settle: u32,
}

impl<'a, A: App> Runner<'a, A> {
    pub fn new(app: &'a mut A, shot: Shot) -> Result<Self, GuiError> {
        let (width, height): (u32, u32) = physical(shot);
        let mut host: Headless = Headless::new(app, width, height, shot.m_scale)?;
        host.setLive(shot.m_live);

        let mut runner: Self = Self { m_app: app, m_host: host, m_tree: WidgetTree::new(), m_settle: shot.m_settle };
        runner.frames(runner.m_settle);
        Ok(runner)
    }

    // the widgets of the last frame drawn
    pub fn tree(&self) -> &WidgetTree { &self.m_tree }

    pub fn frames(&mut self, count: u32) {
        for _ in 0..count {
            self.m_host.step(self.m_app, Some(&mut self.m_tree));
        }
    }

    pub fn script(&mut self, script: &Script) -> Result<(), GuiError> {
        for step in &script.m_steps {
            self.step(step)?;
        }
        Ok(())
    }

    pub fn step(&mut self, step: &Step) -> Result<(), GuiError> {
        match step {
            Step::Click(target) => {
                let at: Vec2 = self.locate(target)?;
                self.click(at, PointerButton::Primary);
            }

            Step::RightClick(target) => {
                let at: Vec2 = self.locate(target)?;
                self.click(at, PointerButton::Secondary);
            }

            Step::At(at) => self.click(*at, PointerButton::Primary),
            Step::Key(chord) => self.press(chord),
            Step::Type(text) => {
                self.m_host.input().m_text.push_str(text);

                self.frames(1);
            }

            Step::Drag(from, to) => self.drag(*from, *to),
            Step::Wheel(delta) => {
                let input: &mut RawInput = self.m_host.input();
                input.m_wheel.y += delta * input.m_scale;

                self.frames(1);
            }

            Step::Wait(count) => self.frames(*count),
        }
        self.frames(self.m_settle);
        Ok(())
    }

    // draws one more frame and keeps its pixels and widget tree
    pub fn capture(&mut self) -> Result<Capture, GuiError> {
        let image: PixelCanvas = self.m_host.capture(self.m_app, Some(&mut self.m_tree))?;
        Ok(Capture { m_image: image, m_tree: self.m_tree.clone() })
    }

    // windows the app opened during the run, such as popped out views
    pub fn windows(&self) -> Vec<WindowKey> { self.m_host.windows() }

    // the pixels of an opened window as the last step drew it
    pub fn captureWindow(&mut self, key: WindowKey) -> Result<PixelCanvas, GuiError> { self.m_host.captureWindow(key) }

    // the middle of the named widget in the last frame
    fn locate(&self, target: &Target) -> Result<Vec2, GuiError> {
        let widget: &Widget = self.m_tree.find(&target.m_label, target.m_nth).ok_or_else(|| {
            GuiError::Script(format!(
                "no widget named {} #{}, run with --tree to list them",
                target.m_label, target.m_nth
            ))
        })?;
        Ok(widget.m_rect.center())
    }

    fn point(&mut self, at: Vec2) {
        let input: &mut RawInput = self.m_host.input();
        input.m_pointer = Some(at * input.m_scale);
    }

    fn click(&mut self, at: Vec2, button: PointerButton) {
        self.point(at);

        self.frames(1);

        self.m_host.input().button(button, true);

        self.frames(1);

        self.m_host.input().button(button, false);

        self.frames(1);
    }

    fn drag(&mut self, from: Vec2, to: Vec2) {
        self.point(from);

        self.frames(1);

        self.m_host.input().button(PointerButton::Primary, true);

        self.frames(1);
        for frame in 1..=pace::DRAG_FRAMES {
            let share: f32 = frame as f32 / pace::DRAG_FRAMES as f32;
            self.point(from.lerp(to, share));

            self.frames(1);
        }
        self.m_host.input().button(PointerButton::Primary, false);

        self.frames(1);
    }

    fn press(&mut self, chord: &Chord) {
        let code: PhysicalKey = PhysicalKey::Unidentified(NativeKeyCode::Unidentified);
        let input: &mut RawInput = self.m_host.input();
        input.m_modifiers = chord.m_mods;

        input.m_keys.push(KeyInput { m_key: chord.m_key.clone(), m_code: code, m_pressed: true, m_repeat: false });

        self.frames(1);

        let input: &mut RawInput = self.m_host.input();
        input.m_keys.push(KeyInput { m_key: chord.m_key.clone(), m_code: code, m_pressed: false, m_repeat: false });

        input.m_modifiers = Modifiers::NONE;

        self.frames(1);
    }
}

// runs an app offscreen through the script and captures the frame after its last step
pub fn run<A: App>(app: &mut A, shot: Shot, script: &Script) -> Result<Capture, GuiError> {
    let mut runner: Runner<'_, A> = Runner::new(app, shot)?;
    runner.script(script)?;
    runner.capture()
}

// the same for a bare interface closure drawn on a default theme
pub fn runUi(shot: Shot, script: &Script, build: impl FnMut(&mut Ui<'_>)) -> Result<Capture, GuiError> {
    let mut app: Closure<_> = Closure { m_build: build, m_gui: None };
    run(&mut app, shot, script)
}

// an app that draws one closure in its only window
struct Closure<F> {
    m_build: F,
    m_gui: Option<Gui>,
}

impl<F: FnMut(&mut Ui<'_>)> App for Closure<F> {
    fn start(&mut self, _commands: &mut Commands) {}

    fn load(&mut self, gpu: &mut Gpu) -> Result<(), GuiError> {
        self.m_gui = Some(Gui::new(gpu, Theme::default())?);
        Ok(())
    }

    fn frame(&mut self, window: WindowKey, frame: &mut Frame<'_>) {
        let Some(gui) = self.m_gui.as_mut() else {
            return;
        };

        let build: &mut F = &mut self.m_build;
        gui.frame(window, frame, |ui| build(ui));
    }
}

// the offscreen surface size in device pixels
fn physical(shot: Shot) -> (u32, u32) {
    let width: f32 = shot.m_width as f32 * shot.m_scale;
    let height: f32 = shot.m_height as f32 * shot.m_scale;
    (width.round().max(1.0) as u32, height.round().max(1.0) as u32)
}
