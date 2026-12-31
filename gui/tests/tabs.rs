#![allow(clippy::unwrap_used)]

use trellis_core::math::Rect;
use trellis_gui::headless::{Capture, Script, Shot, runUi};
use trellis_gui::{Dock, Tab, TabBar, Ui, View};

const FRONT: &str = "Front";
const BACK: &str = "Back";
const TABS: [Tab<'static>; 2] = [Tab::new(FRONT, ""), Tab::new(BACK, "")];

// need gpu adapter
fn drive(mut draw: impl FnMut(&mut Ui<'_>)) -> Capture {
    runUi(Shot::new(500, 400), &Script::parse(["wait:2"]).unwrap(), |ui| {
        draw(ui);
    })
    .unwrap()
}

fn docked() -> Capture {
    let mut dock: Dock = Dock::new("tabs", vec![View::new("front", FRONT), View::new("back", BACK)]);
    drive(|ui| {
        ui.menuBar(|_| {});

        dock.show(ui, |_, _| {});
    })
}

fn rect(capture: &Capture, label: &str) -> Rect { capture.m_tree.find(label, 0).unwrap().m_rect }

// strip line under closed tab only
fn joins(capture: &Capture) -> bool {
    let row = |label: &str, offset: i32| {
        let tab: Rect = rect(capture, label);
        capture.m_image.get(tab.center().x as i32, tab.bottom() as i32 + offset)
    };
    let line: [u8; 4] = row(BACK, -1);
    line != row(BACK, 0) && (-3..3).all(|offset| row(FRONT, offset) != line)
}

#[test]
fn dockTabsJoinTheirPanel() {
    assert!(joins(&docked()));
}

#[test]
fn tabRowsJoinWhatIsBelow() {
    let mut bar: TabBar = TabBar::new();
    assert!(joins(&drive(|ui| {
        ui.tabs(&mut bar, &TABS);
    })));
}

#[test]
fn aDockSitsFlushUnderTheMenuBar() {
    let mut foot: f32 = 0.0;
    let mut dock: Dock = Dock::new("tabs", vec![View::new("front", FRONT)]);
    let capture: Capture = drive(|ui| {
        foot = ui.menuBar(|_| {}).rect().bottom();

        dock.show(ui, |_, _| {});
    });
    assert_eq!(rect(&capture, FRONT).y, foot);
}
