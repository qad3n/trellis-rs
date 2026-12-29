#![allow(clippy::unwrap_used)]

use trellis_core::Vec2;
use trellis_core::math::Rect;
use trellis_gui::headless::{Capture, Script, Shot, runUi};
use trellis_gui::{
    Board, Column, List, Picked, RowAction, Scroll, SelectItem, SelectStyle, Size, Slot, Table, TextStyle, Tree, Ui,
};

const VIEW: f32 = 100.0;

// needs a gpu adapter
fn drive(steps: &[&str], draw: impl FnMut(&mut Ui<'_>)) -> Capture {
    runUi(Shot::new(500, 400), &Script::parse(steps).unwrap(), draw).unwrap()
}

fn rect(capture: &Capture, label: &str) -> Option<Rect> { capture.m_tree.find(label, 0).map(|widget| widget.m_rect) }

fn names(count: usize) -> Vec<String> { (0..count).map(|index| format!("Row {index}")).collect() }

#[test]
fn aLogFollowsNewLinesWhileItIsAtItsEnd() {
    let mut count: usize = 10;
    let capture: Capture = drive(&["wait:20"], |ui| {
        count = (count + 1).min(30);
        let lines: Vec<String> = names(count);
        ui.size(Size::Fixed(VIEW)).scrollLog(count, TextStyle::Body, |index| (&lines[index], Slot::Text));
    });
    assert!(rect(&capture, "Row 29").is_some_and(|line| line.bottom() <= VIEW + 10.0));
}

#[test]
fn theRowBarFoldsBeforeItsButtonsWrap() {
    for width in (260..=360).step_by(20) {
        let mut list: List = List::new().withBar();
        let capture: Capture = runUi(Shot::new(width, 200), &Script::parse(["wait:1"]).unwrap(), |ui| {
            ui.fill().list(&mut list, 2, |index| format!("Row {index}"));
        })
        .unwrap();

        let add: Rect = rect(&capture, "Add").unwrap();
        let last: Rect = rect(&capture, "Remove").or_else(|| rect(&capture, "More")).unwrap();
        assert_eq!(add.y, last.y, "{width}");
    }
}

#[test]
fn aShortListLeavesTheWheelToThePage() {
    let mut list: List = List::new();
    let names: Vec<String> = names(40);
    let capture: Capture = drive(&["at:100,60", "wheel:-2000", "wait:60"], |ui| {
        ui.fill().scroll(Scroll::Vertical, |ui| {
            ui.size(Size::Fixed(VIEW)).list(&mut list, 2, |index| format!("Short {index}"));
            for name in &names {
                ui.button(name);
            }
        });
    });
    assert!(rect(&capture, "Row 39").is_some_and(|row| row.bottom() <= 400.0));
}

#[test]
fn aColumnTallerThanItsScrollStaysInReach() {
    let mut pressed: Vec<usize> = Vec::new();
    drive(&["at:100,60", "wheel:-2000", "wait:60", "click:Row 39"], |ui| {
        ui.fill().scroll(Scroll::Vertical, |ui| {
            ui.columns(&[Size::Fill, Size::Fill], |ui, column| {
                for (index, name) in names(40).iter().enumerate() {
                    if column == 0 && ui.button(name).clicked() {
                        pressed.push(index);
                    }
                }
            });
        });
    });
    assert_eq!(pressed.last(), Some(&39));
}

#[test]
fn aRowJustAddedShows() {
    let mut list: List = List::new();
    let mut rows: Vec<String> = names(12);
    let capture: Capture = drive(&["click:Add", "wait:60"], |ui| {
        if ui.button("Add").clicked() {
            rows.push("New".to_string());

            list.m_selection.select(12);

            list.reveal(12);
        }
        ui.size(Size::Fixed(VIEW)).list(&mut list, rows.len(), |index| rows[index].clone());
    });
    let (new, add): (Rect, Rect) = (rect(&capture, "New").unwrap(), rect(&capture, "Add").unwrap());
    assert!(new.bottom() <= add.bottom() + VIEW + 20.0, "{new:?}");
}

fn table(steps: &[&str], table: &mut Table, rows: &mut [String]) -> Capture {
    drive(steps, |ui| {
        ui.size(Size::Fixed(VIEW)).table(table, rows.len(), |ui, cell| match cell.m_column {
            0 if cell.m_editing => ui.cellText(cell, &mut rows[cell.m_row]),

            0 => {
                ui.label(&rows[cell.m_row]);
                false
            }

            _ => {
                ui.label(&format!("Fixed {}", cell.m_row));
                false
            }
        });
    })
}

fn columns() -> Table {
    Table::new(vec![Column::new("Name", "", 200.0), Column::new("Kind", "", 100.0).withoutEditor()])
}

#[test]
fn aCellEditIsKeptByEnterOrAClickAndDroppedByEscape() {
    for (last, name) in [("key:enter", "New"), ("click:Row 2", "New"), ("key:escape", "Row 1")] {
        let mut rows: Vec<String> = names(20);
        let mut state: Table = columns();
        table(&["click:Row 1", "click:Row 1", "wait:2", "type:New", last, "wait:2"], &mut state, &mut rows);

        assert_eq!((rows[1].as_str(), state.editing()), (name, None), "{last}");
    }
}

#[test]
fn tableKeysScrollAndSurviveADoubleClickOnAFixedColumn() {
    let mut rows: Vec<String> = names(20);
    let mut state: Table = columns();
    let mut steps: Vec<&str> = vec!["click:Fixed 1", "click:Fixed 1"];
    steps.extend(["key:down"; 10]);
    steps.push("wait:60");

    let capture: Capture = table(&steps, &mut state, &mut rows);

    assert_eq!(state.m_selection.cursor(), Some(11));

    assert!(rect(&capture, "Row 11").is_some());
}

#[test]
fn aSelectListWalksEveryRow() {
    let mut last: Vec<Picked> = Vec::new();
    let mut steps: Vec<&str> = vec!["key:tab"];
    steps.extend(["key:down"; 9]);
    steps.extend(["key:enter", "key:space", "wait:60"]);
    let capture: Capture = drive(&steps, |ui| {
        let item = |index: usize| SelectItem { m_title: format!("Row {index}"), ..SelectItem::default() };
        last.extend(ui.selectList(12, None, &SelectStyle::default(), item));
    });
    assert_eq!(last, [Picked::Select(8), Picked::Toggle(8)]);

    assert!(rect(&capture, "Row 8").is_some());
}

fn tree(steps: &[&str], tree: &mut Tree) -> Capture {
    drive(steps, |ui| {
        ui.tree(tree, |ui, tree| {
            ui.treeNode(tree, 1, "Outer", |ui, tree| {
                ui.treeNode(tree, 2, "Inner", |ui, tree| {
                    ui.treeLeaf(tree, 3, "Deep");
                });
            });
            ui.treeLeaf(tree, 4, "Last");
        });
    })
}

#[test]
fn aTreeOpensAndWalksByKeyboard() {
    let mut state: Tree = Tree::new();
    let keys = ["key:tab", "key:down", "key:right", "wait:30", "key:right", "key:right", "wait:30", "key:right"];
    let capture: Capture = tree(&keys, &mut state);

    assert_eq!(state.m_selected, Some(3));

    assert!(rect(&capture, "Deep").is_some());

    tree(&["key:tab", "key:down", "key:down"], &mut state);

    assert_eq!(state.m_selected, Some(4));
}

#[test]
fn aTreeNodeDropsOnOthersButNotOnItsOwnChildren() {
    let open: [&str; 5] = ["key:tab", "key:down", "key:right", "wait:30", "wait:1"];
    let mut state: Tree = Tree::new().withReorder();
    let capture: Capture = tree(&open, &mut state);
    let [outer, inner, last]: [Vec2; 3] = ["Outer", "Inner", "Last"].map(|name| rect(&capture, name).unwrap().center());
    let drag = |from: Vec2, to: Vec2| format!("drag:{},{}>{},{}", from.x, from.y, to.x, to.y);

    for (step, drops) in [(drag(outer, inner), 0), (drag(last, inner), 1)] {
        let mut state: Tree = Tree::new().withReorder();
        let mut steps: Vec<&str> = open.to_vec();
        steps.push(&step);

        tree(&steps, &mut state);

        assert_eq!(state.drops().len(), drops, "{step}");
    }
}

#[test]
fn aBoardUnderAWindowKeepsStill() {
    let run = |covered: bool| {
        let mut board: Board = Board::new();
        let mut open: bool = covered;
        drive(&["at:250,200", "wheel:100"], |ui| {
            ui.board(&mut board, Vec2::new(480.0, 380.0), Vec2::new(500.0, 400.0), |_, _, _| {});
            ui.windowSized("Over", Vec2::new(200.0, 200.0), &mut open, |_| {});
        });
        board.zoom()
    };
    assert!(run(false) != run(true));
}

#[test]
fn tabNeverMovesALogItIsNotIn() {
    let lines: Vec<String> = names(40);
    let capture: Capture = drive(&["wait:20", "key:tab", "key:tab", "wait:40"], |ui| {
        for name in ["One", "Two", "Three"] {
            ui.button(name);
        }
        ui.size(Size::Fixed(VIEW)).scrollLog(lines.len(), TextStyle::Body, |index| (&lines[index], Slot::Text));
    });
    assert!(rect(&capture, "Row 39").is_some() && rect(&capture, "Row 0").is_none());
}

#[test]
fn listKeysWorkAfterACopyFromItsMenu() {
    let mut list: List = List::new().withBar();
    let mut asked: Vec<RowAction> = Vec::new();
    drive(&["wait:9", "rclick:Row 1", "wait:20", "click:Copy#1", "wait:20", "key:f2", "wait:2", "key:insert"], |ui| {
        ui.button("Before");
        let response = ui.size(Size::Fixed(VIEW)).list(&mut list, 4, |row| format!("Row {row}"));
        response.contextMenu(|ui| ui.rowActions(&mut list));
        asked.extend(list.actions());
    });
    assert_eq!(asked, [RowAction::Copy(vec![1]), RowAction::Rename(1), RowAction::Add]);
}
