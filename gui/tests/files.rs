#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use trellis_gui::headless::{Script, Shot, runUi};
use trellis_gui::{FilePicker, PickMode};

// a folder with one file and one folder, removed again by its owner
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Self {
        let path: PathBuf = std::env::temp_dir().join(format!("trellis-files-{name}-{}", std::process::id()));
        std::fs::create_dir_all(path.join("deep")).unwrap();
        std::fs::write(path.join("old.toml"), "").unwrap();
        Self(path)
    }
}

impl Drop for Place {
    fn drop(&mut self) { std::fs::remove_dir_all(&self.0).unwrap(); }
}

// needs a gpu adapter
fn pick(mode: PickMode, dir: &Path, steps: &[&str]) -> (FilePicker, Option<PathBuf>) {
    let mut picker: FilePicker = FilePicker::new(mode, dir);
    let mut chosen: Option<PathBuf> = None;
    runUi(Shot::new(900, 500), &Script::parse(steps).unwrap(), |ui| {
        ui.filePicker(&mut picker);

        chosen = picker.chosen().map(Path::to_path_buf).or(chosen.take());
    })
    .unwrap();
    (picker, chosen)
}

#[test]
fn openOnAFolderGoesInAndNeverPicksTheOldFile() {
    let place: Place = Place::new("open");
    let folder: String = format!("click:deep{}", std::path::MAIN_SEPARATOR);
    let (picker, chosen): (FilePicker, Option<PathBuf>) =
        pick(PickMode::Open, &place.0, &["wait:3", "click:old.toml", &folder, "click:Open"]);
    assert_eq!((picker.dir(), chosen), (place.0.join("deep").as_path(), None));

    let (_, chosen): (FilePicker, Option<PathBuf>) =
        pick(PickMode::Open, &place.0, &["wait:3", "click:old.toml", "click:Open"]);
    assert_eq!(chosen, Some(place.0.join("old.toml")));
}

#[test]
fn aNewFolderTakesTypingAndEnter() {
    let place: Place = Place::new("folder");
    pick(PickMode::Open, &place.0, &["wait:3", "click:New folder", "wait:2", "type:fresh", "key:enter"]);

    assert!(place.0.join("fresh").is_dir());
}

#[test]
fn saveAsksBeforeItWritesOverAFile() {
    let place: Place = Place::new("save");
    let ask: [&str; 4] = ["wait:3", "click:old.toml", "click:Save", "wait:2"];
    assert_eq!(pick(PickMode::Save, &place.0, &ask).1, None);

    let mut steps: Vec<&str> = ask.to_vec();
    steps.push("click:Replace");

    assert_eq!(pick(PickMode::Save, &place.0, &steps).1, Some(place.0.join("old.toml")));
}

#[test]
fn aDeepPathKeepsOneLineAndStepsUp() {
    let place: Place = Place::new("trail");
    let deep: PathBuf = (0..12).fold(place.0.clone(), |path, index| path.join(format!("folder number {index}")));
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(deep.join("old.toml"), "").unwrap();

    let (_, chosen): (FilePicker, Option<PathBuf>) =
        pick(PickMode::Open, &deep, &["wait:3", "click:old.toml", "click:Open"]);
    assert_eq!(chosen, Some(deep.join("old.toml")));

    let (picker, _): (FilePicker, Option<PathBuf>) = pick(PickMode::Open, &deep, &["wait:3", "click:..."]);
    assert!(deep.starts_with(picker.dir()) && picker.dir() != deep);
}

#[test]
fn saveStartsInItsNameField() {
    let place: Place = Place::new("fresh");
    let (_, chosen): (FilePicker, Option<PathBuf>) =
        pick(PickMode::Save, &place.0, &["wait:3", "type:new.toml", "key:enter"]);
    assert_eq!(chosen, Some(place.0.join("new.toml")));
}
