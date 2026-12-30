use std::cell::RefCell;
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_gui::host::{App, Commands, Frame, WindowKey, WindowSpec};
use trellis_gui::{
    Align, Cell, CheckMark, Column, Dock, FilePicker, Fit, FontSet, Gui, GuiError, HeaderShape, Home, Key, Level, List,
    PickMode, Preset, Rainbow, Response, RowAction, Scale, Scroll, Shortcut, Size, Slot, Sort, Space, Stack, Status,
    Tab, TabBar, TabMark, Table, TextStyle, Theme, ThumbShape, Tree, Ui, View,
};
use trellis_render::{Gpu, PixelCanvas, Sprite, TextureId};

#[path = "more.rs"]
mod more;
#[path = "motion.rs"]
mod motion;
#[path = "rows.rs"]
mod rows;

const THEME_FILE: &str = "gallery-theme.toml";
const LAYOUT_FILE: &str = "gallery-layout.toml";
const LEVELS: [&str; 3] = ["Low", "Medium", "High"];
const COLOURS: [&str; 14] = [
    "Amber", "Azure", "Beige", "Black", "Blue", "Bronze", "Coral", "Cyan", "Gold", "Green", "Grey", "Indigo", "Ivory",
    "Jade",
];
const TALLY: &str = "<b>12</b> <color=#9A9A9A>entries</color>  <size=10>small print</size>";
const TABS: [&str; 3] = ["Overview", "Details", "Notes"];

mod colors {
    use trellis_core::math::Color;

    pub const LIGHT: Color = Color::hex(0xD0D0D0);
    pub const BLUE: Color = Color::hex(0x5A9EF2);
}

// sizes of the gallery's own window and sample data, in logical pixels or counts
mod layout {
    pub const WINDOW_WIDTH: u32 = 1180;
    pub const WINDOW_HEIGHT: u32 = 780;
    pub const SCROLL_ROWS: usize = 10000;
    pub const TABLE_ROWS: usize = 10000;
    pub const VIEW_HEIGHT: f32 = 240.0;
    pub const PAGE_WIDTH: f32 = 720.0;
    pub const NAME_WIDTH: f32 = 220.0;
    pub const NUMBER_WIDTH: f32 = 120.0;
    pub const CHECKER: u32 = 16;
    pub const IMAGE_SIZE: f32 = 96.0;
    pub const PRICE_STEP: f32 = 0.25;
    pub const COUNT_SPREAD: usize = 97;
    pub const COUNT_LIMIT: usize = 100;
    pub const PRICE_STEPS: usize = 40;
    pub const CHECK_SIZE: u32 = 4;
    pub const FONT_LIMIT: f32 = 40.0;
    pub const SPACE_LIMIT: f32 = 64.0;
    pub const ROUNDING_LIMIT: f32 = 16.0;
    pub const MOTION_LIMIT: f32 = 10.0;
    pub const PROGRESS_SECONDS: f64 = 4.0;
    pub const PAGES_WIDTH: f32 = 240.0;
    pub const INSPECTOR_WIDTH: f32 = 300.0;
    pub const CONSOLE_HEIGHT: f32 = 180.0;
    pub const CONSOLE_LINES: usize = 200;
}

// the views the gallery docks, by id
mod views {
    pub const PAGES: &str = "pages";
    pub const WIDGETS: &str = "widgets";
    pub const WELCOME: &str = "welcome";
    pub const INSPECTOR: &str = "inspector";
    pub const CONSOLE: &str = "console";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Page {
    Input,
    Rows,
    Containers,
    Data,
    Menus,
    Display,
    Files,
    Theme,
    More,
    Motion,
}

const CHECKS: [(CheckMark, &str); 3] =
    [(CheckMark::Fill, "Fill"), (CheckMark::Tick, "Tick"), (CheckMark::Switch, "Switch")];
const TAB_MARKS: [(TabMark, &str); 3] =
    [(TabMark::Under, "Under"), (TabMark::Over, "Over"), (TabMark::Hidden, "Hidden")];
const HEADERS: [(HeaderShape, &str); 4] = [
    (HeaderShape::Band, "Band"),
    (HeaderShape::Rule, "Rule"),
    (HeaderShape::Tactical, "Tactical"),
    (HeaderShape::Plain, "Plain"),
];
const THUMBS: [(ThumbShape, &str); 2] = [(ThumbShape::Round, "Round"), (ThumbShape::Square, "Square")];

// one sidebar entry and the page it opens
struct PageRow {
    m_page: Page,
    m_label: &'static str,
    m_tip: &'static str,
    m_style: bool,
}

const PAGES: [PageRow; 10] = [
    PageRow { m_page: Page::Input, m_label: "Input", m_tip: "Text, numbers, sliders and choices", m_style: false },
    PageRow { m_page: Page::Rows, m_label: "Rows", m_tip: "Labelled rows and inline controls", m_style: false },
    PageRow {
        m_page: Page::Containers,
        m_label: "Containers",
        m_tip: "Sections, panels, tabs, windows and scroll areas",
        m_style: false,
    },
    PageRow { m_page: Page::Data, m_label: "Data", m_tip: "Lists, tables and trees", m_style: false },
    PageRow { m_page: Page::Menus, m_label: "Menus", m_tip: "Context menus, dialogs and toasts", m_style: false },
    PageRow {
        m_page: Page::Display,
        m_label: "Display",
        m_tip: "Badges, progress, images and colours",
        m_style: false,
    },
    PageRow { m_page: Page::More, m_label: "More", m_tip: "Boards, marked lists and notes", m_style: false },
    PageRow { m_page: Page::Files, m_label: "Files", m_tip: "The file picker", m_style: false },
    PageRow { m_page: Page::Theme, m_label: "Theme", m_tip: "Edit the live theme and save it", m_style: true },
    PageRow {
        m_page: Page::Motion,
        m_label: "Motion",
        m_tip: "Every motion with the animation, reduced motion and speed preferences",
        m_style: true,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Density {
    Compact,
    Normal,
    Roomy,
}

// one table row of sample data
#[derive(Clone, Debug)]
struct Record {
    m_name: String,
    m_count: u32,
    m_price: f32,
}

// every value the widget pages edit
struct Demo {
    m_page: Page,
    m_name: String,
    m_password: String,
    m_notes: String,
    m_count: i32,
    m_speed: f32,
    m_volume: f64,
    m_days: u32,
    m_level: usize,
    m_colour: usize,
    m_live: bool,
    m_snap: bool,
    m_density: Density,
    m_tabs: TabBar,
    m_floating: bool,
    m_names: Vec<String>,
    m_list: List,
    m_records: Vec<Record>,
    m_table: Table,
    m_order: Vec<usize>,
    m_sorted: Option<Sort>,
    m_tree: Tree,
    m_renaming: Option<usize>,
    m_rename: String,
    m_dialog: bool,
    m_tint: Color,
    m_rainbow: Rainbow,
    m_sprite: Option<Sprite>,
    m_browser: FilePicker,
    m_saving: Option<FilePicker>,
    m_themePath: PathBuf,
    m_layoutPath: PathBuf,
    m_log: Vec<String>,
    m_motion: motion::MotionDemo,
    m_rows: rows::RowsDemo,
    m_more: more::MoreDemo,
    m_spot: [f32; 3],
    m_low: i32,
    m_high: i32,
    m_mode: usize,
    m_basket: Vec<String>,
    // window showing the pages
    m_host: Option<WindowKey>,
    m_refused: Option<String>,
}

// the widget gallery in a dock, one interface per system window sharing one font atlas
pub struct Gallery {
    m_theme: Theme,
    m_fonts: Option<Rc<RefCell<FontSet>>>,
    m_guis: Vec<(WindowKey, Gui)>,
    m_demo: Demo,
    m_dock: Dock,
}

impl Gallery {
    pub fn new(theme: Theme) -> Self {
        let demo: Demo = Demo::new();
        let mut dock: Dock = Dock::new("gallery", dockViews());
        loadLayout(&mut dock, &demo.m_layoutPath);
        Self { m_theme: theme, m_fonts: None, m_guis: Vec::new(), m_demo: demo, m_dock: dock }
    }
}

// the saved arrangement when there is one, a missing file keeps the default quietly
fn loadLayout(dock: &mut Dock, path: &Path) {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            if let Err(error) = dock.load(&text) {
                tracing::warn!(%error, path = %path.display(), "gallery layout ignored");
            }
        }

        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(%error, path = %path.display(), "gallery layout unreadable"),
    }
}

// the window's interface, made on its first frame with the shared fonts and the first window's theme
fn windowGui<'a>(
    guis: &'a mut Vec<(WindowKey, Gui)>,
    fonts: Option<&Rc<RefCell<FontSet>>>,
    window: WindowKey,
    theme: Theme,
) -> Option<&'a mut Gui> {
    if let Some(index) = guis.iter().position(|(key, _)| *key == window) {
        return Some(&mut guis[index].1);
    }

    let theme: Theme = guis.first().map_or(theme, |(_, gui)| *gui.theme());
    match Gui::withFonts(Rc::clone(fonts?), theme) {
        Ok(gui) => guis.push((window, gui)),
        Err(error) => {
            tracing::error!(%error, "window interface failed");
            return None;
        }
    }
    guis.last_mut().map(|(_, gui)| gui)
}

fn dockViews() -> Vec<View> {
    vec![
        View::new(views::PAGES, "Pages").withTip("Every widget page").withHome(Home::Left, layout::PAGES_WIDTH),
        View::new(views::WIDGETS, "Widgets").withTip("The widgets of the chosen page"),
        View::new(views::WELCOME, "Welcome").withTip("What the gallery shows and how the dock works"),
        View::new(views::INSPECTOR, "Inspector")
            .withTip("The values the widget pages edit")
            .withHome(Home::Right, layout::INSPECTOR_WIDTH),
        View::new(views::CONSOLE, "Console")
            .withTip("What happened, newest last")
            .withHome(Home::Bottom, layout::CONSOLE_HEIGHT),
    ]
}

fn here() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|error| {
        tracing::warn!(%error, "no working folder, using the root");
        PathBuf::from(std::path::MAIN_SEPARATOR_STR)
    })
}

fn records() -> Vec<Record> {
    (0..layout::TABLE_ROWS)
        .map(|index| Record {
            m_name: format!("Record {index}"),
            m_count: (index * layout::COUNT_SPREAD % layout::COUNT_LIMIT) as u32,
            m_price: (index % layout::PRICE_STEPS) as f32 * layout::PRICE_STEP,
        })
        .collect()
}

// a two tone checker drawn into a texture for the image page
fn checker(gpu: &mut Gpu) -> Sprite {
    let side: u32 = layout::CHECKER;
    let mut canvas: PixelCanvas = PixelCanvas::new(side, side);
    for y in 0..side {
        for x in 0..side {
            let light: bool = (x / layout::CHECK_SIZE + y / layout::CHECK_SIZE).is_multiple_of(2);
            let color: Color = if light { colors::LIGHT } else { colors::BLUE };
            canvas.set(x as i32, y as i32, color);
        }
    }

    let texture: TextureId = gpu.createTexture(&canvas);
    Sprite { m_texture: texture, m_uv: Rect::new(0.0, 0.0, 1.0, 1.0), m_size: Vec2::splat(side as f32) }
}

// a whole style to start from and the shapes it draws with
fn styles(ui: &mut Ui<'_>, theme: &mut Theme) {
    ui.field("Start from", |ui| {
        ui.row(|ui| {
            for preset in Preset::all() {
                if !ui.button(preset.label()).tip("Replace the whole theme with this style").clicked() {
                    continue;
                }

                match preset.theme() {
                    Ok(fresh) => *theme = fresh,
                    Err(error) => ui.toast(Level::Error, &error.to_string()),
                }
            }
        });
    });

    let shapes: &mut trellis_gui::Style = &mut theme.style;
    shape(ui, "Checks", &mut shapes.check.mark, &CHECKS);
    shape(ui, "Tabs", &mut shapes.tabs.mark, &TAB_MARKS);
    shape(ui, "Headers", &mut shapes.section.header, &HEADERS);
    shape(ui, "Slider thumbs", &mut shapes.slider.thumb, &THUMBS);
}

fn shape<T: Copy + PartialEq>(ui: &mut Ui<'_>, name: &str, value: &mut T, rows: &[(T, &str)]) {
    let names: Vec<&str> = rows.iter().map(|(_, label)| *label).collect();
    let mut picked: usize = rows.iter().position(|(kind, _)| kind == value).unwrap_or_default();
    ui.field(name, |ui| {
        if ui.dropdown(&mut picked, &names).changed() {
            *value = rows[picked].0;
        }
    });
}

fn plain(slot: Slot) -> String { slot.key().replace('_', " ") }

impl Demo {
    fn new() -> Self {
        let columns: Vec<Column> = vec![
            Column::new("Name", "The record's name, double click to rename", layout::NAME_WIDTH),
            Column::new("Count", "How many there are", layout::NUMBER_WIDTH),
            Column::new("Price", "What one costs", layout::NUMBER_WIDTH),
        ];
        let dir: PathBuf = here();
        Self {
            m_page: Page::Input,
            m_name: String::new(),
            m_password: String::new(),
            m_notes: String::new(),
            m_count: 3,
            m_speed: 1.5,
            m_volume: 0.6,
            m_days: 7,
            m_level: 1,
            m_colour: 0,
            m_live: true,
            m_snap: false,
            m_density: Density::Normal,
            m_tabs: TabBar::new(),
            m_floating: false,
            m_names: (1..=12).map(|index| format!("Entry {index}")).collect(),
            m_list: List::new().withMulti().withBar(),
            m_records: records(),
            m_table: Table::new(columns),
            m_order: (0..layout::TABLE_ROWS).collect(),
            m_sorted: None,
            m_tree: Tree::new().withReorder(),
            m_renaming: None,
            m_rename: String::new(),
            m_dialog: false,
            m_tint: colors::BLUE,
            m_rainbow: Rainbow::new(),
            m_sprite: None,
            m_browser: FilePicker::new(PickMode::Open, &dir).withProject(&dir),
            m_saving: None,
            m_themePath: dir.join(THEME_FILE),
            m_layoutPath: dir.join(LAYOUT_FILE),
            m_log: vec!["Gallery started".to_string()],
            m_motion: motion::MotionDemo::new(),
            m_rows: rows::RowsDemo::new(),
            m_more: more::MoreDemo::new(),
            m_spot: [4.0, 2.0, 0.0],
            m_low: 2,
            m_high: 6,
            m_mode: 0,
            m_basket: Vec::new(),
            m_host: None,
            m_refused: None,
        }
    }

    fn draw(&mut self, ui: &mut Ui<'_>, dock: &mut Dock) {
        let window: WindowKey = ui.windowKey();
        if !dock.owns(window) {
            self.menus(ui, dock);
        }

        let empty: Option<Rect> = dock.show(ui, |ui, view| match view {
            views::PAGES => self.nav(ui),
            views::WIDGETS => {
                self.m_host = Some(ui.windowKey());

                self.page(ui);
            }

            views::WELCOME => welcome(ui),
            views::INSPECTOR => self.inspector(ui),
            views::CONSOLE => self.console(ui),
            _ => {}
        });
        if let Some(rect) = empty {
            let (open, _): (bool, Vec2) = ui.inside("empty", rect, |ui| {
                ui.emptyState("Every centre view is closed.", "Open Widgets")
                    .tip("Show the widget pages again")
                    .clicked()
            });
            if open {
                dock.open(views::WIDGETS);
            }
        }

        // dialogs show in the window the pages are in
        let host: Option<WindowKey> = self.m_host.filter(|host| dock.owns(*host));
        if host.map_or(!dock.owns(window), |host| host == window) {
            self.overlays(ui);
        }
    }

    fn log(&mut self, line: &str) {
        if self.m_log.len() >= layout::CONSOLE_LINES {
            self.m_log.remove(0);
        }
        self.m_log.push(line.to_string());
    }

    fn inspector(&mut self, ui: &mut Ui<'_>) {
        ui.form(|ui| {
            ui.field("Name", |ui| {
                ui.label(&self.m_name);
            });
            ui.field("Count", |ui| {
                ui.label(&self.m_count.to_string());
            });
            ui.field("Speed", |ui| {
                ui.label(&format!("{:.2}", self.m_speed));
            });
            ui.field("Days", |ui| {
                ui.label(&self.m_days.to_string());
            });
            ui.field("Live", |ui| {
                ui.label(if self.m_live { "on" } else { "off" });
            });
            ui.field("Entries", |ui| {
                ui.label(&self.m_names.len().to_string());
            });
        });
    }

    fn console(&mut self, ui: &mut Ui<'_>) {
        ui.fill().scrollEnd(|ui| {
            for line in &self.m_log {
                ui.text(line, TextStyle::Mono, Slot::MutedText);
            }
        });
    }

    fn saveLayout(&mut self, ui: &mut Ui<'_>, dock: &Dock) {
        let written: Result<(), String> = dock.save().map_err(|error| error.to_string()).and_then(|text| {
            trellis_core::disk::saveText(&self.m_layoutPath, &text).map_err(|error| error.to_string())
        });
        match written {
            Ok(()) => ui.toast(Level::Success, &format!("Saved {}", self.m_layoutPath.display())),
            Err(error) => ui.toast(Level::Error, &error),
        }
    }

    fn menus(&mut self, ui: &mut Ui<'_>, dock: &mut Dock) {
        if ui.eventsMut().take(Shortcut::command(Key::Char('s'))) {
            self.saveTheme(ui);
        }

        ui.menuBar(|ui| {
            ui.menu("File", |ui| {
                if ui.menuItem("Save theme", "Ctrl+S").tip("Write the live theme to its file").clicked() {
                    self.saveTheme(ui);
                }

                ui.menu("Recent", |ui| {
                    ui.enabled(false).menuItem("Nothing yet", "").tip("Files you open show here");
                });
                ui.enabled(false).menuItem("Export", "").tip("The gallery has nothing to export");
            });

            ui.menu("View", |ui| {
                dock.menu(ui);
                if ui.menuItem("Save layout", "").tip("Keep this arrangement for the next run").clicked() {
                    self.saveLayout(ui, dock);
                }
                ui.separator();
                ui.menuCheck(&mut self.m_floating, "Floating window", "").tip("Show the floating window");
                for row in &PAGES {
                    if ui.menuItem(row.m_label, "").tip(row.m_tip).clicked() {
                        self.m_page = row.m_page;
                    }
                }
            });
        });
    }

    fn nav(&mut self, ui: &mut Ui<'_>) {
        let count: String = self.m_names.len().to_string();
        ui.sidebar(|ui| {
            ui.navHeader("Widgets");
            for row in PAGES.iter().filter(|row| !row.m_style) {
                let badge: &str = if row.m_page == Page::Data { &count } else { "" };
                if ui.navItem(row.m_label, self.m_page == row.m_page, None, badge).tip(row.m_tip).clicked() {
                    self.m_page = row.m_page;

                    self.log(&format!("Opened the {} page", row.m_label));
                }
            }

            ui.navHeader("Style");
            for row in PAGES.iter().filter(|row| row.m_style) {
                if ui.navItem(row.m_label, self.m_page == row.m_page, None, "").tip(row.m_tip).clicked() {
                    self.m_page = row.m_page;
                }
            }
        });
    }

    fn page(&mut self, ui: &mut Ui<'_>) {
        // a scroll place of its own for every page
        ui.id(self.m_page, |ui| {
            ui.fill().scroll(Scroll::Vertical, |ui| {
                let width: f32 = ui.available().w.min(layout::PAGE_WIDTH);
                let line: Stack = Stack::horizontal().withAlign(Align::Start);
                ui.stack(line, |ui| ui.size(Size::Fixed(width)).vertical(|ui| self.pageBody(ui)));
            });
        });
    }

    fn pageBody(&mut self, ui: &mut Ui<'_>) {
        let stack: Stack = Stack::vertical().withPadding(Space::Lg).withGap(Space::Md);
        ui.stack(stack, |ui| match self.m_page {
            Page::Input => self.inputs(ui),
            Page::Containers => self.containers(ui),
            Page::Data => self.data(ui),
            Page::Menus => self.overlayPage(ui),
            Page::Display => self.display(ui),
            Page::Files => self.files(ui),
            Page::Theme => self.theme(ui),
            Page::Motion => self.m_motion.draw(ui),
            Page::Rows => self.m_rows.draw(ui),
            Page::More => self.m_more.draw(ui),
        });
    }

    fn inputs(&mut self, ui: &mut Ui<'_>) {
        ui.heading("Input");
        ui.form(|ui| {
            ui.field("Name", |ui| {
                ui.input(&mut self.m_name, "Type a name").tip("One line of text, enter submits");
            });
            ui.field("Password", |ui| {
                ui.secret(&mut self.m_password, "Type a password").tip("One masked line, copy and cut are off");
            });
            ui.field("Notes", |ui| {
                ui.textArea(&mut self.m_notes, 4).tip("Several lines of text, enter starts a new line");
            });
            ui.field("Count", |ui| {
                ui.number(&mut self.m_count, 0..=99, 1).tip("Drag sideways to scrub, click to type, arrows step");
            });
            ui.field("Speed", |ui| {
                ui.number(&mut self.m_speed, 0.0..=10.0, 0.25).tip("A decimal that moves in quarter steps");
            });
            ui.field("Volume", |ui| {
                ui.slider(&mut self.m_volume, 0.0..=1.0, 0.05).tip("Drag or click to set, double click to type");
            });
            ui.field("Days", |ui| {
                ui.slider(&mut self.m_days, 1..=28, 1).tip("A whole number on a track");
            });
            ui.field("Level", |ui| {
                ui.dropdown(&mut self.m_level, &LEVELS).tip("One choice from a short set");
            });
            ui.field("Colour", |ui| {
                ui.dropdown(&mut self.m_colour, &COLOURS).tip("Long sets get a search field");
            });
            ui.field("Options", |ui| {
                ui.toggle(&mut self.m_live, "Live preview").tip("A switch for on and off settings");
                ui.checkbox(&mut self.m_snap, "Snap to grid").tip("A box for settings in a list of options");
            });
            ui.field("Density", |ui| {
                ui.row(|ui| {
                    ui.radio(&mut self.m_density, Density::Compact, "Compact").tip("Tighter rows");
                    ui.radio(&mut self.m_density, Density::Normal, "Normal").tip("The default rows");
                    ui.radio(&mut self.m_density, Density::Roomy, "Roomy").tip("More room between rows");
                });
            });
        });

        ui.row(|ui| {
            ui.enabled(false).button("Disabled").tip("A disabled button still says why on hover");
            ui.disabled(true, |ui| {
                ui.button("Disabled scope").tip("Everything in a disabled scope ignores input this frame");
            });
            ui.button("Primary").primary().tip("The main action of a page");
            ui.button("Danger").danger().tip("An action that removes something");
        });
    }

    fn containers(&mut self, ui: &mut Ui<'_>) {
        ui.heading("Containers");
        ui.section("Open by default", true, |ui| {
            ui.label("A section keeps its open state by id.");
        })
        .tip("Click the header to open or shut it");
        ui.section("Shut by default", false, |ui| {
            ui.label("Advanced fields go in sections that start shut.");
        })
        .tip("Click the header to open or shut it");
        ui.panel(|ui| {
            ui.label("A panel groups related fields on the panel colour.");
        })
        .tip("A box in the panel colour");

        let tabs: Vec<Tab<'_>> = TABS
            .iter()
            .enumerate()
            .map(|(index, label)| Tab::new(label, "Switch to this tab").withDirty(index == 1).withClose())
            .collect();
        ui.tabs(&mut self.m_tabs, &tabs).tip("Tabs with a dirty dot and a close cross");
        if let Some(closed) = self.m_tabs.closed() {
            ui.toast(Level::Info, &format!("Asked to close {}", TABS[closed]));
        }
        ui.label(&format!("Showing the {} tab", TABS[self.m_tabs.m_selected.min(TABS.len() - 1)]));

        ui.row(|ui| {
            if ui.button("Open floating window").tip("A window you can move and resize").clicked() {
                self.m_floating = true;
            }
        });

        ui.label("A virtual list of ten thousand rows");

        let row: f32 = ui.theme().sizes.row;
        ui.size(Size::Fixed(layout::VIEW_HEIGHT))
            .scrollRows(layout::SCROLL_ROWS, row, |ui, index| {
                ui.label(&format!("Row {index}"));
            })
            .tip("Only the rows in view are built");
    }

    fn data(&mut self, ui: &mut Ui<'_>) {
        ui.heading("List");

        let names: &[String] = &self.m_names;
        ui.size(Size::Fixed(layout::VIEW_HEIGHT))
            .list(&mut self.m_list, names.len(), |index| names[index].clone())
            .tip("Ctrl and shift pick many, type to find, right click for actions")
            .contextMenu(|ui| ui.rowActions(&mut self.m_list));
        self.rowActions(ui);

        ui.heading("Table");

        if self.m_sorted != self.m_table.m_sort {
            let records: &[Record] = &self.m_records;
            self.m_order =
                self.m_table.order(records.len(), |column, left, right| compare(records, column, left, right));
            self.m_sorted = self.m_table.m_sort;
        }

        let order: &[usize] = &self.m_order;
        let records: &mut Vec<Record> = &mut self.m_records;
        ui.size(Size::Fixed(layout::VIEW_HEIGHT))
            .table(&mut self.m_table, order.len(), |ui, cell| tableCell(ui, cell, &mut records[order[cell.m_row]]))
            .tip("Drag a header edge to resize, click a header to sort, double click a name to rename");

        ui.heading("Tree");
        ui.tree(&mut self.m_tree, |ui, tree| {
            ui.treeNode(tree, 1, "Scenes", |ui, tree| {
                ui.treeNode(tree, 2, "Outdoor", |ui, tree| {
                    ui.treeLeaf(tree, 3, "Meadow");
                    ui.treeLeaf(tree, 4, "Shore");
                });
                ui.treeLeaf(tree, 5, "Cellar");
            })
            .tip("Click the arrow or double click to open");

            ui.treeLeaf(tree, 6, "Notes");
        })
        .tip("Drag a node before, after or into another");

        for moved in self.m_tree.drops() {
            ui.toast(Level::Info, &format!("Move {} {:?} {}", moved.m_from, moved.m_place, moved.m_to));
        }
    }

    // carries out what the row bar, keys or context menu asked of the list
    fn rowActions(&mut self, ui: &mut Ui<'_>) {
        for action in self.m_list.actions() {
            match action {
                RowAction::Add => {
                    self.m_names.push(format!("Entry {}", self.m_names.len() + 1));

                    self.m_list.reveal(self.m_names.len() - 1);
                }

                RowAction::Copy(rows) => {
                    let copies: Vec<String> = rows.iter().map(|row| format!("{} copy", self.m_names[*row])).collect();
                    self.m_names.extend(copies);
                }

                RowAction::Rename(row) => {
                    self.m_rename = self.m_names[row].clone();
                    self.m_renaming = Some(row);
                }

                RowAction::Remove(rows) => {
                    for row in rows.iter().rev() {
                        self.m_names.remove(*row);
                    }
                    self.m_list.m_selection.clear();

                    ui.toast(Level::Warning, &format!("Removed {} rows", rows.len()));
                }
            }
        }
    }

    fn overlayPage(&mut self, ui: &mut Ui<'_>) {
        ui.heading("Menus and overlays");
        ui.row(|ui| {
            ui.button("Right click me").tip("Opens a context menu on right click").contextMenu(|ui| {
                ui.menuItem("Copy", "Ctrl+C").tip("Copy this item");
                ui.menuItem("Paste", "Ctrl+V").tip("Paste over this item");
                ui.menu("More", |ui| {
                    ui.menuCheck(&mut self.m_snap, "Snap to grid", "").tip("Flip the snap setting");
                    ui.enabled(false).menuItem("Delete", "Del").tip("Nothing here can be deleted");
                });
            });

            if ui.button("Open dialog").tip("A modal dialog that blocks the page").clicked() {
                self.m_dialog = true;
            }
        });

        ui.row(|ui| {
            let levels: [(Level, &str); 4] = [
                (Level::Info, "Info"),
                (Level::Success, "Success"),
                (Level::Warning, "Warning"),
                (Level::Error, "Error"),
            ];
            for (level, label) in levels {
                if ui.button(label).tip("Show a toast, repeats count up").clicked() {
                    ui.toast(level, &format!("{label} toast"));
                }
            }
        });
    }

    // the value editors, text pieces, charts and drag and drop added for the editor suite
    fn extras(&mut self, ui: &mut Ui<'_>) {
        ui.form(|ui| {
            ui.fieldTip("Spot", "Three numbers edited as one value", |ui| {
                ui.vector(&mut self.m_spot, &["X", "Y", "Z"], -100.0..=100.0, 0.5);
            });
            ui.fieldTip("Spawns", "A low and high that stay in order", |ui| {
                ui.range(&mut self.m_low, &mut self.m_high, 0..=20, 1);
            });
            ui.fieldTip("Mode", "A few choices side by side", |ui| {
                ui.segmented(&mut self.m_mode, &["Paint", "Erase", "Fill"]).tip("Left and right change it too");
            });
        });

        ui.card("Notes", |ui| {
            ui.bullet("A bullet wraps under its own text when the line runs out of room.");
            ui.bullet("Links act on a click.");
            if ui.link("Open the Data page").tip("Jumps to another page").clicked() {
                self.m_page = Page::Data;
            }
        });

        let weeks: [f64; 8] = [3.0, 5.0, 4.0, 8.0, 6.0, 9.0, 7.0, 11.0];
        let costs: [f64; 8] = [2.0, 2.5, 3.0, 2.0, 4.0, 3.5, 5.0, 4.5];
        let height: f32 = 120.0;
        ui.plot(&[("Sales", &weeks), ("Costs", &costs)], Scale::Shared, height).tip("Hover for each line's value");
        ui.bars(&[("Spring", 4.0), ("Summer", 9.0), ("Fall", 6.0), ("Winter", 2.0)], height);

        let strip: f32 = 20.0;
        ui.shares(&[("Common", 6.0), ("Rare", 3.0), ("Gem", 1.0)], strip);

        ui.rule("Drag and drop");
        ui.row(|ui| {
            for name in ["Seeds", "Ore", "Fish"] {
                ui.button(name).carry(name.to_string(), name).tip("Drag onto the basket");
            }
        });
        let basket: String = format!("Basket: {}", self.m_basket.join(", "));
        let mut target: Response<'_, '_> = ui.button(&basket);
        if let Some(name) = target.dropped::<String>() {
            self.m_basket.push(name);
        }
        target.tipWith(|ui| {
            ui.label("Drop goods here");
            ui.muted("Anything carried as text lands in the basket");
        });
    }

    fn display(&mut self, ui: &mut Ui<'_>) {
        ui.heading("Display");

        self.extras(ui);

        ui.rule("Status");
        ui.row(|ui| {
            let badges: [(Status, &str); 5] = [
                (Status::Neutral, "Idle"),
                (Status::Running, "Running"),
                (Status::Ok, "Saved"),
                (Status::Warning, "2 warnings"),
                (Status::Error, "1 fault"),
            ];
            for (status, text) in badges {
                ui.badge(text, status).tip("A status badge");
            }
        });

        ui.rich(TALLY, TextStyle::Body, Slot::Text).tip("Runs of bold, sized and coloured text");

        let share: f32 = ((ui.time() / layout::PROGRESS_SECONDS).fract()) as f32;
        ui.progress(Some(share)).tip("Progress of known length");
        ui.progress(None).tip("Work of unknown length");
        ui.repaint();

        if let Some(sprite) = self.m_sprite {
            ui.row(|ui| {
                let size: Vec2 = Vec2::splat(layout::IMAGE_SIZE);
                let fits: [(Fit, &str); 4] = [
                    (Fit::Contain, "Contain keeps the whole picture"),
                    (Fit::Cover, "Cover fills the box and cuts the rest"),
                    (Fit::Stretch, "Stretch fills the box and bends the shape"),
                    (Fit::Pixel, "Pixel scales by whole steps for pixel art"),
                ];
                for (fit, tip) in fits {
                    ui.image(sprite, size, fit).tip(tip);
                }
            });
        }

        ui.labelWith("Tint", |ui| {
            ui.colorPickerRainbow(&mut self.m_tint, &mut self.m_rainbow).tip("Click to pick a colour");
        });
        ui.group(|ui| {
            if ui
                .emptyState("Nothing here yet, add the first entry to begin.", "Add entry")
                .tip("Starts the empty area")
                .clicked()
            {
                ui.toast(Level::Success, "Added an entry");
            }
        });
    }

    fn files(&mut self, ui: &mut Ui<'_>) {
        ui.heading("File picker");
        if ui.filePicker(&mut self.m_browser).clicked()
            && let Some(path) = self.m_browser.chosen()
        {
            ui.toast(Level::Success, &format!("Picked {}", path.display()));
        }
    }

    fn theme(&mut self, ui: &mut Ui<'_>) {
        ui.heading("Theme");
        ui.muted("Every change applies at once. Save writes the theme file.");

        let mut theme: Theme = *ui.theme();
        ui.row(|ui| {
            if ui.button("Save").primary().tip(&format!("Write {}", self.m_themePath.display())).clicked() {
                self.saveTheme(ui);
            }

            if ui.button("Save as").tip("Pick where to write the theme").clicked() {
                let dir: &Path = self.m_themePath.parent().unwrap_or(Path::new("."));
                self.m_saving = Some(FilePicker::new(PickMode::Save, dir).withFilter(&["toml"]));
            }

            if ui.button("Reset").danger().tip("Go back to the default theme").clicked() {
                theme = Theme::default();
            }
        });

        ui.section("Style", true, |ui| {
            ui.form(|ui| styles(ui, &mut theme));
        });

        ui.section("Palette", true, |ui| {
            ui.form(|ui| {
                for slot in Slot::all().filter(|slot| !slot.derived()) {
                    ui.labelWith(&plain(slot), |ui| {
                        let mut color: Color = theme.palette.get(slot);
                        if ui.colorPicker(&mut color).tip("Pick this slot's colour").changed() {
                            theme.palette.set(slot, color);
                        }
                    });
                }
            });
        });

        ui.section("Spacing", false, |ui| {
            ui.form(|ui| {
                let steps: [(&str, &mut f32); 7] = [
                    ("xs", &mut theme.spacing.xs),
                    ("snug", &mut theme.spacing.snug),
                    ("sm", &mut theme.spacing.sm),
                    ("md", &mut theme.spacing.md),
                    ("lg", &mut theme.spacing.lg),
                    ("xl", &mut theme.spacing.xl),
                    ("xxl", &mut theme.spacing.xxl),
                ];
                for (name, value) in steps {
                    ui.field(name, |ui| {
                        ui.slider(value, 0.0..=layout::SPACE_LIMIT, 1.0)
                            .tip("Each step must be at least the one before");
                    });
                }
            });
        });

        ui.section("Fonts and corners", false, |ui| {
            ui.form(|ui| {
                let fonts: [(&str, &mut f32); 6] = [
                    ("Body", &mut theme.fonts.body),
                    ("Compact", &mut theme.fonts.compact),
                    ("Small", &mut theme.fonts.small),
                    ("Popup", &mut theme.fonts.popup),
                    ("Heading", &mut theme.fonts.heading),
                    ("Mono", &mut theme.fonts.mono),
                ];
                for (name, value) in fonts {
                    ui.field(name, |ui| {
                        ui.slider(value, 6.0..=layout::FONT_LIMIT, 1.0).tip("Text size in points");
                    });
                }

                let corners: [(&str, &mut f32); 3] = [
                    ("Widgets", &mut theme.rounding.widget),
                    ("Panels", &mut theme.rounding.panel),
                    ("Popups", &mut theme.rounding.popup),
                ];
                for (name, value) in corners {
                    ui.field(name, |ui| {
                        ui.slider(value, 0.0..=layout::ROUNDING_LIMIT, 1.0)
                            .tip("Corner radius, zero keeps corners square");
                    });
                }

                ui.field("Toast seconds", |ui| {
                    ui.slider(&mut theme.motion.toast, 1.0..=layout::MOTION_LIMIT, 0.5).tip("How long a toast stays");
                });
            });
        });

        if theme == *ui.theme() {
            return;
        }

        // a held slider asks for the same refused value every frame
        let refused: Option<String> = ui.setTheme(theme).err().map(|error| error.to_string());
        if let Some(error) = refused.as_ref().filter(|_| refused != self.m_refused) {
            ui.toast(Level::Error, error);
        }
        self.m_refused = refused;
    }

    fn saveTheme(&mut self, ui: &mut Ui<'_>) {
        let theme: Theme = *ui.theme();
        match theme.save(&self.m_themePath) {
            Ok(()) => ui.toast(Level::Success, &format!("Saved {}", self.m_themePath.display())),
            Err(error) => ui.toast(Level::Error, &error.to_string()),
        }
    }

    fn overlays(&mut self, ui: &mut Ui<'_>) {
        ui.window("Floating window", &mut self.m_floating, |ui| {
            ui.label("Drag the title band to move it and any side to resize it.");
            ui.badge("Moveable", Status::Ok).tip("Windows stay inside the screen");
        });

        let mut open: bool = self.m_dialog;
        let confirmed: bool = ui
            .modal("Confirm", &mut open, "Apply", |ui| {
                ui.label("Apply the changes to every entry?");
                ui.checkbox(&mut self.m_snap, "Snap to grid").tip("Also snap while applying");
            })
            .clicked();
        if confirmed {
            ui.toast(Level::Success, "Applied");

            open = false;
        }
        self.m_dialog = open;

        let mut renaming: bool = self.m_renaming.is_some();
        let renamed: bool = ui
            .modal("Rename", &mut renaming, "Rename", |ui| {
                ui.field("Name", |ui| {
                    ui.input(&mut self.m_rename, "New name").tip("The new name for the entry");
                });
            })
            .clicked();
        let row: Option<usize> = self.m_renaming.filter(|row| *row < self.m_names.len());
        if let Some(row) = row.filter(|_| renamed && !self.m_rename.trim().is_empty()) {
            self.m_names[row] = self.m_rename.trim().to_string();
            renaming = false;
        }
        self.m_renaming = if renaming { row } else { None };

        let mut saving: bool = self.m_saving.is_some();
        let Some(picker) = self.m_saving.as_mut() else {
            return;
        };

        ui.window("Save theme as", &mut saving, |ui| {
            ui.filePicker(picker);
        });
        let path: Option<PathBuf> = picker.chosen().map(Path::to_path_buf);
        let done: bool = !saving || picker.cancelled() || path.is_some();
        if let Some(path) = path {
            self.m_themePath = path;

            self.saveTheme(ui);
        }

        if done {
            self.m_saving = None;
        }
    }
}

// orders two records by one column for the table sort
fn compare(records: &[Record], column: usize, left: usize, right: usize) -> Ordering {
    let (a, b): (&Record, &Record) = (&records[left], &records[right]);
    match column {
        0 => a.m_name.cmp(&b.m_name),
        1 => a.m_count.cmp(&b.m_count),
        _ => a.m_price.total_cmp(&b.m_price),
    }
}

// one table cell, the name column edits in place and returns true once the edit is done
fn tableCell(ui: &mut Ui<'_>, cell: Cell, record: &mut Record) -> bool {
    match cell.m_column {
        0 if cell.m_editing => ui.cellText(cell, &mut record.m_name),

        0 => {
            ui.label(&record.m_name);
            false
        }

        1 => {
            ui.text(&record.m_count.to_string(), TextStyle::Mono, Slot::Text);
            false
        }

        _ => {
            ui.text(&format!("{:.2}", record.m_price), TextStyle::Mono, Slot::Text);
            false
        }
    }
}

// the dock's welcome view
fn welcome(ui: &mut Ui<'_>) {
    ui.heading("Widget gallery");
    ui.label("Every page of the Pages view shows one family of widgets in the Widgets view.");
    ui.label("Drag a tab onto another stack, an edge or a split zone to move it.");
    ui.label("Right click a tab to open it in its own window or close it. Ctrl+Tab cycles tabs.");
}

impl App for Gallery {
    fn start(&mut self, commands: &mut Commands) {
        let spec: WindowSpec = WindowSpec {
            m_title: "Widget gallery".to_string(),
            m_width: layout::WINDOW_WIDTH,
            m_height: layout::WINDOW_HEIGHT,
            ..WindowSpec::default()
        };
        commands.open(spec);

        self.m_dock.start(commands);
    }

    fn load(&mut self, gpu: &mut Gpu) -> Result<(), GuiError> {
        self.m_fonts = Some(Rc::new(RefCell::new(FontSet::load(gpu)?)));
        self.m_demo.m_sprite = Some(checker(gpu));
        Ok(())
    }

    fn frame(&mut self, window: WindowKey, frame: &mut Frame<'_>) {
        let Some(gui) = windowGui(&mut self.m_guis, self.m_fonts.as_ref(), window, self.m_theme) else {
            return;
        };

        let (demo, dock): (&mut Demo, &mut Dock) = (&mut self.m_demo, &mut self.m_dock);
        gui.frame(window, frame, |ui| demo.draw(ui, dock));
    }

    fn closed(&mut self, window: WindowKey, commands: &mut Commands) {
        self.m_dock.closed(window, commands);

        self.m_guis.retain(|(key, _)| *key != window);
    }
}
