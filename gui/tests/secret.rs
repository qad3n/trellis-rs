use trellis_gui::GuiError;
use trellis_gui::headless::{Capture, Script, Shot, Widget, runUi};

const PASSWORD: &str = "hunter2";
const HINT: &str = "Password";

// needs a gpu adapter
fn drive(steps: &[&str]) -> Result<(String, Capture), GuiError> {
    let mut secret: String = String::new();
    let mut plain: String = String::new();
    let script: Script = Script::parse(steps)?;
    let capture: Capture = runUi(Shot::new(400, 200), &script, |ui| {
        ui.secret(&mut secret, HINT);
        ui.input(&mut plain, "Name");
    })?;
    Ok((secret, capture))
}

fn typed() -> String { format!("type:{PASSWORD}") }

#[test]
fn typingFillsTheStringAndShowsOnlyBullets() {
    let (secret, capture): (String, Capture) = drive(&["click:Password", &typed()]).unwrap();
    let field: &Widget = capture.m_tree.find(HINT, 0).unwrap();

    assert_eq!(secret, PASSWORD);
    assert_eq!(field.m_value, "\u{2022}".repeat(PASSWORD.len()));

    assert!(!format!("{:?}{}", capture.m_tree, capture.m_tree.text()).contains(PASSWORD));
}

#[test]
fn caretKeysEditTheHiddenText() {
    let steps: [&str; 7] =
        ["click:Password", &typed(), "key:backspace", "key:home", "key:delete", "key:shift+right", "type:X"];
    assert_eq!(drive(&steps).unwrap().0, "Xnter");
}

#[test]
fn aClickPlacesTheCaretBetweenBullets() {
    let (_, capture): (String, Capture) = drive(&["click:Password", &typed()]).unwrap();
    let field: &Widget = capture.m_tree.find(HINT, 0).unwrap();
    let start: String = format!("at:{},{}", field.m_rect.x + 2.0, field.m_rect.center().y);
    assert_eq!(drive(&["click:Password", &typed(), &start, "type:X"]).unwrap().0, format!("X{PASSWORD}"));
}

#[test]
fn copyAndCutLeaveTheClipboardAlone() {
    let steps: [&str; 9] = [
        "click:Name",
        "type:ok",
        "key:ctrl+a",
        "key:ctrl+c",
        "click:Password",
        &typed(),
        "key:ctrl+a",
        "key:ctrl+x",
        "key:ctrl+c",
    ];
    assert_eq!(drive(&steps).unwrap().0, PASSWORD);

    let pasted: Vec<&str> = steps.iter().copied().chain(["key:ctrl+v"]).collect();
    assert_eq!(drive(&pasted).unwrap().0, "ok");
}
