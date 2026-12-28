use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_gui::{
    Action, Bind, Board, Key, KeyChord, List, Marks, Scroll, Size, Slot, Space, Stack, Status, TextStyle, Ui,
};

const NAMES: [&str; 5] = ["Alpha", "Beta", "Gamma", "Delta", "Omega"];
const STATES: [&str; 3] = ["Off", "Show", "Hide"];
const TILES: usize = 6;
const LINES: usize = 40;

mod size {
    use trellis_core::Vec2;

    pub const BOARD: Vec2 = Vec2::new(360.0, 160.0);
    pub const WORLD: Vec2 = Vec2::new(600.0, 300.0);
    pub const TILE: f32 = 40.0;
    pub const AREA: f32 = 130.0;
    pub const WINDOW: Vec2 = Vec2::new(320.0, 220.0);
}

// widgets with no better page of their own
pub struct MoreDemo {
    m_board: Board,
    m_marked: List,
    m_nested: List,
    m_colour: usize,
    m_states: [usize; 5],
    m_key: KeyChord,
    m_telling: bool,
    m_small: bool,
    m_said: String,
}

impl MoreDemo {
    pub fn new() -> Self {
        Self {
            m_board: Board::new().withZoom(0.25, 4.0),
            m_marked: List::new(),
            m_nested: List::new(),
            m_colour: 0,
            m_states: [0; 5],
            m_key: KeyChord::new(&[Bind::Key(Key::Home)]),
            m_telling: false,
            m_small: false,
            m_said: "nothing pressed".to_string(),
        }
    }

    pub fn draw(&mut self, ui: &mut Ui<'_>) {
        ui.heading("More");
        ui.muted(&self.m_said);

        self.headers(ui);

        self.lists(ui);

        self.choices(ui);

        self.canvas(ui);

        self.windows(ui);
    }

    fn headers(&mut self, ui: &mut Ui<'_>) {
        ui.headerWith("Header with a note", "3 of 5");
        ui.subHeader("Small capitals");
        ui.sectionWith("Section with a note", "2 changed", true, |ui| {
            ui.emptyNote("Nothing here yet.");
        });
        if ui.badgeButton("Clickable badge", Status::Warning).tip("Opens its panel in a real app").clicked() {
            self.m_said = "badge pressed".to_string();
        }
    }

    fn lists(&mut self, ui: &mut Ui<'_>) {
        ui.header("Lists");

        let marks = |index: usize| Marks { m_dirty: index == 1, m_fault: index == 2 };
        ui.size(Size::Fixed(size::AREA)).listMarked(
            &mut self.m_marked,
            NAMES.len(),
            |index| NAMES[index].to_string(),
            marks,
        );
        let label = |index: usize| NAMES[index].to_string();
        ui.size(Size::Fixed(size::AREA)).listNested(
            &mut self.m_nested,
            NAMES.len(),
            label,
            |index| index.min(2) as u32,
            |index| index == 4,
        );
        ui.size(Size::Fixed(size::AREA))
            .scrollLog(LINES, TextStyle::Mono, |index| (NAMES[index % NAMES.len()], Slot::MutedText));
    }

    fn choices(&mut self, ui: &mut Ui<'_>) {
        ui.header("Choices");
        ui.row(|ui| {
            let colours: [Color; 4] =
                [Slot::Accent, Slot::Positive, Slot::Warning, Slot::Danger].map(|slot| ui.color(slot));
            for (index, color) in colours.into_iter().enumerate() {
                if ui.id(index, |ui| ui.swatch(color, self.m_colour == index).clicked()) {
                    self.m_colour = index;
                }
            }
        });
        ui.cycleButton(&mut self.m_states, &NAMES, &STATES).tip("Each click moves a row to its next state");
        ui.row(|ui| {
            ui.label("Key alone");
            ui.keyButton(&mut self.m_key).tip("Click then press a key");
        });
    }

    fn canvas(&mut self, ui: &mut Ui<'_>) {
        ui.header("Board");
        ui.muted("The wheel zooms, a right or middle drag pans.");

        let (tile, line): (Color, Color) = (ui.color(Slot::Accent), ui.color(Slot::Border));
        ui.board(&mut self.m_board, size::BOARD, size::WORLD, |painter, _, view| {
            painter.rect(view.area(Rect::fromPosSize(Vec2::ZERO, size::WORLD)), line);
            for index in 0..TILES {
                let at: Vec2 = Vec2::new(size::TILE * (index as f32 * 2.0 + 1.0), size::TILE * (index % 3 + 1) as f32);
                painter.rect(view.area(Rect::fromPosSize(at, Vec2::splat(size::TILE))), tile);
            }
        });
    }

    fn windows(&mut self, ui: &mut Ui<'_>) {
        ui.header("Windows");

        let actions: [Action<'_>; 2] = [Action::new("Tell me"), Action::new("Small window")];
        match ui.buttonRow(&actions) {
            Some(0) => self.m_telling = true,
            Some(_) => self.m_small = !self.m_small,
            None => {}
        }

        ui.info("Notice", &mut self.m_telling, |ui| {
            ui.label("A dialog with one button.");
        });
        ui.windowSized("Small window", size::WINDOW, &mut self.m_small, |ui| {
            ui.stack(Stack::vertical().withGap(Space::Sm), |ui| {
                ui.label("Drag any side or corner to resize it.");
                ui.scroll(Scroll::Vertical, |ui| {
                    ui.muted("Its body scrolls.");
                });
            });
        });
    }
}
