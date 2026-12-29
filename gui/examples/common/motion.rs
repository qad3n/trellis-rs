use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_gui::{Exit, Id, Level, Prefs, Slot, Space, Stack, Status, Tab, TabBar, Ui};

const TABS: [&str; 3] = ["First", "Second", "Third"];
const STATUSES: [Status; 3] = [Status::Ok, Status::Running, Status::Error];
const SHUFFLE_KEY: &str = "motion shuffle";

mod look {
    pub const ROWS: usize = 4;
    pub const SPEED_STEP: f32 = 0.05;
    pub const BLOCK: f32 = 48.0;
    pub const LANE: f32 = 320.0;
    pub const SPOTS: [f32; 3] = [0.0, 0.5, 1.0];
    pub const DIM: f32 = 0.35;
    pub const STAGE: f32 = 64.0;
    pub const TOAST_HOLD: &str = "A toast holds, then the system releases it";
}

// every motion the gallery shows, with the preferences that shape them all
pub struct MotionDemo {
    m_toggle: bool,
    m_check: bool,
    m_choice: usize,
    m_rows: Vec<u32>,
    m_next: u32,
    m_tabs: TabBar,
    m_value: f32,
    m_spot: usize,
    m_shown: bool,
    m_exit: Exit,
    m_status: usize,
}

impl MotionDemo {
    pub fn new() -> Self {
        Self {
            m_toggle: false,
            m_check: false,
            m_choice: 0,
            m_rows: (1..=look::ROWS as u32).collect(),
            m_next: look::ROWS as u32 + 1,
            m_tabs: TabBar::new(),
            m_value: 0.25,
            m_spot: 0,
            m_shown: true,
            m_exit: Exit::Cut,
            m_status: 0,
        }
    }

    pub fn draw(&mut self, ui: &mut Ui<'_>) {
        ui.heading("Motion");
        ui.muted("Everything here moves through trellis_gui's motion system. Change the preferences to see each one.");

        prefs(ui);

        ui.section("Light", true, |ui| self.lights(ui));
        ui.section("Reveal and presence", true, |ui| self.presence(ui));
        ui.section("Switches and markers", true, |ui| self.switches(ui));
        ui.section("Displayed values and bodies", true, |ui| self.values(ui));
        ui.section("Exits", true, |ui| self.exits(ui));
    }

    // hover and press light, toggles, checks, radios, the focus ring and a status crossfade
    fn lights(&mut self, ui: &mut Ui<'_>) {
        ui.row(|ui| {
            ui.button("Hover and press me").tip("Hover light rises and is cut fast when the pointer leaves");
            ui.toggle(&mut self.m_toggle, "Thumb glides").tip("The thumb glides on an end stop and the fill lights");
            ui.checkbox(&mut self.m_check, "Tick lights").tip("The tick and the fill light in");
            for (index, label) in ["One", "Two"].iter().enumerate() {
                ui.radio(&mut self.m_choice, index, label).tip("The pip grows as it lights");
            }
        });
        ui.row(|ui| {
            if ui.button("Next status").tip("The badge crossfades to the new colour").clicked() {
                self.m_status = (self.m_status + 1) % STATUSES.len();
            }
            ui.badge("Status", STATUSES[self.m_status]);
        });
        ui.muted("Tab through the widgets above to see the focus ring fade in.");
    }

    // a section reveal and rows that pay out, collapse and hop
    fn presence(&mut self, ui: &mut Ui<'_>) {
        ui.row(|ui| {
            if ui.button("Add row").tip("A new row pays out and lights in").clicked() {
                self.m_rows.insert(self.m_rows.len() / 2, self.m_next);

                self.m_next += 1;
            }

            let removable: bool = !self.m_rows.is_empty();
            if ui.enabled(removable).button("Remove row").tip("The row collapses while it fades").clicked() {
                self.m_rows.remove(0);
            }

            if ui.button("Shuffle").tip("Rows hop to their new places with a short glow").clicked() {
                self.m_rows.reverse();

                ui.state::<Shuffled>(Id::new(SHUFFLE_KEY)).0 = true;
            }
        });

        let reversed: bool = ui.state::<Shuffled>(Id::new(SHUFFLE_KEY)).take();
        let rows: &[u32] = &self.m_rows;
        ui.flow("motion rows", |ui| {
            if reversed {
                ui.shuffled();
            }

            for row in rows {
                ui.present(row, |ui| {
                    ui.panel(|ui| {
                        ui.label(&format!("Row {row}"));
                    });
                });
            }
        });
    }

    // a tab switch with a ghost of the page it left and a gliding underline
    fn switches(&mut self, ui: &mut Ui<'_>) {
        let tabs: Vec<Tab<'_>> = TABS.iter().map(|label| Tab::new(label, "Switch the page below")).collect();
        ui.tabs(&mut self.m_tabs, &tabs);

        let page: usize = self.m_tabs.m_selected;
        ui.page(Id::new("motion pages"), page, |ui| {
            ui.panel(|ui| {
                ui.label(&format!("The {} page fades in over a ghost of the one it replaced", TABS[page]));
            });
        });
    }

    // a slider and a progress bar that glide to their value and a block that springs as a body
    fn values(&mut self, ui: &mut Ui<'_>) {
        ui.row(|ui| {
            for (index, share) in look::SPOTS.iter().enumerate() {
                if ui.button(&format!("{}%", (share * 100.0) as u32)).tip("Jump the value, the bars glide").clicked() {
                    self.m_value = *share;
                    self.m_spot = index;
                }
            }
        });
        ui.slider(&mut self.m_value, 0.0..=1.0, look::SPEED_STEP).tip("Dragging follows the hand at once");
        ui.progress(Some(self.m_value));

        let lane: Rect = ui.place(Vec2::new(look::LANE, look::STAGE));
        let goal: f32 = lane.x + (lane.w - look::BLOCK) * look::SPOTS[self.m_spot];
        let x: f32 = ui.body(Id::new("motion block"), goal, look::BLOCK);
        let block: Rect = Rect::new(x, lane.y + (lane.h - look::BLOCK) * 0.5, look::BLOCK, look::BLOCK);
        let (accent, groove): (Color, Color) = (ui.color(Slot::Accent), ui.color(Slot::Container));
        let painter: &mut trellis_gui::Painter = ui.painter();
        painter.rect(lane, groove);
        painter.pushUnsnapped();
        painter.rect(block, accent);
        painter.popUnsnapped();
    }

    // cut and release exits, a settle that waits out a fixation and a spawned toast
    fn exits(&mut self, ui: &mut Ui<'_>) {
        ui.row(|ui| {
            ui.toggle(&mut self.m_shown, "Show the card").tip("Hide it to watch it leave by the exit picked");
            ui.radio(&mut self.m_exit, Exit::Cut, "Cut").tip("The person took it away, it goes fast");
            ui.radio(&mut self.m_exit, Exit::Release, "Release").tip("The system let it go, it fades over its size");
        });

        let card: Rect = ui.place(Vec2::new(look::LANE, look::STAGE));
        if self.m_shown {
            let (fill, ink): (Color, Color) = (ui.color(Slot::Selection), ui.color(Slot::Text));
            ui.surface(Id::new("motion card"), self.m_exit, |ui| {
                let painter: &mut trellis_gui::Painter = ui.painter();
                painter.rect(card, fill);
                painter.hline(card.x, card.right(), card.bottom(), 1.0, ink);
            });
        }

        let hovered: bool = ui.events().pointer().is_some_and(|point| card.contains(point));
        let level: f32 = ui.settle(Id::new("motion settle"), !hovered, look::DIM);
        ui.stack(Stack::vertical().withGap(Space::Xs), |ui| {
            ui.faded(level, |ui| {
                ui.muted("Hover the card, this line dims only once you rest there");
            });
        });

        ui.row(|ui| {
            if ui.button("Spawn a toast").tip(look::TOAST_HOLD).clicked() {
                ui.toast(Level::Info, look::TOAST_HOLD);
            }
        });
    }
}

// a shuffle asked for last frame, so the flow hops its rows this frame
#[derive(Clone, Copy, Debug, Default)]
struct Shuffled(bool);

impl Shuffled {
    fn take(&mut self) -> bool { std::mem::take(&mut self.0) }
}

// animation on, reduced motion and speed for every window
fn prefs(ui: &mut Ui<'_>) {
    let mut prefs: Prefs = ui.prefs();
    let before: Prefs = prefs;
    ui.form(|ui| {
        ui.field("Animation", |ui| {
            ui.toggle(&mut prefs.m_on, "Animate").tip("Off jumps every motion to its end");
        });
        ui.field("Reduced motion", |ui| {
            ui.toggle(&mut prefs.m_reduced, "Keep things in place").tip("Bodies stop moving while light still fades");
        });
        ui.field("Speed", |ui| {
            ui.slider(&mut prefs.m_speed, Prefs::SPEED_MIN..=Prefs::SPEED_MAX, look::SPEED_STEP)
                .tip("How fast every motion runs");
        });
    });

    if prefs != before {
        ui.setPrefs(prefs);
    }
}
