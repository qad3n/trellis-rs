use super::focus::Focus;
use super::motion::{Exit, Fading};
use super::shared::{Common, Shared};
use super::{Id, Storage, Ui};
use crate::error::GuiError;
use crate::headless::WidgetTree;
use crate::host::{Cursor, Frame, PointerButton, WindowKey};
use crate::input::Input;
use crate::motion::{Clock, Prefs};
use crate::paint::{Layer, Painter, Plane};
use crate::text::FontSet;
use crate::theme::{Slot, Theme};
use crate::widgets::Toasts;
use std::any::Any;
use std::cell::{RefCell, RefMut};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;
use trellis_core::math::{Color, Rect};
use trellis_core::{FxHashMap, FxHashSet, Vec2};
use trellis_render::Textures;

mod limits {
    // frames a widget's stored state survives without being drawn
    pub const STATE_FRAMES: u64 = 120;
    // entries of the state that outlives hidden widgets
    pub const KEPT: usize = 4096;
    pub const MIN_SCALE: f32 = 0.25;
    pub const MIN_ZOOM: f32 = 0.5;
    pub const MAX_ZOOM: f32 = 3.0;
}

// a tooltip waiting on its hover delay, and the one to draw at frame end
#[derive(Debug, Default)]
pub(crate) struct Tip {
    pub(crate) m_id: Option<Id>,
    // pointer when it came to rest
    pub(crate) m_at: Vec2,
    pub(crate) m_since: f64,
    pub(crate) m_hovered: bool,
    pub(crate) m_show: Option<(String, Rect, Layer)>,
}

// a value picked up by a drag, held until the button lets go
pub(crate) struct Carried {
    pub(crate) m_value: Rc<dyn Any>,
    pub(crate) m_source: Id,
}

// everything one window's interface keeps between frames
pub struct Gui {
    pub(crate) m_theme: Theme,
    // one glyph atlas every window of the app can share
    pub(crate) m_fonts: Rc<RefCell<FontSet>>,
    pub(crate) m_common: Rc<RefCell<Common>>,
    // which shared theme this window last took
    m_themeStamp: u64,
    pub(crate) m_painter: Painter,
    pub(crate) m_input: Input,
    pub(crate) m_storage: Storage,
    // what a view remembers while another tab hides it: scroll offsets, folds and placements
    pub(crate) m_kept: Storage,
    pub(crate) m_focus: Focus,
    pub(crate) m_hot: Option<Id>,
    pub(crate) m_active: Option<Id>,
    pub(crate) m_activeSeen: bool,
    pub(crate) m_pressTaken: bool,
    pub(crate) m_seen: FxHashMap<Id, u32>,
    pub(crate) m_rects: FxHashMap<Id, Rect>,
    pub(crate) m_lastRects: FxHashMap<Id, Rect>,
    pub(crate) m_disabled: FxHashSet<Id>,
    pub(crate) m_wasDisabled: FxHashSet<Id>,
    // every text field seen, so a page can tell typing from its own shortcuts
    pub(crate) m_texts: FxHashSet<Id>,
    // a keybind took the keys of the frame
    pub(crate) m_listening: bool,
    pub(crate) m_blockers: Vec<(Plane, Rect)>,
    pub(crate) m_lastBlockers: Vec<(Plane, Rect)>,
    // floating windows from back to front, a press raises one to the end
    pub(crate) m_order: Vec<Id>,
    pub(crate) m_floated: Vec<Id>,
    // the windows drawn this frame and the one an escape left by every widget closes next frame
    pub(crate) m_windows: Vec<Id>,
    pub(crate) m_dismiss: Option<Id>,
    pub(crate) m_tip: Tip,
    pub(crate) m_carried: Option<Carried>,
    // an item asked its scroll view to bring it into sight this frame
    pub(crate) m_reveal: Option<Rect>,
    // fill behind the content being drawn, panel fill while unset
    pub(crate) m_ground: Option<Color>,
    // captions and notes read their tags
    pub(crate) m_tags: bool,
    // outlines every region so layout faults show on screen
    pub(crate) m_debug: bool,
    pub(crate) m_toasts: Toasts,
    pub(crate) m_popupRects: Vec<Rect>,
    pub(crate) m_lastPopupRects: Vec<Rect>,
    pub(crate) m_cursor: Cursor,
    pub(crate) m_shownCursor: Cursor,
    pub(crate) m_record: Option<WidgetTree>,
    pub(crate) m_screen: Rect,
    pub(crate) m_time: f64,
    m_start: Instant,
    m_fixed: Option<f64>,
    pub(crate) m_clock: Clock,
    // some motion moved this frame so another frame follows
    pub(crate) m_moving: bool,
    pub(crate) m_ghosts: FxHashMap<Id, Fading>,
    pub(crate) m_exits: FxHashMap<Id, Exit>,
    pub(crate) m_lastExits: FxHashMap<Id, Exit>,
}

impl Gui {
    pub fn new(gpu: &mut dyn Textures, theme: Theme) -> Result<Self, GuiError> {
        Self::withFonts(Rc::new(RefCell::new(FontSet::load(gpu)?)), theme)
    }

    // a window that draws with fonts and glyphs another window already loaded but keeps its own pictures and theme
    pub fn withFonts(fonts: Rc<RefCell<FontSet>>, theme: Theme) -> Result<Self, GuiError> {
        Self::withShared(Shared::new(fonts), theme)
    }

    // a window that shares fonts, pictures, the project root and theme changes with the others, the theme
    // is used until another window sets one
    pub fn withShared(shared: Shared, theme: Theme) -> Result<Self, GuiError> {
        theme.validate()?;
        Ok(Self {
            m_theme: theme,
            m_fonts: shared.m_fonts,
            m_common: shared.m_common,
            m_themeStamp: 0,
            m_painter: Painter::new(),
            m_input: Input::new(),
            m_storage: Storage::new(),
            m_kept: Storage::new(),
            m_focus: Focus::default(),
            m_hot: None,
            m_active: None,
            m_activeSeen: false,
            m_pressTaken: false,
            m_seen: FxHashMap::default(),
            m_rects: FxHashMap::default(),
            m_lastRects: FxHashMap::default(),
            m_disabled: FxHashSet::default(),
            m_wasDisabled: FxHashSet::default(),
            m_texts: FxHashSet::default(),
            m_listening: false,
            m_blockers: Vec::new(),
            m_lastBlockers: Vec::new(),
            m_order: Vec::new(),
            m_floated: Vec::new(),
            m_windows: Vec::new(),
            m_dismiss: None,
            m_tip: Tip::default(),
            m_carried: None,
            m_reveal: None,
            m_ground: None,
            m_tags: false,
            m_debug: false,
            m_toasts: Toasts::default(),
            m_popupRects: Vec::new(),
            m_lastPopupRects: Vec::new(),
            m_cursor: Cursor::Default,
            m_shownCursor: Cursor::Default,
            m_record: None,
            m_screen: Rect::new(0.0, 0.0, 0.0, 0.0),
            m_time: 0.0,
            m_start: Instant::now(),
            m_fixed: None,
            m_clock: Clock::default(),
            m_moving: false,
            m_ghosts: FxHashMap::default(),
            m_exits: FxHashMap::default(),
            m_lastExits: FxHashMap::default(),
        })
    }

    pub fn theme(&self) -> &Theme { &self.m_theme }

    // every window sharing this one takes the theme on its next frame
    pub fn setTheme(&mut self, theme: Theme) -> Result<(), GuiError> {
        theme.validate()?;

        self.m_theme = theme;
        self.m_themeStamp = self.m_common.borrow_mut().publish(theme);
        Ok(())
    }

    pub fn shared(&self) -> Shared { Shared { m_fonts: Rc::clone(&self.m_fonts), m_common: Rc::clone(&self.m_common) } }

    pub fn root(&self) -> Option<PathBuf> { self.m_common.borrow().m_pictures.root().map(PathBuf::from) }

    // the project folder relative picture and font paths start at, for every window sharing this one
    pub fn setRoot(&mut self, root: Option<PathBuf>) { self.m_common.borrow_mut().m_pictures.setRoot(root); }

    pub fn storage(&mut self) -> &mut Storage { &mut self.m_storage }

    pub fn prefs(&self) -> Prefs { self.m_common.borrow().m_prefs }

    // animation on, reduced motion and speed for every window sharing this one from their next frame
    pub fn setPrefs(&mut self, prefs: Prefs) { self.m_common.borrow_mut().m_prefs = prefs.clamped(); }

    // b, size and color tags in the text of any widget but fields
    pub fn setTags(&mut self, tags: bool) { self.m_tags = tags; }

    pub fn zoom(&self) -> f32 { self.m_common.borrow().m_zoom }

    // scales the whole interface of every window sharing this one from their next frame, layout and input included
    pub fn setZoom(&mut self, zoom: f32) {
        self.m_common.borrow_mut().m_zoom = zoom.clamp(limits::MIN_ZOOM, limits::MAX_ZOOM);
    }

    // outlines every stack, row and grid, rows that wrapped because their items did not fit show in the danger colour
    pub fn setDebug(&mut self, on: bool) { self.m_debug = on; }

    pub fn debug(&self) -> bool { self.m_debug }

    pub fn fonts(&self) -> RefMut<'_, FontSet> { self.m_fonts.borrow_mut() }

    pub fn sharedFonts(&self) -> Rc<RefCell<FontSet>> { Rc::clone(&self.m_fonts) }

    // the depth a floating window draws at, a new one opens on top
    pub(crate) fn depth(&mut self, id: Id) -> u32 {
        self.m_floated.push(id);
        let index: usize = match self.m_order.iter().position(|known| *known == id) {
            Some(index) => index,
            None => {
                self.m_order.push(id);
                self.m_order.len() - 1
            }
        };
        index as u32 + 1
    }

    // the window in front of the others drawn this frame
    pub(crate) fn frontWindow(&self) -> Option<Id> {
        self.m_order.iter().rev().find(|id| self.m_windows.contains(id)).copied()
    }

    pub(crate) fn raise(&mut self, id: Id) {
        self.m_order.retain(|known| *known != id);
        self.m_order.push(id);
    }

    // fixes the clock for headless runs so animations and tooltips are repeatable
    pub fn setClock(&mut self, seconds: Option<f64>) { self.m_fixed = seconds; }

    // some window, popup or notice of the last frame holds the point
    pub fn covers(&self, point: Vec2) -> bool {
        self.m_lastBlockers.iter().map(|(_, rect)| rect).chain(&self.m_lastPopupRects).any(|rect| rect.contains(point))
    }

    // a text field has the keyboard
    pub fn typing(&self) -> bool { self.m_focus.m_id.is_some_and(|id| self.m_texts.contains(&id)) }

    // a keybind waits for its keys
    pub fn listening(&self) -> bool { self.m_listening }

    // runs one frame of interface for a window and plays it into the frame's draw list
    pub fn frame<R>(&mut self, window: WindowKey, frame: &mut Frame<'_>, build: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        self.begin(frame);
        self.m_record = frame.m_tree.as_deref_mut().map(|tree| {
            tree.clear();
            std::mem::take(tree)
        });
        let result: R = {
            let mut ui: Ui<'_> =
                Ui::new(self, window, &mut *frame.m_commands, &mut *frame.m_clipboard, &mut *frame.m_gpu);
            ui.dawn();

            let result: R = build(&mut ui);

            ui.finish();
            result
        };

        if let (Some(tree), Some(recorded)) = (frame.m_tree.as_deref_mut(), self.m_record.take()) {
            *tree = recorded;
        }

        let mut common: RefMut<'_, Common> = self.m_common.borrow_mut();
        let mut fonts: RefMut<'_, FontSet> = self.m_fonts.borrow_mut();

        self.m_painter.resolve(&mut common.m_pictures, frame.m_gpu);
        self.m_painter.flush(frame.m_draw, &mut fonts);
        if let Err(error) = fonts.flush(frame.m_gpu) {
            tracing::error!(%error, "glyph upload failed");
        }
        common.m_pictures.sweep(frame.m_gpu);

        frame.m_clear = self.m_theme.palette.get(Slot::Window);
        result
    }

    fn begin(&mut self, frame: &Frame<'_>) {
        let now: f64 = self.m_fixed.unwrap_or_else(|| self.m_start.elapsed().as_secs_f64());
        self.m_time = now;

        let zoom: f32 = self.m_common.borrow().m_zoom;
        let scale: f32 = (frame.m_scale * zoom).max(limits::MIN_SCALE);
        self.m_input.update(frame.m_input, scale, now);

        let newer: Option<(u64, Theme)> = self.m_common.borrow().newer(self.m_themeStamp);
        if let Some((stamp, theme)) = newer {
            self.m_theme = theme;
            self.m_themeStamp = stamp;
        }

        let prefs: Prefs = self.m_common.borrow().m_prefs;
        self.m_clock.sync(now, self.m_theme.motion, prefs, frame.m_snap);

        self.m_moving = false;
        self.m_listening = false;

        self.m_fonts.borrow_mut().setScale(scale);

        self.m_painter.setScale(scale);
        self.m_painter.setShading(self.m_theme.style.shade);

        self.m_screen = Rect::new(0.0, 0.0, frame.m_width as f32 / scale, frame.m_height as f32 / scale);

        self.m_hot = None;
        self.m_activeSeen = false;
        self.m_pressTaken = false;
        self.m_cursor = Cursor::Default;
        self.m_tip.m_hovered = false;
        self.m_tip.m_show = None;
    }

    // frame bookkeeping once every widget ran, before the tooltip and paint flush
    pub(crate) fn end(&mut self) {
        let released: bool = self.m_input.button(PointerButton::Primary).m_released;
        if released || !self.m_activeSeen {
            self.m_active = None;
        }

        let pressedEmpty: bool = self.m_input.button(PointerButton::Primary).m_pressed && !self.m_pressTaken;
        if pressedEmpty {
            self.m_focus.set(None, false);
        }

        if !self.m_tip.m_hovered {
            self.m_tip.m_id = None;
        }

        self.m_focus.finish();

        self.m_lastRects = std::mem::take(&mut self.m_rects);
        self.m_wasDisabled = std::mem::take(&mut self.m_disabled);
        self.m_lastBlockers = std::mem::take(&mut self.m_blockers);
        self.m_lastPopupRects = std::mem::take(&mut self.m_popupRects);

        let floated: &[Id] = &self.m_floated;
        self.m_order.retain(|id| floated.contains(id));

        self.m_floated.clear();

        self.m_windows.clear();

        self.m_seen.clear();

        self.m_storage.sweep(limits::STATE_FRAMES);

        self.m_kept.trim(limits::KEPT);
    }
}
