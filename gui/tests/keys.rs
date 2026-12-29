#![allow(clippy::unwrap_used)]

use std::cell::Cell;
use trellis_core::math::Rect;
use trellis_gui::headless::{Capture, Script, Shot, Step, Target, runUi};
use trellis_gui::{Choices, Response, Scroll, Ui};

const LONG: [&str; 14] = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "Zulu"];

// needs a gpu adapter
fn drive(steps: &[&str], draw: impl FnMut(&mut Ui<'_>)) -> Capture {
    runUi(Shot::new(500, 400), &Script::parse(steps).unwrap(), draw).unwrap()
}

fn shows(capture: &Capture, label: &str) -> bool { capture.m_tree.find(label, 0).is_some() }

#[test]
fn enterSubmitsAFieldAndEndsAnAreaLine() {
    let (mut name, mut notes): (String, String) = (String::new(), String::new());
    let sent: Cell<u32> = Cell::new(0);
    drive(&["key:tab", "type:a b", "key:enter", "key:tab", "type:one", "key:enter", "type:two"], |ui| {
        sent.set(sent.get() + u32::from(ui.input(&mut name, "").submitted()));

        ui.textArea(&mut notes, 3);
    });
    assert_eq!((name.as_str(), sent.get(), notes.as_str()), ("a b", 1, "one\ntwo"));
}

#[test]
fn enterCommitsATypedNumber() {
    let mut count: i32 = 1;
    drive(&["key:tab", "key:enter", "type:55", "key:enter"], |ui| {
        ui.number(&mut count, 0..=100, 1);
    });
    assert_eq!(count, 55);
}

#[test]
fn aFocusedFieldKeepsDigitsFinerThanItsStep() {
    let (mut level, mut count): (f64, f64) = (0.123, 0.456);
    drive(&["key:tab", "wait:2", "key:tab", "wait:2"], |ui| {
        ui.slider(&mut level, 0.0..=1.0, 0.01);
        ui.number(&mut count, 0.0..=1.0, 0.01);
    });
    assert_eq!((level, count), (0.123, 0.456));
}

// a page button and a dialog with a check, true when the page button ran
fn dialog(keys: &[&str], check: &mut bool) -> (bool, bool, bool) {
    let mut open: bool = false;
    let (mut behind, mut confirmed): (bool, bool) = (false, false);
    let mut steps: Vec<&str> = vec!["click:Open", "wait:2"];
    steps.extend(keys);
    drive(&steps, |ui| {
        open |= ui.button("Open").clicked();
        behind |= ui.button("Remove").clicked();

        if ui
            .modal("Ask", &mut open, "Do", |ui| {
                ui.checkbox(check, "Sure");
            })
            .clicked()
        {
            confirmed = true;
            open = false;
        }
    });
    (behind, confirmed, open)
}

#[test]
fn aDialogHoldsTheKeyboard() {
    let mut check: bool = false;
    assert_eq!(dialog(&["key:enter"], &mut check), (false, true, false));
    assert_eq!(dialog(&["key:tab", "key:space"], &mut check), (false, false, true));

    assert!(check);

    // three stops then around to the check
    assert_eq!(dialog(&["key:tab", "key:tab", "key:tab", "key:tab", "key:space"], &mut check), (false, false, true));

    assert!(!check);

    // cancel holds focus
    assert_eq!(dialog(&["key:tab", "key:tab", "key:tab", "key:enter"], &mut check), (false, false, false));
}

#[test]
fn aDialogStartsInItsFieldAndEnterOrEscapeAnswersIt() {
    let mut name: String = String::new();
    let mut run = |keys: &[&str]| {
        let (mut open, mut confirmed): (bool, bool) = (false, false);
        let mut steps: Vec<&str> = vec!["click:Open", "wait:2"];
        steps.extend(keys);
        drive(&steps, |ui| {
            open |= ui.button("Open").clicked();
            if ui
                .modal("Rename", &mut open, "Do", |ui| {
                    ui.input(&mut name, "");
                })
                .clicked()
            {
                confirmed = true;
                open = false;
            }
        });
        (name.clone(), confirmed, open)
    };
    assert_eq!(run(&["type:New", "key:enter"]), ("New".to_string(), true, false));
    assert_eq!(run(&["key:escape"]), ("New".to_string(), false, false));
}

#[test]
fn submenusShowAndRunByMouseAndKeys() {
    let run = |steps: &[&str]| {
        let mut picked: bool = false;
        let capture: Capture = drive(steps, |ui| {
            ui.button("Page").contextMenu(|ui| {
                ui.menuItem("First", "");
                ui.menu("More", |ui| picked |= ui.menuItem("Deep", "").clicked());
            });
        });
        (picked, shows(&capture, "Deep"))
    };
    assert_eq!(run(&["rclick:Page", "wait:2", "click:More", "wait:2"]), (false, true));

    assert!(run(&["rclick:Page", "wait:2", "click:More", "wait:2", "click:Deep"]).0);
    assert!(run(&["rclick:Page", "wait:2", "key:down", "key:down", "key:right", "wait:2", "key:down", "key:enter"]).0);

    assert_eq!(run(&["rclick:Page", "wait:2", "key:escape", "wait:20"]), (false, false));
}

#[test]
fn anOpenDropdownTakesArrowsSearchAndEnter() {
    let run = |options: &[&str], keys: &[&str]| {
        let mut chosen: usize = 0;
        let mut steps: Vec<&str> = vec!["key:tab", "key:space", "wait:2"];
        steps.extend(keys);
        drive(&steps, |ui| {
            ui.dropdown(&mut chosen, options);
        });
        chosen
    };
    assert_eq!(run(&LONG[..3], &["key:down", "key:down", "key:enter"]), 2);
    assert_eq!(run(&LONG, &["type:zu", "key:enter"]), 13);
    assert_eq!(run(&LONG, &["key:down", "key:escape", "wait:20", "key:down"]), 1);
}

#[test]
fn aMultiListTogglesByKeyboard() {
    let mut chosen: [bool; 3] = [false; 3];
    drive(&["key:tab", "key:space", "wait:2", "key:down", "key:space", "key:down", "key:space"], |ui| {
        ui.multiSelect("Kinds", &mut chosen, &Choices::new(&LONG[..3]));
    });
    assert_eq!(chosen, [false, true, true]);
}

#[test]
fn tabScrollsToTheWidgetItReaches() {
    let mut values: [bool; 40] = [false; 40];
    let back: Capture = drive(&["key:shift+tab", "wait:60"], |ui| {
        ui.fill().scroll(Scroll::Vertical, |ui| {
            for (index, value) in values.iter_mut().enumerate() {
                ui.checkbox(value, &format!("Row {index}"));
            }
        });
    });
    let last = back.m_tree.find("Row 39", 0).unwrap().m_rect;
    assert!(last.y > 0.0 && last.bottom() <= 400.0, "{last:?}");
}

#[test]
fn aDoubleClickTakesTheWholeText() {
    let mut name: String = "hello world".to_string();
    drive(&["at:60,20", "at:60,20", "wait:3", "type:x"], |ui| {
        ui.input(&mut name, "");
    });
    assert_eq!(name, "x");
}

#[test]
fn aRevealedItemScrollsSidewaysIntoView() {
    let capture: Capture = drive(&["wait:4"], |ui| {
        ui.scroll(Scroll::Vertical, |ui| {
            ui.scroll(Scroll::Horizontal, |ui| {
                ui.horizontal(|ui| {
                    for label in LONG {
                        let shown: Response<'_, '_> = ui.button(label);
                        if label == "Zulu" {
                            shown.scrollTo();
                        }
                    }
                });
            });
        });
    });
    let last: Rect = capture.m_tree.find("Zulu", 0).unwrap().m_rect;
    assert!(last.right() <= 500.0, "the last button ends at {}", last.right());
}

#[test]
fn aTallDialogScrollsAndKeepsItsButtons() {
    let mut open: bool = true;
    let capture: Capture = drive(&["wait:4"], |ui| {
        ui.modal("Many", &mut open, "Upgrade and open", |ui| {
            for row in 0..40 {
                ui.label(&format!("Row {row}"));
            }
        });
    });
    let screen: Rect = Rect::new(0.0, 0.0, 500.0, 400.0);
    for label in ["Upgrade and open", "Cancel"] {
        let rect: Rect = capture.m_tree.find(label, 0).unwrap().m_rect;
        assert!(rect.bottom() <= screen.bottom() && rect.y > 200.0, "{label} {rect:?}");
    }
}

#[test]
fn aRightClickKeepsTheTextOfAnArea() {
    let mut name: String = "short".to_owned();
    let mut notes: String = "long".to_owned();
    let mut reached: bool = false;
    let mut script: Script = Script::parse(["wait:2", "rclick:Name", "wait:2"]).unwrap();
    // an area has no label
    script.m_steps.push(Step::RightClick(Target { m_label: String::new(), m_nth: 0 }));
    runUi(Shot::new(400, 300), &script, |ui| {
        ui.input(&mut name, "Name");
        reached |= ui.textArea(&mut notes, 3).hovered();
    })
    .unwrap();
    assert!(reached);
    assert_eq!((name.as_str(), notes.as_str()), ("", "long"));
}
