use crate::error::BridgeError;
use crate::host::{Board, Host, listen};
use crate::output::{FrameOutput, TextureChange};
use crate::store::Store;
use crate::{keys, live};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_gui::host::{Clipboard, Commands, Cursor, Frame, RawInput, Wanted, WindowKey};
use trellis_gui::{Faces, FontSet, Gui, Menu, MenuTab, Preset, Theme, Ui};
use trellis_render::{DrawList, Flat, Textures};

// what the host tells before each frame
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FrameInput {
    pub m_width: u32,
    pub m_height: u32,
    pub m_scale: f32,
    // every texture is sent again
    pub m_renew: u32,
    pub m_seconds: f64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TabSpec {
    pub(crate) m_label: String,
    pub(crate) m_subs: Vec<String>,
    pub(crate) m_ownScroll: i32,
    pub(crate) m_icon: String,
}

// what the menu held after its last frame
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Shown {
    pub(crate) m_tab: usize,
    pub(crate) m_sub: usize,
    pub(crate) m_rect: Option<Rect>,
}

type Request = Box<dyn FnOnce(&mut Core)>;

pub(crate) struct Core {
    pub(crate) m_gui: Gui,
    pub(crate) m_menu: Menu,
    pub(crate) m_tabs: Vec<TabSpec>,
    // confirm keys with no answer yet
    pub(crate) m_asked: Vec<u64>,
    m_store: Store,
    m_draw: DrawList,
    m_flat: Flat,
    m_previous: Flat,
    m_changes: Vec<TextureChange>,
    m_input: RawInput,
    m_commands: Commands,
    m_clipboard: Clipboard,
    m_window: WindowKey,
    m_cursor: Cursor,
    m_wake: Option<Instant>,
}

// one interface surface of the host, exports called during its frame only touch cells and queues
pub struct Session {
    m_host: Host,
    m_core: RefCell<Core>,
    m_input: RefCell<RawInput>,
    pub(crate) m_shown: Cell<Shown>,
    pub(crate) m_answers: RefCell<Vec<u64>>,
    m_requests: RefCell<Vec<Request>>,
}

fn faces(sans: &[u8], bold: &[u8]) -> Faces {
    let mut faces: Faces = Faces::system();
    if !sans.is_empty() {
        faces.m_sans = Cow::Owned(sans.to_vec());
    }

    if !bold.is_empty() {
        faces.m_bold = Cow::Owned(bold.to_vec());
    }
    faces
}

impl Session {
    pub(crate) fn new(host: Host, title: &str, sans: &[u8], bold: &[u8]) -> Result<Self, BridgeError> {
        listen(&host)?;

        let mut store: Store = Store::new();
        let fonts: FontSet = FontSet::loadWith(&faces(sans, bold), &mut store)?;
        let mut gui: Gui = Gui::withFonts(Rc::new(RefCell::new(fonts)), Preset::default().theme()?)?;
        gui.setTags(true);

        let mut commands: Commands = Commands::default();
        let window: WindowKey = commands.reserve();
        let core: Core = Core {
            m_gui: gui,
            m_menu: Menu::new(title),
            m_tabs: Vec::new(),
            m_asked: Vec::new(),
            m_draw: DrawList::new(store.white()),
            m_store: store,
            m_flat: Flat::default(),
            m_previous: Flat::default(),
            m_changes: Vec::new(),
            m_input: RawInput::new(1.0),
            m_commands: commands,
            m_clipboard: Clipboard::over(Board(host)),
            m_window: window,
            m_cursor: Cursor::Default,
            m_wake: None,
        };
        Ok(Self {
            m_host: host,
            m_core: RefCell::new(core),
            m_input: RefCell::new(RawInput::new(1.0)),
            m_shown: Cell::new(Shown::default()),
            m_answers: RefCell::new(Vec::new()),
            m_requests: RefCell::new(Vec::new()),
        })
    }

    pub(crate) fn feed(&self, change: impl FnOnce(&mut RawInput)) { change(&mut self.m_input.borrow_mut()); }

    // runs before the next frame, a callback in the middle of one never touches the menu it draws
    pub(crate) fn ask(&self, request: impl FnOnce(&mut Core) + 'static) {
        self.m_requests.borrow_mut().push(Box::new(request));
    }

    pub(crate) fn setTheme(&self, theme: Theme) {
        self.ask(move |core| {
            if let Err(error) = core.m_gui.setTheme(theme) {
                tracing::error!(%error, "theme refused");
            }
        });
    }

    pub(crate) fn frame(&self, input: &FrameInput) -> FrameOutput {
        let Ok(mut core) = self.m_core.try_borrow_mut() else {
            tracing::error!("frame asked for inside a frame");
            return FrameOutput::default();
        };

        let core: &mut Core = &mut core;
        for request in self.m_requests.take() {
            request(core);
        }

        {
            let mut fed = self.m_input.borrow_mut();
            fed.m_scale = input.m_scale * core.m_gui.zoom();
            fed.m_modifiers = keys::flags();
            core.m_input = fed.clone();

            fed.endFrame();
        }

        if input.m_renew != 0 {
            core.m_store.renew();
        }

        core.build(self.m_host, input);

        self.settle(core);
        core.output(input)
    }

    fn settle(&self, core: &mut Core) {
        let menu: &mut Menu = &mut core.m_menu;
        let tab: usize = menu.tab();
        self.m_shown.set(Shown { m_tab: tab, m_sub: menu.sub(tab), m_rect: Some(menu.rect()) });

        let answers: &mut Vec<u64> = &mut self.m_answers.borrow_mut();
        core.m_asked.retain(|key| {
            let confirmed: bool = menu.confirmed(*key);
            if confirmed {
                answers.push(*key);
            }
            !confirmed
        });
    }
}

impl Core {
    fn build(&mut self, host: Host, input: &FrameInput) {
        let subs: Vec<Vec<&str>> =
            self.m_tabs.iter().map(|tab| tab.m_subs.iter().map(String::as_str).collect()).collect();
        let tabs: Vec<MenuTab<'_>> = self
            .m_tabs
            .iter()
            .zip(&subs)
            .enumerate()
            .map(|(index, (tab, subs))| {
                let mut row: MenuTab<'_> = MenuTab::new(&tab.m_label).withSubs(subs);
                if !tab.m_icon.is_empty() {
                    row = row.withArt(&tab.m_icon);
                }

                if tab.m_ownScroll >> self.m_menu.sub(index) & 1 != 0 {
                    row.withOwnScroll()
                } else {
                    row
                }
            })
            .collect();

        self.m_draw.clear();

        self.m_gui.setClock(Some(input.m_seconds));

        let menu: &mut Menu = &mut self.m_menu;
        let mut frame: Frame<'_> = Frame::new(
            &mut self.m_store,
            &mut self.m_draw,
            &self.m_input,
            (input.m_width, input.m_height),
            &mut self.m_commands,
            &mut self.m_clipboard,
        );
        frame.m_scale = input.m_scale;
        frame.m_clear = Color::CLEAR;
        self.m_gui.frame(self.m_window, &mut frame, |ui: &mut Ui<'_>| {
            menu.show(ui, &tabs, |ui, view| {
                let (tab, sub): (i32, i32) = (view.tab() as i32, view.sub() as i32);
                live::enter(ui, Some(view), host, || (host.m_page)(tab, sub));
            });
            live::enter(ui, None, host, || (host.m_overlay)());
        });
    }

    fn output(&mut self, input: &FrameInput) -> FrameOutput {
        std::mem::swap(&mut self.m_flat, &mut self.m_previous);

        self.m_flat.fill(&self.m_draw);

        self.m_store.changes(&mut self.m_changes);

        let wanted: Wanted = self.m_commands.drain();
        self.m_cursor = wanted.m_cursor.unwrap_or(self.m_cursor);
        self.m_wake = wanted.m_wake.or(self.m_wake.filter(|at| *at > Instant::now()));

        let scale: f32 = input.m_scale * self.m_gui.zoom();
        let pointer: Option<Vec2> = self.m_input.m_pointer.map(|at| at / scale);
        let over: bool =
            pointer.is_some_and(|at| self.m_menu.opened() && self.m_menu.rect().contains(at) || self.m_gui.covers(at));
        let bounds: Rect = self.m_flat.bounds().unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
        FrameOutput {
            m_positions: self.m_flat.m_positions.as_ptr(),
            m_boxes: self.m_flat.m_boxes.as_ptr(),
            m_params: self.m_flat.m_params.as_ptr(),
            m_clips: self.m_flat.m_clips.as_ptr(),
            m_colors: self.m_flat.m_colors.as_ptr(),
            m_batches: self.m_flat.m_batches.as_ptr(),
            m_textures: self.m_changes.as_ptr(),
            m_quads: self.m_flat.quads() as i32,
            m_batchCount: self.m_flat.m_batches.len() as i32,
            m_textureCount: self.m_changes.len() as i32,
            m_bounds: [bounds.x, bounds.y, bounds.w, bounds.h],
            m_changed: i32::from(self.m_flat != self.m_previous || !self.m_changes.is_empty()),
            m_again: i32::from(wanted.m_redraw || self.m_wake.is_some_and(|at| at <= Instant::now())),
            m_covered: i32::from(over),
            m_typing: i32::from(self.m_gui.typing()),
            m_opened: i32::from(self.m_menu.opened()),
            m_cursor: self.m_cursor as i32,
            m_listening: i32::from(self.m_gui.listening()),
        }
    }
}
