use super::Look;
use super::button::buttonWidth;
use super::list::{Decor, FileTag, List};
use super::paths::{checkName, crumbs, matches, withExtension};
use crate::context::{Id, Ui};
use crate::layout::{Size, Stack};
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::Slot;
use std::path::{Path, PathBuf};
use trellis_core::math::Rect;

// whether the picker reads an existing file, names one to write, or picks a folder or a filtered file
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickMode {
    Open,
    Save,
    Folder,
}

const NEW_FOLDER: &str = "New folder";
// stands for folders without room
const HIDDEN: &str = "...";

// most of a narrow window the places take
const PLACES: f32 = 0.25;

// the confirm button and name field words of one mode
struct Words {
    m_mode: PickMode,
    m_verb: &'static str,
    m_tip: &'static str,
    m_hint: &'static str,
}

const WORDS: [Words; 3] = [
    Words { m_mode: PickMode::Open, m_verb: "Open", m_tip: "Use this file", m_hint: "File name" },
    Words { m_mode: PickMode::Save, m_verb: "Save", m_tip: "Use this file", m_hint: "File name" },
    Words {
        m_mode: PickMode::Folder,
        m_verb: "Choose",
        m_tip: "Use the named entry or this folder",
        m_hint: "Empty picks this folder",
    },
];

fn words(mode: PickMode) -> &'static Words { WORDS.iter().find(|row| row.m_mode == mode).unwrap_or(&WORDS[0]) }

// one entry in the folder being shown
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    m_name: String,
    m_folder: bool,
    // a file the filter takes, folders can always be opened
    m_pickable: bool,
    m_tag: Option<FileTag>,
}

// a project validation hook, it returns a sentence saying what is wrong or none
type Check = Box<dyn Fn(&Path) -> Option<String>>;

// a hook that badges entries such as project folders
type Tagger = Box<dyn Fn(&Path) -> Option<FileTag>>;

// state of one file picker, the owner keeps it while the picker shows
pub struct FilePicker {
    pub m_mode: PickMode,
    pub m_name: String,
    pub m_filter: Vec<String>,
    pub m_project: Option<PathBuf>,
    pub m_recent: Vec<PathBuf>,
    m_dir: PathBuf,
    m_check: Option<Check>,
    m_tagger: Option<Tagger>,
    m_entries: Vec<Entry>,
    m_listed: Option<PathBuf>,
    m_error: Option<String>,
    m_list: List,
    m_folder: Option<String>,
    // new folder field waits for the keyboard
    m_naming: bool,
    // name to save waits for the keyboard
    m_fresh: bool,
    // an existing file the user was asked about
    m_taken: Option<PathBuf>,
    m_chosen: Option<PathBuf>,
    m_cancelled: bool,
}

impl FilePicker {
    pub fn new(mode: PickMode, dir: &Path) -> Self {
        Self {
            m_mode: mode,
            m_name: String::new(),
            m_filter: Vec::new(),
            m_project: None,
            m_recent: Vec::new(),
            m_dir: dir.to_path_buf(),
            m_check: None,
            m_tagger: None,
            m_entries: Vec::new(),
            m_listed: None,
            m_error: None,
            m_list: List::new(),
            m_folder: None,
            m_naming: false,
            m_fresh: mode == PickMode::Save,
            m_taken: None,
            m_chosen: None,
            m_cancelled: false,
        }
    }

    // extensions without the dot that the list shows and a saved name gets
    pub fn withFilter(mut self, extensions: &[&str]) -> Self {
        self.m_filter = extensions.iter().map(|extension| extension.to_lowercase()).collect();
        self
    }

    pub fn withCheck(mut self, check: impl Fn(&Path) -> Option<String> + 'static) -> Self {
        self.m_check = Some(Box::new(check));
        self
    }

    // badges entries with a tooltip, a badged folder is picked whole on double click or enter
    pub fn withTag(mut self, tag: impl Fn(&Path) -> Option<FileTag> + 'static) -> Self {
        self.m_tagger = Some(Box::new(tag));
        self
    }

    pub fn withProject(mut self, project: &Path) -> Self {
        self.m_project = Some(project.to_path_buf());
        self
    }

    pub fn withRecent(mut self, recent: Vec<PathBuf>) -> Self {
        self.m_recent = recent;
        self
    }

    pub fn dir(&self) -> &Path { &self.m_dir }

    pub fn setDir(&mut self, dir: &Path) {
        self.m_dir = dir.to_path_buf();
        self.m_listed = None;
        self.m_taken = None;

        if self.m_mode != PickMode::Save {
            self.m_name.clear();
        }

        self.m_list.m_selection.clear();
    }

    // the confirmed path once the user picked one
    pub fn chosen(&self) -> Option<&Path> { self.m_chosen.as_deref() }

    pub fn cancelled(&self) -> bool { self.m_cancelled }

    // reads the folder again when it changed, errors show inline and go to the log
    fn refresh(&mut self) {
        if self.m_listed.as_deref() == Some(self.m_dir.as_path()) {
            return;
        }

        self.m_listed = Some(self.m_dir.clone());

        self.m_entries.clear();
        match std::fs::read_dir(&self.m_dir) {
            Ok(entries) => {
                self.m_error = None;

                for entry in entries {
                    match entry {
                        Ok(entry) => self.keep(&entry.path()),
                        Err(error) => tracing::warn!(dir = %self.m_dir.display(), %error, "folder entry unreadable"),
                    }
                }
                self.m_entries.sort_by_key(|entry| (!entry.m_folder, entry.m_name.to_lowercase()));
            }

            Err(error) => {
                tracing::warn!(dir = %self.m_dir.display(), %error, "folder unreadable");

                self.m_error = Some(format!("Can not open {}: {error}", self.m_dir.display()));
            }
        }
    }

    fn keep(&mut self, path: &Path) {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            return;
        };

        let folder: bool = path.is_dir();
        let hidden: bool = name.starts_with('.');
        // a folder picker lists every file and can pick only those it filters for
        let (listed, pickable): (bool, bool) = match self.m_mode {
            PickMode::Folder => (true, !self.m_filter.is_empty() && matches(path, &self.m_filter)),
            PickMode::Open | PickMode::Save => {
                let file: bool = matches(path, &self.m_filter);
                (file, file)
            }
        };
        if hidden || (!folder && !listed) {
            return;
        }

        let tag: Option<FileTag> = self.m_tagger.as_ref().and_then(|tagger| tagger(path));
        self.m_entries.push(Entry {
            m_name: name.to_string(),
            m_folder: folder,
            m_pickable: folder || pickable,
            m_tag: tag,
        });
    }

    // the path to hand back, or a sentence saying why it can not be used
    fn confirm(&self) -> Result<PathBuf, String> {
        let name: &str = self.m_name.trim();
        let path: PathBuf = match self.m_mode {
            PickMode::Folder if name.is_empty() => self.m_dir.clone(),
            PickMode::Save => {
                checkName(name)?;
                self.m_dir.join(withExtension(name, &self.m_filter))
            }

            PickMode::Open | PickMode::Folder => {
                checkName(name)?;
                self.m_dir.join(name)
            }
        };

        let missing: Option<String> = match self.m_mode {
            PickMode::Open if !path.is_file() => Some(format!("There is no file named {name} here")),
            PickMode::Folder if !path.exists() => Some(format!("There is nothing named {name} here")),
            _ => None,
        };
        if let Some(problem) = missing {
            return Err(problem);
        }

        match self.m_check.as_ref().and_then(|check| check(&path)) {
            Some(problem) => Err(problem),
            None => Ok(path),
        }
    }

    fn makeFolder(&mut self, name: &str) {
        if let Err(problem) = checkName(name) {
            self.m_error = Some(problem);
            return;
        }

        let path: PathBuf = self.m_dir.join(name);
        match std::fs::create_dir(&path) {
            Ok(()) => {
                self.m_folder = None;
                self.m_listed = None;
                self.m_error = None;
            }

            Err(error) => {
                tracing::warn!(path = %path.display(), %error, "new folder failed");

                self.m_error = Some(format!("Can not make {name}: {error}"));
            }
        }
    }
}

fn home() -> Option<PathBuf> { directories::UserDirs::new().map(|dirs| dirs.home_dir().to_path_buf()) }

impl<'f> Ui<'f> {
    // a file browser with places, a breadcrumb, a filtered list, new folder and a name field,
    // clicked once the user confirmed a path that passed every check
    pub fn filePicker(&mut self, picker: &mut FilePicker) -> Response<'_, 'f> {
        let id: Id = self.makeId("files");

        picker.refresh();

        picker.m_chosen = None;
        picker.m_cancelled = false;

        let mut confirmed: bool = false;
        // the picker takes the height left below its host so the list grows with the window
        let width: f32 = self.fill().available().w;
        let sidebar: f32 = self.theme().sizes.sidebar.min(width * PLACES);
        let ((), rect): ((), Rect) = self.scope(Stack::vertical(), None, |ui| {
            ui.fill().panes(&[Size::Fixed(sidebar), Size::Fill], |ui, column| match column {
                0 => ui.places(picker),
                _ => confirmed = ui.browse(picker),
            });
        });
        let mut state: ItemState = self.interact(id, rect, Sense::hover());
        state.m_clicked = confirmed;
        state.m_submitted = confirmed;
        self.add(state, Look::None)
    }

    fn places(&mut self, picker: &mut FilePicker) { self.flow("places", |ui| ui.placeRows(picker)); }

    // places and recent folders as rows that come and go with motion
    fn placeRows(&mut self, picker: &mut FilePicker) {
        self.navHeader("Places");

        let current: PathBuf = picker.m_dir.clone();
        let mut places: Vec<(&str, &str, PathBuf)> = Vec::new();
        places.extend(home().map(|path| ("Home", "Your home folder", path)));
        places.extend(picker.m_project.clone().map(|path| ("Project", "The open project's folder", path)));
        for (label, tip, path) in places {
            if self.present(label, |ui| ui.navItem(label, current == path, None, "").tip(tip).clicked()) {
                picker.setDir(&path);
            }
        }

        if picker.m_recent.is_empty() {
            return;
        }

        self.navHeader("Recent");

        for path in picker.m_recent.clone() {
            let label: String =
                path.file_name().map_or(path.display().to_string(), |name| name.to_string_lossy().into_owned());
            let tip: String = path.display().to_string();
            if self.present(&path, |ui| ui.navItem(&label, current == path, None, "").tip(&tip).clicked()) {
                picker.setDir(&path);
            }
        }
    }

    // last folders of the path that fit one line, the first stands for all before it
    fn pathTrail(&mut self, dir: &Path) -> Vec<(String, PathBuf)> {
        let gap: f32 = self.theme().spacing.md;
        let mut trail: Vec<(String, PathBuf)> = crumbs(dir);
        let widths: Vec<f32> = trail.iter().map(|(label, _)| buttonWidth(self, label, false) + gap).collect();
        let room: f32 = self.available().w - buttonWidth(self, NEW_FOLDER, false) - gap;
        if widths.iter().sum::<f32>() <= room {
            return trail;
        }

        let room: f32 = room - buttonWidth(self, HIDDEN, false) - gap;
        let mut taken: f32 = 0.0;
        let fits: usize = widths
            .iter()
            .rev()
            .take_while(|width| {
                taken += **width;
                taken <= room
            })
            .count()
            .max(1);
        let hidden: usize = trail.len() - fits;
        trail.drain(..hidden.saturating_sub(1));
        if let Some(first) = trail.first_mut().filter(|_| hidden > 0) {
            first.0 = HIDDEN.to_string();
        }
        trail
    }

    // the breadcrumb, list, name field and buttons, true once a path was confirmed
    fn browse(&mut self, picker: &mut FilePicker) -> bool {
        let trail: Vec<(String, PathBuf)> = self.pathTrail(&picker.m_dir);
        self.row(|ui| {
            for (index, (label, path)) in trail.iter().enumerate() {
                if ui.id(index, |ui| ui.button(label).tip(&path.display().to_string()).clicked()) {
                    picker.setDir(path);
                }
            }
            ui.spacer();
            if ui.button(NEW_FOLDER).tip("Make a folder here").clicked() {
                picker.m_folder = Some(String::new());
                picker.m_naming = true;
            }
        });

        if let Some(mut name) = picker.m_folder.take() {
            let mut keep: bool = true;
            self.row(|ui| {
                let field: Response<'_, '_> = ui.input(&mut name, "Folder name").tip("Name of the new folder");
                let (field, submitted): (Id, bool) = (field.id(), field.submitted());
                if std::mem::take(&mut picker.m_naming) {
                    ui.setFocus(Some(field));
                }

                if ui.button("Create").primary().tip("Make the folder").clicked() || submitted {
                    picker.makeFolder(name.trim());

                    keep = picker.m_error.is_some();
                }

                if ui.button("Cancel").tip("Do not make a folder").clicked() {
                    keep = false;

                    picker.m_listed = None;
                }
            });
            if keep {
                picker.m_folder = Some(name);
            }
        }

        let folders: bool = picker.m_mode == PickMode::Folder;
        let entries: Vec<Entry> = picker.m_entries.clone();
        let label = |index: usize| -> String {
            let entry: &Entry = &entries[index];
            // a line break would draw over the next row
            let name: String = entry.m_name.replace(char::is_control, " ");
            if entry.m_folder {
                format!("{name}{}", std::path::MAIN_SEPARATOR)
            } else {
                name
            }
        };
        let decor = |index: usize| -> Decor {
            let entry: &Entry = &entries[index];
            Decor { m_dim: !entry.m_pickable, m_tag: entry.m_tag.clone(), ..Decor::default() }
        };
        if entries.is_empty() && picker.m_error.is_none() {
            self.muted("This folder is empty");
        }

        // opening another folder fades the one left out below the new listing
        let folder: Id = self.makeId("folder");
        let changed: bool = self.page(folder, picker.m_dir.as_path(), |ui| {
            ui.fill().listDecorated(&mut picker.m_list, entries.len(), label, decor).changed()
        });
        let picked: Option<&Entry> = picker.m_list.m_selection.cursor().and_then(|index| entries.get(index));
        let picked: Option<Entry> = picked.cloned();
        if let Some(entry) = picked.as_ref().filter(|entry| changed && entry.m_pickable) {
            if folders || !entry.m_folder {
                picker.m_name = entry.m_name.clone();
            } else if picker.m_mode == PickMode::Open {
                picker.m_name.clear();
            }
        }

        let mut confirmed: bool = false;
        let activated: Option<&Entry> = picker.m_list.activated().and_then(|index| entries.get(index));
        if let Some(entry) = activated.filter(|entry| entry.m_pickable) {
            let whole: bool = entry.m_folder && entry.m_tag.is_some() && folders;
            if entry.m_folder && !whole {
                let next: PathBuf = picker.m_dir.join(&entry.m_name);
                picker.setDir(&next);
            } else {
                picker.m_name = entry.m_name.clone();
                confirmed = true;
            }
        }

        self.field("Name", |ui| {
            let field: Response<'_, '_> =
                ui.input(&mut picker.m_name, words(picker.m_mode).m_hint).tip("The name to use, enter confirms");
            let (field, submitted): (Id, bool) = (field.id(), field.submitted());
            confirmed |= submitted;

            if std::mem::take(&mut picker.m_fresh) {
                ui.setFocus(Some(field));
            }
        });

        if let Some(error) = &picker.m_error {
            self.text(error, TextStyle::Small, Slot::DangerText);
        }

        // typing another name takes the question back
        let named: Option<PathBuf> = picker.confirm().ok();
        picker.m_taken.take_if(|taken| named.as_ref() != Some(taken));

        let taken: Option<String> =
            picker.m_taken.as_ref().and_then(|path| path.file_name()).map(|name| name.to_string_lossy().into_owned());
        let mut replace: bool = false;
        if let Some(name) = taken {
            self.row(|ui| {
                ui.text(&format!("{name} already exists"), TextStyle::Small, Slot::Warning);
                ui.spacer();

                replace = ui.button("Replace").danger().tip("Write over the file").clicked();
            });
            confirmed |= replace;
        }

        let mode: &Words = words(picker.m_mode);
        self.row(|ui| {
            if !picker.m_filter.is_empty() {
                let shown: &str = if folders { "Folders and" } else { "Showing" };
                ui.muted(&format!("{shown} {}", picker.m_filter.join(", ")));
            }

            ui.spacer();
            if ui.button("Cancel").tip("Close without picking anything").clicked() {
                picker.m_cancelled = true;
            }

            confirmed |= ui.button(mode.m_verb).primary().tip(mode.m_tip).clicked();
        });

        if !confirmed {
            return false;
        }

        // open goes into a chosen folder
        let inside: Option<Entry> = picked.filter(|entry| entry.m_folder);
        if let Some(entry) = inside.filter(|_| picker.m_mode == PickMode::Open && picker.m_name.is_empty()) {
            let next: PathBuf = picker.m_dir.join(&entry.m_name);
            picker.setDir(&next);
            return false;
        }

        match picker.confirm() {
            Ok(path) if picker.m_mode == PickMode::Save && path.exists() && !replace => {
                picker.m_error = None;
                picker.m_taken = Some(path);
                false
            }

            Ok(path) => {
                picker.m_error = None;
                picker.m_chosen = Some(path);
                true
            }

            Err(problem) => {
                picker.m_error = Some(problem);
                false
            }
        }
    }
}
