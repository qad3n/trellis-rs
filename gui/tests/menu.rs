#![allow(clippy::unwrap_used)]

use trellis_core::Vec2;
use trellis_core::math::Rect;
use trellis_gui::headless::{self, Capture, Script, Shot, Widget};
use trellis_gui::host::{App, Commands, Frame, WindowKey};
use trellis_gui::{Gui, GuiError, Menu, MenuTab, MenuView, Preset, Theme, Ui};
use trellis_render::Gpu;

const TABS: [MenuTab<'static>; 3] =
    [MenuTab::new("Main"), MenuTab::new("Subs").withSubs(&["First", "Second"]), MenuTab::new("Pinned")];
const LONG: [usize; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
const QUESTION: &str = "wipe";

struct Seen {
    m_theme: Theme,
    m_gui: Option<Gui>,
    m_menu: Menu,
    m_wiped: bool,
    m_extra: bool,
    m_mode: usize,
    m_frames: u32,
}

impl Seen {
    fn new(theme: Theme, open: bool) -> Self {
        let mut menu: Menu = Menu::new("TEST").withMeta("meta");
        menu.setOpen(open);
        Self { m_theme: theme, m_gui: None, m_menu: menu, m_wiped: false, m_extra: false, m_mode: 0, m_frames: 0 }
    }

    fn draw(&mut self, ui: &mut Ui<'_>) {
        let mut asked: bool = false;
        let (extra, mode): (&mut bool, &mut usize) = (&mut self.m_extra, &mut self.m_mode);
        self.m_menu.show(ui, &TABS, |ui, view| fill(ui, view, (&mut *extra, &mut *mode), &mut asked));
        if asked {
            self.m_menu.confirm(QUESTION, "Wipe it?");
        }

        self.m_wiped |= self.m_menu.confirmed(QUESTION);
    }
}

impl App for Seen {
    fn start(&mut self, _commands: &mut Commands) {}

    fn load(&mut self, gpu: &mut Gpu) -> Result<(), GuiError> {
        self.m_gui = Some(Gui::new(gpu, self.m_theme)?);
        Ok(())
    }

    // motion at fixed pace
    fn frame(&mut self, window: WindowKey, frame: &mut Frame<'_>) {
        const PACE: f64 = 1.0 / 60.0;
        self.m_frames += 1;

        let mut gui: Gui = self.m_gui.take().unwrap();
        gui.setClock(Some(f64::from(self.m_frames) * PACE));
        gui.frame(window, frame, |ui| self.draw(ui));

        self.m_gui = Some(gui);
    }
}

fn block(ui: &mut Ui<'_>, name: &str, rows: usize) {
    ui.header(name);
    for row in 0..rows {
        ui.button(&format!("{name} {row}"));
    }
}

fn fill(ui: &mut Ui<'_>, view: &mut MenuView<'_>, seen: (&mut bool, &mut usize), asked: &mut bool) {
    let (extra, mode): (&mut bool, &mut usize) = seen;
    match (view.tab(), view.sub()) {
        (0, _) => view.page(ui, &LONG, |ui, index| {
            block(ui, &format!("Block {index}"), 4 + index);
            if index == 0 {
                *asked |= ui.button("Wipe").clicked();

                ui.toggle(extra, "Extra");
                if *extra {
                    ui.present("extra", |ui| ui.button("Bonus").clicked());
                }
            }
        }),
        (1, 0) => view.page(ui, &[0, 1], |ui, index| {
            block(ui, &format!("First {index}"), 2);
            if index == 0 {
                ui.dropdown(mode, &["Calm", "Busy"]);
            }
        }),
        (1, _) => view.page(ui, &[2], |ui, _| block(ui, "Other", 2)),
        _ => {
            view.columns(ui, &[&["Left", "Under"], &["Right"], &["Folded"]], |ui, name| block(ui, name, 1));
            view.columns(ui, &[&["Foot"]], |ui, name| block(ui, name, 1));
        }
    }
}

// style the rects are measured in
fn flat() -> Theme { Preset::Trellis.theme().unwrap() }

// need gpu adapter
fn drive(live: bool, steps: &[&str]) -> (Seen, Capture) { styled(flat(), live, steps) }

fn styled(theme: Theme, live: bool, steps: &[&str]) -> (Seen, Capture) {
    let mut seen: Seen = Seen::new(theme, true);
    let shot: Shot = Shot::new(1400, 900).withLive(live);
    let capture: Capture = headless::run(&mut seen, shot, &Script::parse(steps).unwrap()).unwrap();
    (seen, capture)
}

fn still(steps: &[&str]) -> (Seen, Capture) { drive(false, steps) }

fn rect(capture: &Capture, label: &str) -> Rect {
    let widget: &Widget = capture.m_tree.find(label, 0).unwrap();
    widget.m_rect
}

#[test]
fn tabsAndSubTabsOpenTheirPages() {
    let (seen, capture): (Seen, Capture) = still(&["click:Subs", "click:SECOND"]);
    assert_eq!((seen.m_menu.tab(), seen.m_menu.sub(1)), (1, 1));

    assert!(capture.m_tree.find("Other 0", 0).is_some());
    assert!(capture.m_tree.find("First 0 0", 0).is_none());
    assert!(capture.m_tree.find("Block 0", 0).is_none());
}

#[test]
fn theBandMovesTheWindowAndTheEdgesResizeIt() {
    let before: Rect = still(&[]).0.m_menu.rect();
    assert_eq!(before, Rect::new(50.0, 50.0, 850.0, 750.0));

    let moved: Rect = still(&["drag:400,60>500,90"]).0.m_menu.rect();
    assert_eq!(moved, Rect::new(150.0, 80.0, 850.0, 750.0));

    let high: Rect = still(&["drag:400,54>500,84"]).0.m_menu.rect();
    assert_eq!(high, moved);

    let tall: Rect = still(&["drag:400,51>400,31"]).0.m_menu.rect();
    assert_eq!(tall, Rect::new(50.0, 30.0, 850.0, 770.0));

    let wide: Rect = still(&["drag:898,400>1100,500"]).0.m_menu.rect();
    assert_eq!(wide, Rect::new(50.0, 50.0, 1052.0, 750.0));

    let least: Rect = still(&["drag:898,400>300,400"]).0.m_menu.rect();
    assert_eq!(least, before);
}

#[test]
fn aWiderWindowPacksMoreColumnsOnceTheResizeEnds() {
    let columns = |steps: &[&str]| {
        let (_, capture): (Seen, Capture) = still(steps);
        let mut lefts: Vec<i32> = LONG
            .iter()
            .filter_map(|index| capture.m_tree.find(&format!("Block {index}"), 0))
            .map(|header| header.m_rect.x as i32)
            .collect();
        lefts.sort_unstable();
        lefts.dedup();
        lefts.len()
    };
    assert_eq!(columns(&[]), 2);
    assert_eq!(columns(&["drag:898,400>1260,400"]), 3);
}

#[test]
fn questionsAnswerOnceAndEscapeCancels() {
    assert!(!still(&["click:Wipe"]).0.m_wiped);
    assert!(still(&["click:Wipe", "click:OK"]).0.m_wiped);
    assert!(still(&["click:Wipe", "key:enter"]).0.m_wiped);
    assert!(!still(&["click:Wipe", "click:Cancel"]).0.m_wiped);

    let (seen, capture): (Seen, Capture) = still(&["click:Wipe", "key:escape"]);
    assert!(!seen.m_wiped && capture.m_tree.find("OK", 0).is_none());
}

#[test]
fn theWheelScrollsThePageAndTheThumbDragsIt() {
    let start: f32 = rect(&still(&[]).1, "Block 0").y;
    let wheeled: f32 = rect(&still(&["at:400,770", "wheel:-100"]).1, "Block 0").y;
    assert_eq!(wheeled, start - 100.0);

    let dragged: f32 = rect(&still(&["drag:879,120>879,200"]).1, "Block 0").y;
    assert!(dragged < start - 80.0);
}

#[test]
fn pinnedColumnsFoldWhenTheyDoNotFit() {
    let (_, capture): (Seen, Capture) = still(&["click:Pinned"]);
    let (left, right): (Rect, Rect) = (rect(&capture, "Left"), rect(&capture, "Right"));
    assert_eq!(rect(&capture, "Under").x, left.x);

    assert!(right.x > left.right());

    let folded: Rect = rect(&capture, "Folded");
    assert!(folded.x == right.x && folded.y > right.y);
}

#[test]
fn popupsOfAPageTakeAPick() {
    let (_, capture): (Seen, Capture) = still(&["click:Subs"]);
    let above: Vec2 = rect(&capture, "First 0 1").center();
    let field: String = format!("at:{},{}", above.x, above.y + 32.0);
    let (seen, _): (Seen, Capture) = still(&["click:Subs", &field, "click:Busy"]);
    assert_eq!(seen.m_mode, 1);
}

#[test]
fn aPageOnItsWayOutTakesNoInput() {
    let spot: Vec2 = rect(&still(&[]).1, "Wipe").center();
    let press: String = format!("at:{},{}", spot.x, spot.y);
    assert!(drive(true, &["wait:90", &press]).1.m_tree.find("OK", 0).is_some());

    let (_, capture): (Seen, Capture) = drive(true, &["wait:90", "click:Pinned", &press]);
    assert!(capture.m_tree.find("OK", 0).is_none() && capture.m_tree.find("Left", 0).is_some());
}

#[test]
fn quickSwapsLeaveBlocksInPlace() {
    let place = |steps: &[&str]| rect(&drive(true, steps).1, "First 0");
    let still: Rect = place(&["click:Subs", "wait:90"]);
    assert_eq!(place(&["wait:90", "click:Subs"]), still);
    assert_eq!(place(&["wait:90", "click:Subs", "click:Main", "click:Subs"]), still);
    assert_eq!(place(&["wait:90", "click:Subs", "wait:90", "click:SECOND", "click:FIRST"]), still);
}

#[test]
fn aRowJoinsItsBlockWithMotionAndTheOthersFollow() {
    let below = |steps: &[&str]| rect(&drive(true, steps).1, "Block 1").y;
    let before: f32 = below(&["wait:90"]);
    let moving: f32 = below(&["wait:90", "click:Extra"]);
    let after: f32 = below(&["wait:90", "click:Extra", "wait:90"]);
    assert!(before < moving && moving < after, "{before} {moving} {after}");
}

#[test]
fn aShutMenuDrawsNothing() {
    let mut seen: Seen = Seen::new(flat(), false);
    let capture: Capture = headless::run(&mut seen, Shot::new(1400, 900), &Script::default()).unwrap();
    assert!(capture.m_tree.find("Main", 0).is_none());
}

#[test]
fn aJoinedStripSwitchesOnClosedTabsAndMovesOnTheOpenOne() {
    // no title band over strip
    let mut theme: Theme = Preset::Skoot.theme().unwrap();
    theme.style.menu.band = 0.0;
    theme.style.menu.handle = 21.0;

    let run = |steps: &[&str]| styled(theme, false, steps);
    let (seen, capture): (Seen, Capture) = run(&["click:Subs"]);
    let before: Rect = seen.m_menu.rect();
    let drag = |label: &str| {
        let from: Vec2 = rect(&capture, label).center();
        let step: String = format!("drag:{},{}>{},{}", from.x, before.y + 15.0, from.x + 60.0, before.y + 55.0);
        run(&["click:Subs", &step]).0
    };

    let moved: Seen = drag("First");
    assert_eq!(moved.m_menu.rect(), before.translated(Vec2::new(60.0, 40.0)));
    assert_eq!(moved.m_menu.sub(1), 0);

    let kept: Seen = drag("Second");
    assert_eq!(kept.m_menu.rect(), before);
    assert_eq!(kept.m_menu.sub(1), 1);
}

#[test]
fn everyStyleKeepsTheMenuWorking() {
    for preset in Preset::all() {
        let run = |steps: &[&str]| styled(preset.theme().unwrap(), false, steps);
        let key: &str = preset.key();

        // joined strip keeps case of names
        let (_, capture): (Seen, Capture) = run(&["click:Subs"]);
        let second: &Widget =
            capture.m_tree.m_widgets.iter().find(|item| item.m_label.eq_ignore_ascii_case("second")).unwrap();
        let (seen, capture): (Seen, Capture) = run(&["click:Subs", &format!("click:{}", second.m_label)]);
        assert_eq!((seen.m_menu.tab(), seen.m_menu.sub(1)), (1, 1), "{key}");

        assert!(capture.m_tree.find("Other 0", 0).is_some(), "{key}");

        let (_, capture): (Seen, Capture) = run(&["click:Subs"]);
        let list: Vec2 = capture.m_tree.m_widgets.iter().find(|item| item.m_value == "Calm").unwrap().m_rect.center();
        let press: String = format!("at:{},{}", list.x, list.y);
        assert_eq!(run(&["click:Subs", &press, "click:Busy"]).0.m_mode, 1, "{key}");

        assert!(run(&["click:Wipe", "click:OK"]).0.m_wiped, "{key}");
        assert!(!run(&["click:Wipe", "click:Cancel"]).0.m_wiped, "{key}");
        assert!(run(&["click:Extra"]).0.m_extra, "{key}");

        let (seen, capture): (Seen, Capture) = run(&[]);
        let (window, start): (Rect, f32) = (seen.m_menu.rect(), rect(&capture, "Block 0").y);
        let wheeled: f32 = rect(&run(&["at:300,560", "wheel:-100"]).1, "Block 0").y;
        assert_eq!(wheeled, start - 100.0, "{key}");

        let moved: Rect = run(&["drag:400,60>500,90"]).0.m_menu.rect();
        assert_eq!(moved, window.translated(Vec2::new(100.0, 30.0)), "{key}");
    }
}

#[test]
fn onlyTheLastGridOfAPageReachesItsFoot() {
    let theme: Theme = Theme::parse("[style.blocks]\ncolumns = \"filled\"\nrow_gap = 30.0\n").unwrap();
    let (_, plain): (Seen, Capture) = still(&["click:Pinned"]);
    let (_, filled): (Seen, Capture) = styled(theme, false, &["click:Pinned"]);
    let below = |capture: &Capture| rect(capture, "Foot").y - rect(capture, "Left").y;
    assert!((below(&filled) - below(&plain)).abs() < 100.0, "{} {}", below(&filled), below(&plain));
}
