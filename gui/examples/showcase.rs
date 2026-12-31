use std::path::PathBuf;
use trellis_core::math::{Color, Rect};
use trellis_gui::headless::{self, Capture, Script, Shot};
use trellis_gui::host::{self, App, Commands, Frame, WindowKey, WindowSpec};
use trellis_gui::{
    Action, Align, Bind, Cell, Choices, Column, Gui, GuiError, Key, KeyChord, KeyMode, List, Menu, MenuTab, MenuView,
    Scale, Size, Slot, Table, Tag, TextStyle, Theme, Tone, Ui, Unit,
};
use trellis_render::Gpu;

mod flags {
    pub const OUT: &str = "--out";
    pub const SCALE: &str = "--scale";
}

mod window {
    pub const WIDTH: u32 = 900;
    pub const HEIGHT: u32 = 616;
    pub const MARGIN: f32 = 14.0;
}

const TABS: [MenuTab<'static>; 3] =
    [MenuTab::new("SETTINGS").withSubs(&["General", "Controls"]), MenuTab::new("LIBRARY"), MenuTab::new("STATS")];
const WIPE: &str = "wipe";
const QUALITIES: [&str; 3] = ["Low", "Medium", "High"];
const CORNERS: [&str; 4] = ["Top left", "Top right", "Bottom left", "Bottom right"];
const OVERLAYS: [&str; 4] = ["Clock", "Frame rate", "Network", "Battery"];
const TOPICS: &str = "Recorded live at the old pier with two microphones and a borrowed piano.";

struct Song {
    m_title: &'static str,
    m_artist: &'static str,
    m_length: &'static str,
    m_plays: u32,
}

const SONGS: [Song; 9] = [
    Song { m_title: "Harbour Lights", m_artist: "Nine Mile Shore", m_length: "3:42", m_plays: 128 },
    Song { m_title: "Paper Boats", m_artist: "Quiet Tenants", m_length: "4:05", m_plays: 97 },
    Song { m_title: "Low Tide", m_artist: "Nine Mile Shore", m_length: "5:18", m_plays: 86 },
    Song { m_title: "Glasshouse", m_artist: "The Orchard Set", m_length: "2:57", m_plays: 74 },
    Song { m_title: "North Platform", m_artist: "Quiet Tenants", m_length: "3:33", m_plays: 61 },
    Song { m_title: "Copper Wire", m_artist: "Field Office", m_length: "4:49", m_plays: 52 },
    Song { m_title: "Second Winter", m_artist: "The Orchard Set", m_length: "6:10", m_plays: 40 },
    Song { m_title: "Slow Signal", m_artist: "Field Office", m_length: "3:21", m_plays: 33 },
    Song { m_title: "Last Ferry", m_artist: "Nine Mile Shore", m_length: "4:27", m_plays: 21 },
];

struct Goal {
    m_label: &'static str,
    m_count: &'static str,
    m_share: f32,
}

const GOALS: [Goal; 3] = [
    Goal { m_label: "New artists", m_count: "7 of 10", m_share: 0.7 },
    Goal { m_label: "Hours listened", m_count: "18 of 40", m_share: 0.45 },
    Goal { m_label: "Albums finished", m_count: "9 of 10", m_share: 0.9 },
];

#[derive(Clone, Copy, Hash)]
enum Block {
    Interface,
    Sound,
    Overlay,
    Storage,
    Movement,
    Pointer,
    Songs,
    Details,
    Playback,
    Week,
    Seasons,
    Sources,
    Top,
    Goals,
}

struct Options {
    m_scale: f32,
    m_opacity: f32,
    m_quality: usize,
    m_motion: bool,
    m_sync: bool,
    m_muted: bool,
    m_volume: f32,
    m_effects: f32,
    m_overlay: bool,
    m_corner: usize,
    m_shown: [bool; 4],
    m_tint: Color,
    m_profile: String,
    m_open: KeyChord,
    m_search: KeyChord,
    m_skip: KeyChord,
    m_hold: bool,
    m_talk: KeyChord,
    m_mode: KeyMode,
    m_speed: f32,
    m_smooth: bool,
    m_invert: bool,
    m_repeat: bool,
    m_fade: f32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            m_scale: 1.0,
            m_opacity: 85.0,
            m_quality: 2,
            m_motion: true,
            m_sync: false,
            m_muted: false,
            m_volume: 70.0,
            m_effects: 45.0,
            m_overlay: true,
            m_corner: 1,
            m_shown: [true, true, false, false],
            m_tint: Color::hex(0x5AC8A0),
            m_profile: "Evening".to_string(),
            m_open: KeyChord::new(&[Bind::Key(Key::Insert)]),
            m_search: KeyChord::new(&[Bind::Ctrl, Bind::Key(Key::Char('f'))]),
            m_skip: KeyChord::new(&[Bind::Key(Key::Function(8))]),
            m_hold: true,
            m_talk: KeyChord::new(&[Bind::Key(Key::Char('v'))]),
            m_mode: KeyMode::default(),
            m_speed: 1.5,
            m_smooth: true,
            m_invert: false,
            m_repeat: true,
            m_fade: 4.0,
        }
    }
}

// one menu with a page for each way to lay out blocks
struct Showcase {
    m_theme: Theme,
    m_gui: Option<Gui>,
    m_menu: Menu,
    m_options: Options,
    m_list: List,
    m_table: Table,
    m_wipe: bool,
}

impl Showcase {
    fn new(theme: Theme) -> Self {
        let mut menu: Menu = Menu::new("TRELLIS").withMeta("Showcase");
        menu.setRect(Rect::new(
            window::MARGIN,
            window::MARGIN,
            window::WIDTH as f32 - window::MARGIN * 2.0,
            window::HEIGHT as f32 - window::MARGIN * 2.0,
        ));
        menu.setOpen(true);

        let mut list: List = List::new();
        list.m_selection.select(0);

        let (wide, narrow): (f32, f32) = (110.0, 60.0);
        let table: Table = Table::new(vec![
            Column::new("Title", "Name of the song", wide),
            Column::new("Artist", "Who plays it", wide),
            Column::new("Plays", "Times played", narrow),
        ]);
        Self {
            m_theme: theme,
            m_gui: None,
            m_menu: menu,
            m_options: Options::default(),
            m_list: list,
            m_table: table,
            m_wipe: false,
        }
    }

    fn draw(&mut self, ui: &mut Ui<'_>) {
        let Self { m_menu: menu, m_options: options, m_list: list, m_table: table, m_wipe: wipe, .. } = self;
        menu.show(ui, &TABS, |ui, view| match (view.tab(), view.sub()) {
            (0, 0) => general(ui, view, options, wipe),
            (0, _) => controls(ui, view, options),
            (1, _) => library(ui, view, options, list),
            _ => stats(ui, view, table),
        });

        if std::mem::take(&mut self.m_wipe) {
            self.m_menu.confirm(WIPE, "Clear the cache?");

            ui.repaint();
        }

        if self.m_menu.confirmed(WIPE) {
            self.m_options = Options::default();
        }
    }
}

impl App for Showcase {
    fn start(&mut self, commands: &mut Commands) {
        commands.open(WindowSpec {
            m_title: "Trellis showcase".to_string(),
            m_width: window::WIDTH,
            m_height: window::HEIGHT,
            ..WindowSpec::default()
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

        gui.frame(window, frame, |ui| self.draw(ui));

        self.m_gui = Some(gui);
    }
}

// blocks packed into columns that fit
fn general(ui: &mut Ui<'_>, view: &mut MenuView<'_>, options: &mut Options, wipe: &mut bool) {
    view.page(ui, &[Block::Interface, Block::Sound, Block::Overlay, Block::Storage], |ui, block| match block {
        Block::Interface => {
            ui.header("Interface");
            ui.sliderRow("Scale", &mut options.m_scale, 0.5..=2.0, Unit::Factor);
            ui.sliderRow("Opacity", &mut options.m_opacity, 0.0..=100.0, Unit::Percent);
            ui.field("Quality", |ui| ui.dropdown(&mut options.m_quality, &QUALITIES).changed());
            ui.toggle(&mut options.m_motion, "Animations");
            ui.toggle(&mut options.m_sync, "Sync to display");
        }

        Block::Sound => {
            ui.header("Sound");
            ui.toggle(&mut options.m_muted, "Mute in background");
            ui.sliderRow("Music", &mut options.m_volume, 0.0..=100.0, Unit::Percent);
            ui.sliderRow("Effects", &mut options.m_effects, 0.0..=100.0, Unit::Percent);
        }

        Block::Overlay => {
            ui.header("Overlay");
            ui.toggleWith(&mut options.m_overlay, "Show overlay", |ui| {
                ui.tint(&mut options.m_tint);
            });
            ui.multiSelect("Items", &mut options.m_shown, &Choices::new(&OVERLAYS));
            ui.field("Corner", |ui| ui.dropdown(&mut options.m_corner, &CORNERS).changed());
        }

        _ => {
            ui.header("Storage");
            ui.infoRow("Cache", "184 MB");
            ui.progress(Some(0.36));
            ui.applyRow("Profile", &mut options.m_profile);

            *wipe |= ui.button("Clear cache").danger().clicked();
        }
    });
}

fn controls(ui: &mut Ui<'_>, view: &mut MenuView<'_>, options: &mut Options) {
    view.page(ui, &[Block::Movement, Block::Pointer], |ui, block| match block {
        Block::Movement => {
            ui.header("Keys");
            ui.keybind("Open menu", &mut options.m_open);
            ui.keybind("Search", &mut options.m_search);
            ui.keybind("Next song", &mut options.m_skip);
            ui.toggleKey(&mut options.m_hold, "Push to talk", &mut options.m_talk, &mut options.m_mode);
        }

        _ => {
            ui.header("Pointer");
            ui.sliderRow("Speed", &mut options.m_speed, 0.0..=4.0, Unit::Factor);
            ui.toggle(&mut options.m_smooth, "Smooth scrolling");
            ui.toggle(&mut options.m_invert, "Invert wheel");
        }
    });
}

// list beside details in pinned columns
fn library(ui: &mut Ui<'_>, view: &mut MenuView<'_>, options: &mut Options, list: &mut List) {
    let song: &Song = &SONGS[list.m_selection.first().unwrap_or(0)];
    view.columns(ui, &[&[Block::Songs], &[Block::Details, Block::Playback]], |ui, block| match block {
        Block::Songs => {
            let height: f32 = 450.0;

            ui.header("Songs");
            ui.size(Size::Fixed(height)).list(list, SONGS.len(), |index| SONGS[index].m_title.to_string());
        }

        Block::Details => {
            let tags: [Tag; 2] = [Tag::new("Saved", ui.color(Slot::Positive)), Tag::new("New", ui.color(Slot::Accent))];

            ui.header("Details");
            ui.text(song.m_title, TextStyle::Heading, Slot::Text);
            ui.tagRow(&tags, Align::Start);
            ui.infoRow("Artist", song.m_artist);
            ui.infoRow("Length", song.m_length);
            ui.infoRow("Plays", &song.m_plays.to_string());

            ui.divider();

            ui.muted(TOPICS);
        }

        _ => {
            ui.header("Playback");
            ui.toggle(&mut options.m_repeat, "Repeat");
            ui.sliderRow("Crossfade", &mut options.m_fade, 0.0..=12.0, Unit::Custom("s"));
            ui.buttonRow(&[Action::new("Play").withTone(Tone::Primary), Action::new("Queue")]);
        }
    });
}

// charts above table and progress
fn stats(ui: &mut Ui<'_>, view: &mut MenuView<'_>, table: &mut Table) {
    let chart: f32 = 120.0;
    view.columns(ui, &[&[Block::Week], &[Block::Seasons, Block::Sources]], |ui, block| match block {
        Block::Week => {
            let songs: [f64; 7] = [18.0, 24.0, 21.0, 33.0, 29.0, 46.0, 41.0];
            let radio: [f64; 7] = [12.0, 10.0, 15.0, 13.0, 19.0, 22.0, 17.0];
            let height: f32 = 190.0;

            ui.header("This week");
            ui.plot(&[("Songs", &songs), ("Radio", &radio)], Scale::Shared, height);
        }

        Block::Seasons => {
            ui.header("Seasons");
            ui.bars(&[("Spring", 42.0), ("Summer", 78.0), ("Fall", 61.0), ("Winter", 35.0)], chart);
        }

        _ => {
            let strip: f32 = 20.0;

            ui.header("Sources");
            ui.shares(&[("Library", 6.0), ("Radio", 3.0), ("Shared", 1.0)], strip);
        }
    });
    view.columns(ui, &[&[Block::Top], &[Block::Goals]], |ui, block| {
        if matches!(block, Block::Goals) {
            ui.header("Goals");
            for goal in &GOALS {
                ui.infoRow(goal.m_label, goal.m_count);
                ui.progress(Some(goal.m_share));
            }
            return;
        }

        ui.header("Most played");
        ui.size(Size::Fixed(chart)).table(table, SONGS.len(), |ui, cell| song(ui, cell));
    });
}

fn song(ui: &mut Ui<'_>, cell: Cell) -> bool {
    let song: &Song = &SONGS[cell.m_row];
    match cell.m_column {
        0 => ui.label(song.m_title),
        1 => ui.label(song.m_artist),
        _ => ui.label(&song.m_plays.to_string()),
    };
    false
}

// takes flag and value out of the words
fn taken(words: &mut Vec<String>, flag: &str) -> Result<Option<String>, GuiError> {
    let Some(index) = words.iter().position(|word| word == flag) else {
        return Ok(None);
    };

    words.remove(index);
    if index == words.len() {
        return Err(GuiError::Script(format!("{flag} takes a value")));
    }

    Ok(Some(words.remove(index)))
}

// showcase <steps> [--scale <n>] --out <png> draw offscreen
fn main() -> Result<(), GuiError> {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let mut showcase: Showcase = Showcase::new(Theme::default());
    let scale: f32 = match taken(&mut words, flags::SCALE)? {
        Some(text) => text.parse().map_err(|_| GuiError::Script(format!("--scale takes a number, got {text}")))?,
        None => 1.0,
    };
    let Some(out) = taken(&mut words, flags::OUT)? else {
        return host::run(showcase);
    };

    let shot: Shot = Shot::new(window::WIDTH, window::HEIGHT).withScale(scale);
    let capture: Capture = headless::run(&mut showcase, shot, &Script::parse(&words)?)?;
    capture.savePng(&PathBuf::from(out))
}
