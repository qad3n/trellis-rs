use std::path::{Path, PathBuf};
use trellis_core::Vec2;
use trellis_core::math::Color;
use trellis_gui::headless::{self, Capture, Script, Shot};
use trellis_gui::host::{self, App, Commands, Frame, WindowKey, WindowSpec};
use trellis_gui::{Gui, GuiError, Key, Menu, MenuTab, Shortcut, Slot, TextStyle, Theme, Ui};
use trellis_render::Gpu;

#[path = "common/style.rs"]
mod style;

const OUT: &str = "--out";
const SIZE: (u32, u32) = (1280, 860);
const RESET: &str = "reset";
const MODES: [&str; 2] = ["Calm", "Busy"];
const TABS: [MenuTab<'static>; 1] = [MenuTab::new("MAIN")];

#[derive(Clone, Copy, Hash)]
enum Block {
    Welcome,
    Options,
    Danger,
}

#[derive(Clone, Copy)]
struct Options {
    m_enabled: bool,
    m_speed: f32,
    m_mode: usize,
}

impl Default for Options {
    fn default() -> Self { Self { m_enabled: true, m_speed: 1.0, m_mode: 0 } }
}

struct Sample {
    m_theme: Theme,
    m_gui: Option<Gui>,
    m_menu: Menu,
    m_options: Options,
}

impl Sample {
    fn new(theme: Theme) -> Self {
        let mut menu: Menu = Menu::new("SAMPLE").withMeta("Trellis");
        menu.setOpen(true);
        Self { m_theme: theme, m_gui: None, m_menu: menu, m_options: Options::default() }
    }

    fn draw(&mut self, ui: &mut Ui<'_>) {
        if ui.eventsMut().take(Shortcut::plain(Key::Function(1))) {
            self.m_menu.toggle();

            ui.repaint();
        }

        let mut reset: bool = false;
        let options: &mut Options = &mut self.m_options;
        self.m_menu.show(ui, &TABS, |ui, view| {
            view.page(ui, &[Block::Welcome, Block::Options, Block::Danger], |ui, block| match block {
                Block::Welcome => welcome(ui),
                Block::Options => options.draw(ui),
                Block::Danger => reset |= danger(ui, options.m_enabled),
            });
        });
        if reset {
            self.m_menu.confirm(RESET, "Reset every option?");

            ui.repaint();
        }

        if self.m_menu.confirmed(RESET) {
            self.m_options = Options::default();
        }
    }
}

impl Options {
    fn draw(&mut self, ui: &mut Ui<'_>) {
        ui.header("Options");
        ui.toggle(&mut self.m_enabled, "Enabled").tip("A plain toggle row.");

        let (speed, mode): (&mut f32, &mut usize) = (&mut self.m_speed, &mut self.m_mode);
        ui.reveal(self.m_enabled, |ui| {
            ui.field("Speed", |ui| ui.slider(speed, 0.0..=4.0, 0.25).changed());
            ui.field("Mode", |ui| ui.dropdown(mode, &MODES).changed());
        });
    }
}

impl App for Sample {
    fn start(&mut self, commands: &mut Commands) {
        let title: String = "Trellis menu".to_string();
        commands.open(WindowSpec { m_title: title, m_width: SIZE.0, m_height: SIZE.1, ..WindowSpec::default() });
    }

    fn load(&mut self, gpu: &mut Gpu) -> Result<(), GuiError> {
        self.m_gui = Some(Gui::new(gpu, self.m_theme)?);
        Ok(())
    }

    fn frame(&mut self, window: WindowKey, frame: &mut Frame<'_>) {
        let Some(mut gui) = self.m_gui.take() else {
            return;
        };

        gui.frame(window, frame, |ui| self.draw(ui));

        self.m_gui = Some(gui);
    }
}

fn welcome(ui: &mut Ui<'_>) {
    const BAR: f32 = 6.0;
    ui.header("Welcome");
    ui.text("Every block is a plain method. Widgets stack down on their own.", TextStyle::Small, Slot::MutedText);

    let width: f32 = ui.available().w;
    let accent: Color = ui.color(Slot::Accent);
    ui.canvas(Vec2::new(width, BAR), |painter, state| painter.rect(state.m_rect, accent));
}

fn danger(ui: &mut Ui<'_>, enabled: bool) -> bool {
    ui.header("Danger");
    ui.disabled(!enabled, |ui| ui.button("Reset").clicked())
}

// menu [--style <name>] <steps> --out <png> draw offscreen
fn main() -> Result<(), GuiError> {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let theme: Theme = style::chosen(&mut words)?;
    let Some(index) = words.iter().position(|word| word == OUT) else {
        return host::run(Sample::new(theme));
    };

    let out: PathBuf =
        words.get(index + 1).map(PathBuf::from).ok_or_else(|| GuiError::Script("--out takes a path".to_string()))?;
    words.drain(index..=index + 1);

    let capture: Capture = headless::run(&mut Sample::new(theme), Shot::new(SIZE.0, SIZE.1), &Script::parse(&words)?)?;
    save(&capture, &out)
}

fn save(capture: &Capture, out: &Path) -> Result<(), GuiError> {
    capture.savePng(out)?;
    capture.saveTree(&out.with_extension("txt"))?;

    println!("{}", out.display());
    Ok(())
}
