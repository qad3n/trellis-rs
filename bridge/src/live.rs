use crate::host::Host;
use std::cell::{Cell, RefCell};
use trellis_gui::{
    MenuView, OpenBox, OpenFade, OpenInset, OpenLayer, OpenPage, OpenPlace, OpenPopup, OpenReveal, OpenSection,
    OpenStack, OpenWindow, OpenZoom, Ui,
};

// the interface being built while the host runs a callback
#[derive(Clone, Copy)]
struct Live {
    m_ui: *mut Ui<'static>,
    m_view: Option<*mut MenuView<'static>>,
    m_host: Host,
}

// a scope the host opened and has not closed
pub(crate) enum Scope {
    Stack(OpenStack),
    Key,
    Group(OpenBox),
    Inset(OpenInset),
    Fade(OpenFade),
    Reveal(OpenReveal),
    Place(OpenPlace),
    View(OpenPage),
    Layer(OpenLayer),
    Zoom(OpenZoom),
    Popup(OpenPopup),
    Window(OpenWindow),
    Clip,
    // a folded away reveal opens nothing
    Hidden,
    Section { open: OpenSection, title: String, trailing: String },
}

thread_local! {
    static LIVE: Cell<Option<Live>> = const { Cell::new(None) };
    static SCOPES: RefCell<Vec<Scope>> = const { RefCell::new(Vec::new()) };
}

// puts the outer interface back, also after a panic
struct Restore(Option<Live>);

impl Drop for Restore {
    fn drop(&mut self) { LIVE.set(self.0); }
}

// lends the interface to exports the host calls while run is on the stack
pub(crate) fn enter(ui: &mut Ui<'_>, view: Option<&mut MenuView<'_>>, host: Host, run: impl FnOnce()) {
    let live: *mut Ui<'static> = std::ptr::from_mut(ui).cast();
    let view: Option<*mut MenuView<'static>> = view.map(|view| std::ptr::from_mut(view).cast());
    let depth: usize = SCOPES.with_borrow(Vec::len);
    {
        let _outer: Restore = Restore(LIVE.replace(Some(Live { m_ui: live, m_view: view, m_host: host })));

        run();
    }

    // a callback that failed part way leaves scopes open
    while SCOPES.with_borrow(Vec::len) > depth {
        close(ui);
    }
}

// runs with the lent interface, which stays out of reach until run returns
fn lend<R: Default>(run: impl FnOnce(&mut Ui<'_>, Live) -> R) -> R {
    let Some(live) = LIVE.take() else {
        return R::default();
    };

    let _lent: Restore = Restore(Some(live));
    // SAFETY: enter holds the borrow and lend took the only pointer
    let ui: &mut Ui<'_> = unsafe { &mut *live.m_ui };
    run(ui, live)
}

pub(crate) fn with<R: Default>(run: impl FnOnce(&mut Ui<'_>) -> R) -> R { lend(|ui, _| run(ui)) }

pub(crate) fn page(run: impl FnOnce(&mut Ui<'_>, &mut MenuView<'_>, Host)) {
    lend(|ui, live| {
        let Some(view) = live.m_view else {
            return;
        };

        // SAFETY: same borrow as the interface
        let view: &mut MenuView<'_> = unsafe { &mut *view };
        run(ui, view, live.m_host);
    });
}

pub(crate) fn open(scope: Scope) { SCOPES.with_borrow_mut(|scopes| scopes.push(scope)); }

pub(crate) fn close(ui: &mut Ui<'_>) {
    let Some(scope) = SCOPES.with_borrow_mut(Vec::pop) else {
        return;
    };

    match scope {
        Scope::Stack(open) => {
            ui.endStack(open);
        }

        Scope::Key => ui.endId(),

        Scope::Group(open) => {
            ui.endGroup(open);
        }

        Scope::Inset(open) => ui.endInset(open),
        Scope::Fade(open) => ui.endFade(open),
        Scope::Reveal(open) => ui.endReveal(open),
        Scope::Place(open) => {
            ui.endPlace(open);
        }

        Scope::View(open) => {
            ui.endId();
            ui.endPage(open);
        }

        Scope::Layer(open) => {
            ui.painter().popClip();
            ui.endLayer(open);
        }

        Scope::Zoom(open) => ui.endZoom(open),
        Scope::Popup(open) => ui.endPopup(open),
        Scope::Window(open) => ui.endWindow(open),
        Scope::Clip => ui.painter().popClip(),
        Scope::Hidden => {}

        Scope::Section { open, title, trailing } => {
            ui.endSection(open, &title, &trailing);
        }
    }
}
