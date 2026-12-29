use std::path::PathBuf;
use trellis_gui::headless::{self, Capture, Script, Shot};
use trellis_gui::host::{self, App, Commands, Frame, WindowKey, WindowSpec};
use trellis_gui::{Gui, GuiError, Level, Shell, ShellAction, Slot, Theme, Ui};
use trellis_render::Gpu;

#[path = "common/style.rs"]
mod style;

const OUT: &str = "--out";
const SIZE: (u32, u32) = (400, 300);
const TITLE: &str = "Trellis panel";
const TITLE_RUNS: [(&str, Slot); 2] = [("Trellis ", Slot::Text), ("panel", Slot::Accent)];

// a small window that draws its own title band and footer
struct Panel {
    m_theme: Theme,
    m_gui: Option<Gui>,
    m_name: String,
    m_password: String,
    m_remember: bool,
}

impl Panel {
    fn new(theme: Theme) -> Self {
        Self { m_theme: theme, m_gui: None, m_name: String::new(), m_password: String::new(), m_remember: true }
    }

    fn draw(&mut self, ui: &mut Ui<'_>) -> ShellAction {
        let shell: Shell<'_> =
            Shell::new(&TITLE_RUNS).withMeta("Sample").withFooter("All rights reserved.", "v0.1.0").withStripe();
        ui.shell(&shell, |ui| {
            ui.input(&mut self.m_name, "Name");

            let entered: bool = ui.secret(&mut self.m_password, "Password").submitted();

            ui.checkbox(&mut self.m_remember, "Remember me");

            let ready: bool = !self.m_name.is_empty() && !self.m_password.is_empty();
            if ui.enabled(ready).button("Sign in").primary().clicked() || (entered && ready) {
                ui.toast(Level::Success, "Signed in");
            }
        })
    }
}

impl App for Panel {
    fn start(&mut self, commands: &mut Commands) {
        commands.open(WindowSpec {
            m_title: TITLE.to_string(),
            m_width: SIZE.0,
            m_height: SIZE.1,
            m_decorated: false,
            m_resizable: false,
            m_centered: true,
            m_topmost: false,
            m_icon: None,
        });
    }

    fn load(&mut self, gpu: &mut Gpu) -> Result<(), GuiError> {
        self.m_gui = Some(Gui::new(gpu, self.m_theme)?);
        Ok(())
    }

    fn frame(&mut self, window: WindowKey, frame: &mut Frame<'_>) {
        let Some(mut gui) = self.m_gui.take() else {
            return;
        };

        let mut action: ShellAction = ShellAction::default();
        gui.frame(window, frame, |ui| action = self.draw(ui));
        if action.m_close {
            frame.m_commands.exit();
        }

        self.m_gui = Some(gui);
    }
}

// panel [--style <name>] <steps> --out <png> draw offscreen
fn main() -> Result<(), GuiError> {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let mut panel: Panel = Panel::new(style::chosen(&mut words)?);
    let Some(index) = words.iter().position(|word| word == OUT) else {
        return host::run(panel);
    };

    let out: PathBuf =
        words.get(index + 1).map(PathBuf::from).ok_or_else(|| GuiError::Script("--out takes a path".to_string()))?;
    words.drain(index..=index + 1);

    let capture: Capture = headless::run(&mut panel, Shot::new(SIZE.0, SIZE.1), &Script::parse(&words)?)?;
    capture.savePng(&out)
}
