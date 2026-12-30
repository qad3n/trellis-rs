use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_gui::headless::{Capture, Role, Script, Shot, Widget, runUi};
use trellis_gui::{
    Action, Bind, Choices, GuiError, Key, KeyChord, KeyMode, List, Picked, Preset, Rolled, SelectItem, SelectStyle,
    Size, Slot, Theme, Ui, Unit,
};

const PASSWORD: &str = "hunter2";
const CHECKER_CELL: f32 = 4.0;
const OPTIONS: [&str; 3] = ["Boxes", "Lines", "Names"];

// needs a gpu adapter
fn drive(steps: &[&str], draw: impl FnMut(&mut Ui<'_>)) -> Result<Capture, GuiError> {
    runUi(Shot::new(500, 400), &Script::parse(steps)?, draw)
}

fn find<'a>(capture: &'a Capture, label: &str) -> Option<&'a Widget> { capture.m_tree.find(label, 0) }

fn role(capture: &Capture, role: Role) -> Option<&Widget> {
    capture.m_tree.m_widgets.iter().find(|widget| widget.m_role == role)
}

fn letter(letter: char) -> Bind { Bind::Key(Key::Char(letter)) }

// double clicks the name of a slider then runs the steps, gives the value and what the row shows
fn typeValue(keys: &[&str]) -> Result<(f32, String, bool), GuiError> {
    let mut value: f32 = 1.0;
    let mut outside: bool = false;
    let mut draw = |ui: &mut Ui<'_>| {
        outside = ui.sliderRow("Scale", &mut value, 0.0..=4.0, Unit::Factor).outside();
    };
    let track: Rect = find(&drive(&["wait:1"], &mut draw)?, "Scale").map_or(Rect::default(), |widget| widget.m_rect);
    let name: String = format!("at:{},{}", track.x + 5.0, track.y - 10.0);
    let mut steps: Vec<&str> = vec![&name, &name];
    steps.extend(keys);

    let shown: String =
        find(&drive(&steps, &mut draw)?, "Scale").map_or(String::new(), |widget| widget.m_value.clone());
    Ok((value, shown, outside))
}

#[test]
fn aDoubleClickedNameTakesAnyValue() {
    assert_eq!(typeValue(&["type:2.013", "key:enter"]).unwrap(), (2.013, "2.01x".to_string(), false));
    assert_eq!(typeValue(&["type:9", "key:enter"]).unwrap(), (9.0, "9.00x".to_string(), true));
    assert_eq!(typeValue(&["type:9", "at:400,300"]).unwrap(), (9.0, "9.00x".to_string(), true));
    assert_eq!(typeValue(&["type:9", "key:escape"]).unwrap(), (1.0, "1.00x".to_string(), false));
    assert_eq!(typeValue(&["type:two", "key:enter"]).unwrap(), (1.0, "1.00x".to_string(), false));
}

#[test]
fn resetBringsBackTheLastValueInRange() {
    assert_eq!(typeValue(&["type:9", "key:enter", "click:Reset"]).unwrap(), (1.0, "1.00x".to_string(), false));
}

#[test]
fn draggingASliderMovesItByWholeSteps() {
    let mut value: f32 = 0.0;
    drive(&["click:Scale"], |ui| {
        ui.sliderStep("Scale", &mut value, 0.0..=4.0, 1.0, Unit::Factor);
    })
    .unwrap();

    assert_eq!(value, 2.0);
}

#[test]
fn aKeyBindsOnReleaseAndEscapeClearsIt() {
    let mut chord: KeyChord = KeyChord::new(&[letter('i')]);
    let mut draw = |ui: &mut Ui<'_>| {
        ui.keybind("Menu", &mut chord);
    };
    let capture: Capture = drive(&["click:Menu"], &mut draw).unwrap();
    assert_eq!(find(&capture, "Menu").unwrap().m_value, "<press a key>");

    drive(&["click:Menu", "key:p"], &mut draw).unwrap();
    drive(&["rclick:Menu"], &mut draw).unwrap();

    assert_eq!(chord, KeyChord::new(&[letter('p')]));

    let mut draw = |ui: &mut Ui<'_>| {
        ui.keybind("Menu", &mut chord);
    };
    drive(&["click:Menu", "key:escape"], &mut draw).unwrap();

    assert!(!chord.bound());
}

#[test]
fn aRightClickOnAKeyPicksItsMode() {
    let mut chord: KeyChord = KeyChord::new(&[letter('i')]);
    let mut mode: KeyMode = KeyMode::Always;
    let capture: Capture = drive(&["rclick:Menu", "click:Toggle"], |ui| {
        ui.keybindMode("Menu", &mut chord, &mut mode, |_| None);
    })
    .unwrap();

    assert_eq!((chord, mode), (KeyChord::new(&[letter('i')]), KeyMode::Toggle));

    assert!(find(&capture, "Off hotkey").is_none());
}

#[test]
fn keysCaughtByABindReachNothingElse() {
    let mut chord: KeyChord = KeyChord::default();
    let mut seen: usize = 0;
    drive(&["click:Menu", "key:p"], |ui| {
        ui.keybind("Menu", &mut chord);

        seen += ui.events().keys().len();
    })
    .unwrap();

    assert_eq!((seen, chord), (0, KeyChord::new(&[letter('p')])));
}

#[test]
fn aMultiSelectStaysOpenWhileItsBoxesFlip() {
    let mut chosen: [bool; 3] = [true, false, false];
    let capture: Capture = drive(&["click:Shown", "click:Lines", "click:Names", "click:Boxes"], |ui| {
        ui.multiSelect("Shown", &mut chosen, &Choices::new(&OPTIONS));
    })
    .unwrap();

    assert_eq!(chosen, [false, true, true]);
    assert_eq!(find(&capture, "Shown").unwrap().m_value, "Lines, Names");

    assert!(find(&capture, "Lines").unwrap().m_selected);
}

#[test]
fn cycleOptionsWrapAroundToNeutral() {
    let mut on: bool = true;
    let mut states: [usize; 2] = [0, 1];
    let mut draw = |ui: &mut Ui<'_>| {
        ui.toggleCycle(&mut on, "Teams", &mut states, &["Red", "Blue"], &["Neutral", "Friend", "Enemy"]);
    };
    let center: Vec2 = role(&drive(&["wait:1"], &mut draw).unwrap(), Role::Dropdown).unwrap().m_rect.center();
    let open: String = format!("at:{},{}", center.x, center.y);
    drive(&[&open, "click:Red", "click:Blue", "click:Blue"], &mut draw).unwrap();

    assert_eq!(states, [1, 0]);
}

#[test]
fn inlineControlsLeaveWithTheirToggle() {
    let mut on: bool = true;
    let mut color: Color = Color::WHITE;
    let mut draw = |ui: &mut Ui<'_>| {
        ui.setTheme(Preset::Trellis.theme().unwrap()).unwrap();

        ui.toggleWith(&mut on, "Tint", |ui| {
            ui.tint(&mut color);
        });
    };
    let capture: Capture = drive(&["wait:5"], &mut draw).unwrap();
    let swatch: &Widget = role(&capture, Role::Swatch).unwrap();
    assert_eq!((swatch.m_rect.w, swatch.m_rect.right(), swatch.m_enabled), (22.0, 500.0, true));

    let capture: Capture = drive(&["click:Tint", "wait:120"], &mut draw).unwrap();
    assert!(role(&capture, Role::Swatch).is_none());
}

#[test]
fn rowsOfABlockShareTheirEdges() {
    let theme: Theme = Preset::Skoot.theme().unwrap();
    let mut on: bool = true;
    let mut text: String = String::new();
    let mut chord: KeyChord = KeyChord::default();
    let mut chosen: [bool; 3] = [false; 3];
    let mut value: f32 = 1.0;
    let mut room: Rect = Rect::default();
    let capture: Capture = drive(&["wait:3"], |ui| {
        ui.setTheme(theme).unwrap();

        ui.card("Box", |ui| {
            room = ui.available();

            ui.button("Save");
            ui.toggle(&mut on, "Enabled");
            ui.field("Email", |ui| ui.input(&mut text, "").changed());
            ui.multiSelect("Shown", &mut chosen, &Choices::new(&OPTIONS));
            ui.sliderRow("Scale", &mut value, 0.0..=4.0, Unit::Factor);
            ui.keybind("Menu", &mut chord);
            ui.labelWith("Tint", |ui| ui.swatch(Color::WHITE, false).clicked());
            ui.infoRow("Region", "Europe");
            ui.section("More", true, |ui| {
                ui.toggle(&mut on, "Inner");
                ui.button("Load");
            });
        });
    })
    .unwrap();

    let whole: Rect = find(&capture, "Save").unwrap().m_rect;
    assert_eq!((whole.x, whole.right()), (room.x, room.right()));

    let wide = |rect: Rect| (rect.x, rect.right()) == (whole.x, whole.right());
    for label in ["Shown", "Scale", "Tint", "Region", "Load"] {
        assert!(wide(find(&capture, label).unwrap().m_rect), "{label}");
    }
    assert!(wide(role(&capture, Role::Field).unwrap().m_rect));

    assert_eq!(role(&capture, Role::Swatch).unwrap().m_rect.right(), whole.right());
    assert_eq!(find(&capture, "Menu").unwrap().m_rect.right(), whole.right());

    // boxes hang into indent
    for label in ["Enabled", "Inner"] {
        assert_eq!(find(&capture, label).unwrap().m_rect.x, whole.x - theme.style.rows.indent, "{label}");
    }
}

#[test]
fn checkBoxesHangInEveryColumn() {
    let mut on: [bool; 2] = [true; 2];
    let capture: Capture = drive(&["wait:3"], |ui| {
        ui.setTheme(Preset::Skoot.theme().unwrap()).unwrap();

        ui.card("Box", |ui| {
            ui.columns(&[Size::Fill, Size::Fill], |ui, index| {
                ui.button(["Left", "Right"][index]);
                ui.toggle(&mut on[index], ["One", "Two"][index]);
            });
        });
    })
    .unwrap();

    let place = |label: &str| find(&capture, label).unwrap().m_rect;
    let hang: f32 = place("Left").x - place("One").x;
    assert!(hang > 0.0);

    assert_eq!(place("Right").x - place("Two").x, hang);

    assert_eq!(place("Left").w, place("Right").w);

    assert!(place("Two").x > place("Left").right());
}

#[test]
fn aLongSliderStepsByItsMarks() {
    const LONG: i32 = 1000;

    let mut value: i32 = 300;
    let mut short: i32 = 3;
    let mut draw = |ui: &mut Ui<'_>| {
        ui.setTheme(Preset::Skoot.theme().unwrap()).unwrap();

        ui.card("Box", |ui| {
            ui.sliderRow("Range", &mut value, 0..=LONG, Unit::Plain);
            ui.sliderRow("Short", &mut short, 0..=10, Unit::Plain);
        });
    };
    let capture: Capture = drive(&["wait:3"], &mut draw).unwrap();
    let beside = |label: &str, up: bool| {
        let track: Rect = find(&capture, label).unwrap().m_rect;
        let x: f32 = if up {
            track.right() + 4.0
        } else {
            track.x - 4.0
        };
        format!("at:{x},{}", track.center().y)
    };
    let (less, more, still): (String, String, String) =
        (beside("Range", false), beside("Range", true), beside("Short", true));
    drive(&[&more, &more, &less, &still], &mut draw).unwrap();

    assert_eq!((value, short), (301, 3));
}

#[test]
fn aSwatchKeepsItsEdgeInsideItsRow() {
    let theme: Theme = Preset::Skoot.theme().unwrap();
    let mut color: Color = Color::WHITE;
    let mut back: [u8; 4] = [0; 4];
    let capture: Capture = drive(&["wait:3"], |ui| {
        ui.setTheme(theme).unwrap();

        ui.card("Box", |ui| {
            ui.labelWith("Tint", |ui| ui.tint(&mut color).changed());
        });
        back = ui.color(Slot::Container).toRgba8();
    })
    .unwrap();

    let rect: Rect = role(&capture, Role::Swatch).unwrap().m_rect;
    let row: i32 = rect.center().y as i32;
    let shade = |x: f32| capture.m_image.get(x as i32, row);
    assert_eq!(shade(rect.right()), back);
    assert_eq!(shade(rect.x - 1.0), back);

    assert_ne!(shade(rect.right() - 1.0), back);
}

#[test]
fn aDisabledButtonKeepsItsBox() {
    let theme: Theme = Preset::Skoot.theme().unwrap();
    let capture: Capture = drive(&["wait:60"], |ui| {
        ui.setTheme(theme).unwrap();

        ui.button("On");
        ui.enabled(false).button("Off");
        ui.disabled(true, |ui| {
            ui.button("Shut");
            ui.button("Send").primary();
        });
    })
    .unwrap();

    let corner = |label: &str| {
        let rect: Rect = find(&capture, label).unwrap().m_rect;
        [0.0, 1.0, 2.0].map(|step| capture.m_image.get((rect.x + step) as i32, (rect.y + step) as i32))
    };
    assert_eq!(corner("Off"), corner("On"));
    assert_eq!(corner("Shut"), corner("On"));
    assert_eq!(corner("Send"), corner("On"));
}

#[test]
fn aListJoinsItsSearchField() {
    let theme: Theme = Preset::Skoot.theme().unwrap();
    let mut list: List = List::new();
    let mut search: String = String::new();
    let capture: Capture = drive(&["wait:3"], |ui| {
        ui.setTheme(theme).unwrap();

        ui.listSearch(&mut list, &mut search, "Find", "");
        ui.size(Size::Fixed(60.0)).list(&mut list, 12, |index| format!("Row {index}"));
    })
    .unwrap();

    let place = |label: &str| find(&capture, label).unwrap().m_rect;
    assert_eq!(place("Row 0").y, place("Find").bottom() - theme.sizes.border);
    assert_eq!(place("Row 1").y - place("Row 0").y, theme.style.list.row.unwrap());

    // plate reaches scroll bar
    assert_eq!(place("Row 0").right(), place("Find").right() - theme.sizes.scrollbar);
}

#[test]
fn colourRowsLineUpWithTheirToggle() {
    let mut on: bool = true;
    let mut colors: [Color; 2] = [Color::WHITE; 2];
    let capture: Capture = drive(&["wait:3"], |ui| {
        let [first, second]: &mut [Color; 2] = &mut colors;
        ui.toggleWith(&mut on, "Enabled", |ui| {
            ui.tint(first);
        });
        ui.labelWith("Color 2", |ui| ui.tint(second).changed());
    })
    .unwrap();

    let swatches: Vec<Rect> =
        capture.m_tree.m_widgets.iter().filter(|row| row.m_role == Role::Swatch).map(|row| row.m_rect).collect();
    let [first, second]: [Rect; 2] = swatches.try_into().unwrap();
    assert_eq!((first.x, first.w), (second.x, second.w));

    let label: Rect = find(&capture, "Color 2").unwrap().m_rect;
    assert!(second.y >= label.y && second.bottom() <= label.bottom());
}

#[test]
fn aSeeThroughColourShowsEvenSquares() {
    let mut clear: Color = Color::CLEAR;
    for scale in [1.0, 1.5, 2.0] {
        let shot: Shot = Shot::new(200, 100).withScale(scale);
        let capture: Capture = runUi(shot, &Script::parse(["wait:3"]).unwrap(), |ui| {
            ui.setTheme(Preset::Trellis.theme().unwrap()).unwrap();

            ui.colorPicker(&mut clear);
        })
        .unwrap();

        let rect: Rect = role(&capture, Role::Swatch).unwrap().m_rect;
        let (left, top): (i32, i32) = ((rect.x * scale).round() as i32, (rect.y * scale).round() as i32);
        let cell: i32 = (CHECKER_CELL * scale) as i32;
        // past edge line
        let shade = |x: i32, y: i32| capture.m_image.get(left + cell + x, top + cell + y);
        let (light, dark): ([u8; 4], [u8; 4]) = (shade(0, 0), shade(cell, 0));
        assert_ne!(light, dark, "{scale}");

        for y in 0..cell * 2 {
            for x in 0..cell * 2 {
                let want: [u8; 4] = if x / cell == y / cell { light } else { dark };
                assert_eq!(shade(x, y), want, "{scale} at {x},{y}");
            }
        }
    }
}

#[test]
fn aShownPasswordStaysOutOfTheTree() {
    let mut secret: String = String::new();
    let typed: String = format!("type:{PASSWORD}");
    let capture: Capture = drive(&["click:Password", &typed, "click:Show"], |ui| {
        ui.passwordRow("Password", &mut secret);
    })
    .unwrap();

    assert_eq!(secret, PASSWORD);

    assert!(capture.m_tree.find("Hide", 0).is_some());
    assert!(!format!("{:?}{}", capture.m_tree, capture.m_tree.text()).contains(PASSWORD));
}

#[test]
fn fieldButtonsReportWhichWasClicked() {
    let mut seed: String = "amber".to_string();
    let mut rolled: Vec<Rolled> = Vec::new();
    let mut applied: usize = 0;
    drive(&["click:Roll", "click:Apply#0", "click:Export"], |ui| {
        rolled.extend(ui.rollRow("Seed", &mut seed));

        applied += usize::from(ui.actionRow("Name", &mut seed, "Export").clicked());
    })
    .unwrap();

    assert_eq!((rolled, applied), (vec![Rolled::Roll, Rolled::Apply], 1));
}

#[test]
fn aSelectListTellsItsBoxFromItsRow() {
    let mut picked: Vec<Picked> = Vec::new();
    let mut draw = |ui: &mut Ui<'_>| {
        let style: SelectStyle<'_> = SelectStyle::default();
        picked.extend(ui.selectList(3, None, &style, |index| SelectItem {
            m_title: format!("Entry {index}"),
            ..SelectItem::default()
        }));
    };
    let capture: Capture = drive(&["wait:1"], &mut draw).unwrap();
    let row: &Widget = capture.m_tree.find("Entry 1", 1).unwrap();
    let side: String = format!("at:{},{}", row.m_rect.x + 12.0, row.m_rect.center().y);
    drive(&[&side, "click:Entry 2#1"], &mut draw).unwrap();

    assert_eq!(picked, [Picked::Toggle(1), Picked::Select(2)]);
}

#[test]
fn disabledActionsIgnoreClicks() {
    let mut clicked: Vec<usize> = Vec::new();
    drive(&["click:Load", "click:Save"], |ui| {
        clicked.extend(ui.buttonRow(&[Action::new("Save"), Action::new("Load").withEnabled(false)]));
    })
    .unwrap();

    assert_eq!(clicked, [0]);
}

#[test]
fn turningOffARowTurnsOffAllOfIt() {
    let mut chosen: [bool; 3] = [false; 3];
    let mut chord: KeyChord = KeyChord::default();
    let mut text: String = "kept".to_string();
    let capture: Capture = drive(&["wait:1"], |ui| {
        ui.enabled(false).multiSelect("Shown", &mut chosen, &Choices::new(&OPTIONS));
        ui.enabled(false).buttonRow(&[Action::new("Save"), Action::new("Load")]);
        ui.enabled(false).buttonKey(&Action::new("Jump"), &mut chord);
        ui.enabled(false).rollRow("Seed", &mut text);
        ui.enabled(false).chipFlow(&["north", "south"], Color::WHITE, None);
        ui.enabled(false).passwordRow("Password", &mut text);
        ui.applyRow("Name", &mut text);
    })
    .unwrap();
    let live: Vec<&str> = capture
        .m_tree
        .m_widgets
        .iter()
        .filter(|widget| widget.m_enabled)
        .map(|widget| widget.m_label.as_str())
        .collect();
    assert_eq!(live, ["Show", "Name", "Apply"]);
}

#[test]
fn enterInAFieldRowSubmitsIt() {
    let mut text: String = String::new();
    let mut submits: usize = 0;
    drive(&["click:Name", "type:ok", "key:enter"], |ui| {
        submits += usize::from(ui.applyRow("Name", &mut text).submitted());
    })
    .unwrap();

    assert_eq!((text.as_str(), submits), ("ok", 1));
}

#[test]
fn aKeyMenuOpensBesideItsKey() {
    let theme: Theme = Preset::Skoot.theme().unwrap();
    let mut chord: KeyChord = KeyChord::default();
    let mut mode: KeyMode = KeyMode::Always;
    let capture: Capture = drive(&["wait:3", "rclick:Menu key", "wait:60"], |ui| {
        ui.setTheme(theme).unwrap();

        ui.size(Size::Fixed(300.0)).keybindMode("Menu key", &mut chord, &mut mode, |_| None);
    })
    .unwrap();

    let place = |label: &str| find(&capture, label).unwrap().m_rect;
    let (key, first): (Rect, Rect) = (place("Menu key"), place("Always on"));
    assert!(first.right() <= key.x && first.y >= key.y && first.y < key.bottom());
}
