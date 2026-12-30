use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_gui::{
    Action, Align, Bind, Choices, Hint, Key, KeyChord, KeyMode, Picked, Rolled, SelectItem, SelectStyle, Slot, Tag,
    Tone, Ui, Unit,
};

const ANCHORS: [&str; 4] = ["Top left", "Top right", "Bottom left", "Bottom right"];
const KINDS: [&str; 4] = ["Boxes", "Lines", "Names", "Health"];
const TEAMS: [&str; 3] = ["Red", "Blue", "Green"];
const STANCES: [&str; 3] = ["Neutral", "Friend", "Enemy"];
const CHIPS: [&str; 3] = ["New", "Rare", "Shared"];
const HINTS: [Hint<'_>; 4] = [
    Hint { m_inactive: false, m_note: "", m_tip: "A box around each one" },
    Hint { m_inactive: false, m_note: "slow", m_tip: "" },
    Hint { m_inactive: false, m_note: "", m_tip: "" },
    Hint { m_inactive: true, m_note: "soon", m_tip: "Not ready yet" },
];
const SEEDS: [&str; 3] = ["amber", "cobalt", "olive"];

mod ink {
    use trellis_core::math::Color;

    pub const RED: Color = Color::rgba(0.85, 0.32, 0.32, 1.0);
    pub const GREEN: Color = Color::rgba(0.32, 0.72, 0.42, 1.0);
    pub const BLUE: Color = Color::rgba(0.32, 0.52, 0.86, 1.0);
}

mod look {
    pub const ENTRIES: usize = 12;
    pub const CARD: f32 = 220.0;
    pub const ROW: f32 = 24.0;
    pub const ACTIONS: f32 = 28.0;
}

mod range {
    pub const SCALE: f32 = 4.0;
    pub const FAR: f32 = 1000.0;
    pub const SHARE: f32 = 100.0;
    pub const TURNS: f32 = 10.0;
    pub const TURN: f32 = 0.5;
}

// every labelled row and inline control of the kit
pub struct RowsDemo {
    m_scale: f32,
    m_reach: f32,
    m_share: f32,
    m_turns: f32,
    m_past: f32,
    m_menu: KeyChord,
    m_ping: KeyChord,
    m_jump: KeyChord,
    m_fly: KeyChord,
    m_flight: KeyMode,
    m_flying: bool,
    m_kinds: [bool; 4],
    m_pinned: [bool; 4],
    m_anchor: usize,
    m_name: String,
    m_seed: String,
    m_password: String,
    m_rolls: usize,
    m_flags: [bool; 5],
    m_colors: [Color; 2],
    m_teams: [usize; 3],
    m_chips: Vec<&'static str>,
    m_entries: Vec<bool>,
    m_selected: Option<usize>,
    m_status: String,
}

impl RowsDemo {
    pub fn new() -> Self {
        Self {
            m_scale: 1.0,
            m_reach: range::FAR,
            m_share: 40.0,
            m_turns: 2.5,
            m_past: 9.0,
            m_menu: KeyChord::new(&[Bind::Key(Key::Insert)]),
            m_ping: KeyChord::new(&[Bind::Key(Key::Insert)]),
            m_jump: KeyChord::new(&[Bind::Ctrl, Bind::Key(Key::Char('i'))]),
            m_fly: KeyChord::default(),
            m_flight: KeyMode::default(),
            m_flying: false,
            m_kinds: [true, true, false, false],
            m_pinned: [true, false, false, false],
            m_anchor: 0,
            m_name: "Preset one".to_string(),
            m_seed: SEEDS[0].to_string(),
            m_password: "not a real one".to_string(),
            m_rolls: 0,
            m_flags: [true, true, true, true, false],
            m_colors: [ink::RED, ink::BLUE],
            m_teams: [0, 1, 2],
            m_chips: vec!["north gate", "harbour", "old mill", "quarry", "lighthouse"],
            m_entries: (0..look::ENTRIES).map(|index| index % 3 != 0).collect(),
            m_selected: Some(1),
            m_status: "nothing pressed".to_string(),
        }
    }

    pub fn draw(&mut self, ui: &mut Ui<'_>) {
        ui.heading("Rows");
        ui.statusLine(&self.m_status);

        ui.section("Sliders", true, |ui| self.sliders(ui));
        ui.section("Keys", true, |ui| self.keys(ui));
        ui.section("Choices", true, |ui| self.choices(ui));
        ui.section("Fields", true, |ui| self.fields(ui));
        ui.section("Inline controls", true, |ui| self.inline(ui));
        ui.section("Buttons", true, |ui| self.buttons(ui));
        ui.section("Text rows", true, texts);
        ui.section("Tags", true, |ui| self.tags(ui));
        ui.section("Select list", true, |ui| self.list(ui));
        ui.section("Empty states", true, |ui| self.empty(ui));
    }

    fn sliders(&mut self, ui: &mut Ui<'_>) {
        ui.sliderRow("Scale", &mut self.m_scale, 0.0..=range::SCALE, Unit::Factor).tip("Double click the name to type");
        ui.sliderRow("Distance", &mut self.m_reach, 0.0..=range::FAR, Unit::Distance);
        ui.sliderRow("Opacity", &mut self.m_share, 0.0..=range::SHARE, Unit::Percent);
        ui.sliderStep("Spin", &mut self.m_turns, 0.0..=range::TURNS, range::TURN, Unit::Custom(" turns/s"));

        let past: bool = ui.sliderRow("Past the range", &mut self.m_past, 0.0..=range::SCALE, Unit::Metres).outside();
        if past {
            ui.noteTinted("This value is outside the slider", ink::RED);
        }
    }

    fn keys(&mut self, ui: &mut Ui<'_>) {
        let menu: KeyChord = self.m_menu;
        ui.keybind("Open the menu", &mut self.m_menu);
        ui.keybindWith("Ping", &mut self.m_ping, |chord| {
            let taken: bool = chord.bound() && *chord == menu;
            taken.then(|| "Also opens the menu".to_string())
        });
        ui.toggleKey(&mut self.m_flying, "Fly", &mut self.m_fly, &mut self.m_flight);

        if ui.buttonKey(&Action::new("Jump"), &mut self.m_jump) {
            self.m_status = "jumped".to_string();
        }
    }

    fn choices(&mut self, ui: &mut Ui<'_>) {
        ui.multiSelect("Shown", &mut self.m_kinds, &Choices::new(&KINDS).withHints(&HINTS));
        ui.multiSelect("At least one", &mut self.m_pinned, &Choices::new(&KINDS).withPinned());

        if ui.cycleRow("Anchor", ANCHORS[self.m_anchor]).tip("Click for the next corner").clicked() {
            self.m_anchor = (self.m_anchor + 1) % ANCHORS.len();
        }
    }

    fn fields(&mut self, ui: &mut Ui<'_>) {
        ui.passwordRow("Password", &mut self.m_password);

        if ui.applyRow("Name", &mut self.m_name).clicked() {
            self.m_status = format!("applied {}", self.m_name);
        }

        if ui.actionRow("Export as", &mut self.m_name, "Export").clicked() {
            self.m_status = format!("exported {}", self.m_name);
        }

        match ui.rollRow("Seed", &mut self.m_seed) {
            Some(Rolled::Apply) => self.m_status = format!("applied {}", self.m_seed),

            Some(Rolled::Roll) => {
                self.m_rolls += 1;
                self.m_seed = SEEDS[self.m_rolls % SEEDS.len()].to_string();
            }

            None => {}
        }
    }

    fn inline(&mut self, ui: &mut Ui<'_>) {
        let [color, style, kinds, teams, long]: &mut [bool; 5] = &mut self.m_flags;
        let [first, second]: &mut [Color; 2] = &mut self.m_colors;
        ui.toggleWith(color, "Colour", |ui| {
            ui.tint(first);
        });
        ui.toggleWith(style, "Style and colours", |ui| {
            ui.dropdownFit(&mut self.m_anchor, &ANCHORS);
            ui.tintPair(second, first);
        });
        ui.toggleWith(kinds, "Kinds", |ui| {
            ui.multiButton(&mut self.m_kinds, &Choices::new(&KINDS));
        });
        ui.toggleCycle(teams, "Teams", &mut self.m_teams, &TEAMS, &STANCES);
        ui.toggleWith(long, "A label too long for one line moves onto the next one beside its control", |ui| {
            ui.dropdownFit(&mut self.m_anchor, &ANCHORS);
        });
    }

    fn buttons(&mut self, ui: &mut Ui<'_>) {
        let pair: [Action<'_>; 2] = [Action::new("Save").withTone(Tone::Primary), Action::new("Load")];
        let triple: [Action<'_>; 3] = [
            Action::new("Copy").withTip("Copy the preset"),
            Action::new("Paste").withEnabled(false),
            Action::new("Remove").withTone(Tone::Danger),
        ];
        for actions in [&pair[..], &triple[..]] {
            if let Some(index) = ui.buttonRow(actions) {
                self.m_status = format!("pressed {}", actions[index].m_label);
            }
        }
        ui.horizontal(|ui| {
            for text in ["+", "-"] {
                if ui.endButton(text).clicked() {
                    self.m_status = format!("pressed {text}");
                }
            }
        });
    }

    fn tags(&mut self, ui: &mut Ui<'_>) {
        let tags: [Tag; 2] = [Tag::new("Ready", ink::GREEN), Tag::counted("Changed", 2, ink::BLUE)];
        ui.tagHeader("Header with tags", &tags);
        ui.tagRow(&tags, Align::Start);

        let accent: Color = ui.color(Slot::Accent);
        if let Some(index) = ui.chipFlow(&self.m_chips, accent, Some("Click to remove")) {
            self.m_chips.remove(index);
        }
    }

    fn list(&mut self, ui: &mut Ui<'_>) {
        for compact in [false, true] {
            let style: SelectStyle<'_> = SelectStyle { m_chips: &CHIPS, m_compact: compact, m_reveal: None };
            let entries: &[bool] = &self.m_entries;
            let picked: Option<Picked> = ui.selectList(entries.len(), self.m_selected, &style, |index| SelectItem {
                m_title: format!("Entry {index}"),
                m_detail: format!("Group {}", index / 4),
                m_enabled: entries[index],
                m_chips: index as u32,
            });
            match picked {
                Some(Picked::Select(index)) => self.m_selected = Some(index),
                Some(Picked::Toggle(index)) => self.m_entries[index] = !self.m_entries[index],
                None => {}
            }
        }
    }

    fn empty(&mut self, ui: &mut Ui<'_>) {
        let width: f32 = ui.available().w;
        let message: &str = "Presets you save show up here. Save the current setup to make the first one.";
        let boxed: Rect = ui.place(Vec2::new(width, look::CARD));
        if ui.emptyCard(boxed, "No presets", message, Some("New preset")).clicked() {
            self.m_status = "made a preset".to_string();
        }

        let plain: Rect = ui.place(Vec2::new(width, look::CARD));
        ui.emptyFill(plain, "Nothing found", "Try fewer words.", look::ACTIONS, |ui| {
            if ui.buttonRow(&[Action::new("Clear search")]).is_some() {
                self.m_status = "cleared the search".to_string();
            }
        });
    }
}

fn texts(ui: &mut Ui<'_>) {
    ui.infoRow("Version", "1.4.2");
    ui.infoRow("Notes", "A value too long for the right half of its row moves under the label and wraps there");
    ui.countLine(3, "preset", " saved", ", one shared");
    ui.countLine(1, "preset", "", "");
    ui.noteLine("A note in small grey text");

    ui.divider();

    ui.banner("Update ready", "Restart to use the new version.", ink::GREEN);
    ui.banner("Offline", "", ink::RED);
    ui.loadingLine("");
    ui.loadingLine("Reading presets");

    let width: f32 = ui.available().w;
    let tinted: Rect = ui.place(Vec2::new(width, look::ROW));
    ui.rowAccent(tinted, ink::BLUE);

    let picked: Rect = ui.place(Vec2::new(width, look::ROW));
    ui.rowHighlight(picked);
}
