use crate::guard::guard;
use crate::live::{self, Scope};
use crate::text::Text;
use trellis_gui::{Id, OpenPage, OpenReveal, OpenSection, Stack, Ui};

#[unsafe(no_mangle)]
pub extern "C" fn ui_end() { guard("ui_end", || live::with(live::close)); }

fn begin(name: &str, open: impl FnOnce(&mut Ui<'_>) -> Scope) { guard(name, || live::with(|ui| live::open(open(ui)))); }

#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_row() { begin("ui_begin_row", |ui| Scope::Stack(ui.beginRow())); }

#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_stack() { begin("ui_begin_stack", |ui| Scope::Stack(ui.beginStack(Stack::vertical()))); }

#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_key(key: Text) {
    begin("ui_begin_key", |ui| {
        ui.beginId(key.read());
        Scope::Key
    });
}

// view of one switch, last one fade out below
#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_view(key: Text, view: Text) {
    begin("ui_begin_view", |ui| {
        let (id, view): (Id, String) = (ui.makeId(("view", key.read())), view.read());
        let open: OpenPage = ui.beginPage(id, &view);

        ui.beginId(("view", view));
        Scope::View(open)
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_group() { begin("ui_begin_group", |ui| Scope::Group(ui.beginGroup())); }

#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_inset() { begin("ui_begin_inset", |ui| Scope::Inset(ui.beginInset())); }

#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_disabled(disabled: i32) {
    begin("ui_begin_disabled", |ui| Scope::Fade(ui.beginDisabled(disabled != 0)));
}

// one while its rows have to be drawn, ui_end closes it either way
#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_reveal(key: Text, visible: i32) -> i32 {
    guard("ui_begin_reveal", || {
        live::with(|ui| {
            ui.beginId(key.read());

            let open: Option<OpenReveal> = ui.beginReveal(visible != 0, Stack::vertical());
            let shown: bool = open.is_some();

            live::open(Scope::Key);
            live::open(open.map_or(Scope::Hidden, Scope::Reveal));
            i32::from(shown)
        })
    })
}

// closes what ui_begin_reveal opened
#[unsafe(no_mangle)]
pub extern "C" fn ui_end_reveal() {
    guard("ui_end_reveal", || {
        live::with(|ui| {
            live::close(ui);
            live::close(ui);
        });
    });
}

// open is written back when a click folds it, one while its rows have to be drawn
#[unsafe(no_mangle)]
pub extern "C" fn ui_begin_section(key: Text, title: Text, trailing: Text, open: *mut i32) -> i32 {
    guard("ui_begin_section", || {
        live::with(|ui| {
            // SAFETY: host pins the flag for the call
            let mut ignored: i32 = 0;
            let flag: &mut i32 = unsafe { open.as_mut() }.unwrap_or(&mut ignored);
            let mut unfolded: bool = *flag != 0;
            let section: OpenSection = ui.beginFold(key.read(), &mut unfolded);

            *flag = i32::from(unfolded);

            let shown: bool = section.shown();

            live::open(Scope::Section { open: section, title: title.read(), trailing: trailing.read() });
            i32::from(shown)
        })
    })
}
