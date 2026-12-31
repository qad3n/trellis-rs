use super::focus::Hold;
use super::gui::{Carried, Tip};
use super::{Exit, Gui, Id};
use crate::error::GuiError;
use crate::headless::{Role, Widget};
use crate::host::{Clipboard, Commands, Cursor, Modifiers, PointerButton, WindowKey};
use crate::input::{Button, Input, Key, Shortcut};
use crate::layout::{Align, Axis, Memory, Region, Size, Stack};
use crate::motion::{Flow, Part};
use crate::paint::grid::snapSize;
use crate::paint::{Layer, Mark, Painter, Plane};
use crate::pictures::Picture;
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, FontSet, TextStyle};
use crate::theme::{Slot, Style, Theme};
use crate::widgets::casing::Split;
use crate::widgets::{self, Item, Look, Note, Tone};
use std::any::Any;
use std::cell::RefMut;
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_render::{PixelCanvas, Sprite, Textures};

const ROOT_KEY: &str = "root";
const TIP_KEY: &str = "tooltip";

// frame pacing for motion that never ends, so a looping widget never redraws at the display rate
mod pace {
    use std::time::Duration;

    // decoration such as a pulsing dot or a sweeping bar
    pub const AMBIENT: Duration = Duration::from_millis(33);
    // a preview that plays motion the user is judging
    pub const PLAYBACK: Duration = Duration::from_millis(16);
}

// the per frame facade every widget and screen draws through
pub struct Ui<'f> {
    pub(crate) m_gui: &'f mut Gui,
    m_commands: &'f mut Commands,
    pub(crate) m_clipboard: &'f mut Clipboard,
    pub(crate) m_gpu: &'f mut dyn Textures,
    m_window: WindowKey,
    pub(crate) m_root: Region,
    pub(crate) m_regions: Vec<Region>,
    pub(crate) m_ids: Vec<Id>,
    pub(crate) m_disabled: u32,
    pub(crate) m_nextDisabled: bool,
    // scopes out of pointer and keyboard reach
    pub(crate) m_muted: u32,
    // height content still has to grow
    pub(crate) m_unsettled: f32,
    // box whose content just began
    pub(crate) m_frame: Option<Rect>,
    // menu block whose rows are running
    pub(crate) m_split: Option<Split>,
    pub(crate) m_popups: Popups,
    m_item: Option<Item>,
    // flows whose rows are running, innermost last
    pub(crate) m_flows: Vec<(Id, Flow)>,
    // full text of the widget being painted when its rect cut it short, offered as its tip
    pub(crate) m_cut: Option<String>,
}

// open popup chain bookkeeping for the frame
#[derive(Debug, Default)]
pub(crate) struct Popups {
    // ids of the popups whose bodies are running, innermost last
    pub(crate) m_stack: Vec<Id>,
    // widest row a popup body asked for so its width fits next frame
    pub(crate) m_want: f32,
    // a menu action ran so every popup in the chain closes
    pub(crate) m_close: bool,
    // the menu bar whose body is running
    pub(crate) m_bar: Option<Id>,
}

impl<'f> Ui<'f> {
    pub(crate) fn new(
        gui: &'f mut Gui,
        window: WindowKey,
        commands: &'f mut Commands,
        clipboard: &'f mut Clipboard,
        gpu: &'f mut dyn Textures,
    ) -> Self {
        let screen: Rect = gui.m_screen;
        let id: Id = Id::new(ROOT_KEY);
        let memory: Memory = *gui.m_storage.get::<Memory>(id);
        let (gap, scale): (f32, f32) = (gui.m_theme.spacing.snug, gui.m_painter.scale());
        Self {
            m_gui: gui,
            m_commands: commands,
            m_clipboard: clipboard,
            m_gpu: gpu,
            m_window: window,
            m_root: Region::new(id, screen, Axis::Vertical, gap, Align::Stretch, None, memory).fitted(scale),
            m_regions: Vec::new(),
            m_ids: Vec::new(),
            m_disabled: 0,
            m_nextDisabled: false,
            m_muted: 0,
            m_unsettled: 0.0,
            m_frame: None,
            m_split: None,
            m_popups: Popups::default(),
            m_item: None,
            m_flows: Vec::new(),
            m_cut: None,
        }
    }

    pub fn theme(&self) -> &Theme { &self.m_gui.m_theme }

    pub fn events(&self) -> &Input { &self.m_gui.m_input }

    pub fn eventsMut(&mut self) -> &mut Input { &mut self.m_gui.m_input }

    pub fn clipboard(&mut self) -> &mut Clipboard { self.m_clipboard }

    pub fn fonts(&self) -> RefMut<'_, FontSet> { self.m_gui.m_fonts.borrow_mut() }

    pub fn windowKey(&self) -> WindowKey { self.m_window }

    pub fn screen(&self) -> Rect { self.m_gui.m_screen }

    pub fn time(&self) -> f64 { self.m_gui.m_time }

    pub fn color(&self, slot: Slot) -> Color { self.m_gui.m_theme.palette.get(slot) }

    // false inside a disabled scope
    pub fn interactive(&self) -> bool { self.m_disabled == 0 && self.m_muted == 0 }

    // the next widget is disabled this frame when on is false, wrap containers in disabled instead
    pub fn enabled(&mut self, on: bool) -> &mut Self {
        self.flushItem();

        self.m_nextDisabled |= !on;
        self
    }

    pub fn hot(&self) -> Option<Id> { self.m_gui.m_hot }

    pub fn active(&self) -> Option<Id> { self.m_gui.m_active }

    pub fn focused(&self) -> Option<Id> { self.m_gui.m_focus.m_id }

    // true while a text field holds the keyboard, so plain letter shortcuts stay quiet
    pub fn typing(&self) -> bool { self.m_gui.typing() }

    pub fn setFocus(&mut self, id: Option<Id>) { self.m_gui.m_focus.set(id, true); }

    // finishes the last widget so direct drawing lands above it
    pub fn painter(&mut self) -> &mut Painter {
        self.flushItem();
        &mut self.m_gui.m_painter
    }

    pub fn setCursor(&mut self, cursor: Cursor) { self.m_gui.m_cursor = cursor; }

    pub fn repaint(&mut self) { self.m_commands.redraw(self.m_window); }

    pub fn repaintAfter(&mut self, delay: Duration) { self.m_commands.wake(self.m_window, delay); }

    // the next frame of a looping decoration, paced well under the display rate
    pub fn animate(&mut self) { self.repaintAfter(pace::AMBIENT); }

    // the next frame of a playing preview
    pub fn play(&mut self) { self.repaintAfter(pace::PLAYBACK); }

    pub fn commands(&mut self) -> &mut Commands { self.m_commands }

    // tells the input method where the caret is so its candidate box sits beside it
    pub fn ime(&mut self, area: Rect) { self.m_commands.ime(self.m_window, area); }

    // swaps the live theme after checking it, widgets read it from the next call on and other windows next frame
    pub fn setTheme(&mut self, theme: Theme) -> Result<(), GuiError> {
        self.m_gui.setTheme(theme)?;

        self.m_commands.redrawAll();
        Ok(())
    }

    pub fn zoom(&self) -> f32 { self.m_gui.zoom() }

    // scales the whole interface of every window, so text, controls, gaps and pointer stay in step
    pub fn setZoom(&mut self, zoom: f32) {
        self.m_gui.setZoom(zoom);

        self.m_commands.redrawAll();
    }

    // outlines every stack and row in this window, see Gui::setDebug
    pub fn setDebug(&mut self, on: bool) {
        self.m_gui.setDebug(on);

        self.repaint();
    }

    pub fn debug(&self) -> bool { self.m_gui.debug() }

    // the project folder relative picture and font paths start at
    pub fn root(&self) -> Option<PathBuf> { self.m_gui.root() }

    // the sprite of a picture file for this frame only, none when it fails to load
    pub fn picture(&mut self, picture: &Picture) -> Option<Sprite> {
        self.m_gui.m_common.borrow_mut().m_pictures.sprite(self.m_gpu, picture)
    }

    // a texture of pixels the caller makes, kept across frames and made again only when the stamp changes
    pub fn made(&mut self, key: impl Hash, stamp: u64, make: impl FnOnce() -> PixelCanvas) -> Option<Sprite> {
        let id: Id = self.makeId(key);
        self.m_gui.m_common.borrow_mut().m_pictures.made(self.m_gpu, id, stamp, make)
    }

    // the size in pixels of a picture's file or cut, none when it fails to load
    pub fn pictureSize(&mut self, picture: &Picture) -> Option<Vec2> {
        self.picture(picture).map(|sprite| sprite.m_size)
    }

    // a ttf or otf file as a face, loaded on first use, none when it fails to load
    pub fn font(&mut self, path: impl AsRef<Path>) -> Option<Face> {
        let full: PathBuf = self.m_gui.m_common.borrow().m_pictures.resolve(path.as_ref());
        self.m_gui.m_fonts.borrow_mut().file(&full, self.m_gpu)
    }

    pub fn measure(&mut self, style: TextStyle, text: &str) -> Vec2 { self.lineSize(style, text) }

    pub fn lastRect(&self, id: Id) -> Option<Rect> { self.m_gui.m_lastRects.get(&id).copied() }

    pub fn state<T: Default + 'static>(&mut self, id: Id) -> &mut T { self.m_gui.m_storage.get::<T>(id) }

    // state that stays while its widget is hidden, so a view behind another tab comes back as it was left
    pub fn kept<T: Default + 'static>(&mut self, id: Id) -> &mut T { self.m_gui.m_kept.get::<T>(id) }

    // the id a key gets in the current scope, repeats of one key count up so twins stay apart
    pub fn makeId(&mut self, key: impl Hash) -> Id {
        let parent: Id = self.m_ids.last().copied().unwrap_or(Id::ROOT);
        let base: Id = parent.with(key);
        let count: &mut u32 = self.m_gui.m_seen.entry(base).or_insert(0);
        let occurrence: u32 = *count;

        *count += 1;

        if occurrence == 0 {
            base
        } else {
            base.with(occurrence)
        }
    }

    pub fn id<R>(&mut self, key: impl Hash, add: impl FnOnce(&mut Self) -> R) -> R {
        self.beginId(key);

        let result: R = add(self);

        self.endId();
        result
    }

    // keeps hover off widgets under this rect in lower layers from next frame on
    pub fn block(&mut self, rect: Rect) {
        let plane: Plane = self.m_gui.m_painter.plane();
        self.m_gui.m_blockers.push((plane, rect));
    }

    // a floating surface such as a window at its place in the z order, a press on it raises it
    // and the body blocks its final rect once it knows where it settled
    pub(crate) fn floating<R>(&mut self, id: Id, rect: Rect, add: impl FnOnce(&mut Self) -> R) -> R {
        self.flushItem();

        let depth: u32 = self.m_gui.depth(id);
        let layer: Layer = self.m_gui.m_painter.setLayer(Layer::Windows);
        let previous: u32 = self.m_gui.m_painter.setDepth(depth);
        let pressed: bool = self.m_gui.m_input.button(PointerButton::Primary).m_pressed;
        let over: bool = self.m_gui.m_input.pointer().is_some_and(|pointer| self.reaches(rect, pointer));
        if pressed && over {
            self.m_gui.raise(id);

            self.repaint();
        }

        let result: R = add(self);

        self.flushItem();

        self.m_gui.m_painter.setDepth(previous);
        self.m_gui.m_painter.setLayer(layer);
        result
    }

    // keeps the keyboard on the surface being drawn while it is open
    pub(crate) fn holdFocus(&mut self, id: Id, hold: Hold) {
        let plane: Plane = self.m_gui.m_painter.plane();
        self.m_gui.m_focus.trap(id, plane, hold);
    }

    pub(crate) fn region(&mut self) -> &mut Region { self.m_regions.last_mut().unwrap_or(&mut self.m_root) }

    // sets how much of the main axis the next item takes
    pub fn size(&mut self, size: Size) -> &mut Self {
        self.flushItem();

        self.region().m_next = size;
        self
    }

    pub fn fill(&mut self) -> &mut Self { self.size(Size::Fill) }

    // the rect the next item could take
    pub fn available(&mut self) -> Rect {
        let region: &mut Region = self.region();
        region.peek(region.m_next)
    }

    // row height in whole device pixels
    pub fn pitch(&self, height: f32) -> f32 { snapSize(height, self.m_gui.m_painter.scale()) }

    pub(crate) fn pushRegion(&mut self, region: Region) {
        let scale: f32 = self.m_gui.m_painter.scale();
        self.m_regions.push(region.fitted(scale));
    }

    // takes room for an item of the desired size in the current stack
    pub fn place(&mut self, desired: Vec2) -> Rect {
        self.flushItem();

        let region: &mut Region = self.region();
        let size: Size = std::mem::take(&mut region.m_next);
        let align: Align = region.align();
        region.place(size, desired, align)
    }

    // items inside leave room at row end in menu blocks
    pub(crate) fn short<R>(&mut self, add: impl FnOnce(&mut Self) -> R) -> R {
        self.flushItem();

        let width: f32 = self.region().cross();
        let span: f32 = if self.region().m_trim && self.region().axis() == Axis::Vertical {
            self.theme().style.rows.span(width)
        } else {
            width
        };
        self.region().setCross(span);

        let result: R = add(self);

        self.region().setCross(width);
        result
    }

    // part of a row before room at its end
    pub(crate) fn trimmed(&mut self, row: Rect) -> Rect {
        if !self.region().m_trim {
            return row;
        }

        Rect::new(row.x, row.y, self.theme().style.rows.span(row.w), row.h)
    }

    // rect plus room check boxes hang into
    pub(crate) fn outdented(&mut self, rect: Rect) -> Rect {
        let hang: f32 = self.region().hang(rect);
        Rect::new(rect.x - hang, rect.y, rect.w + hang, rect.h)
    }

    // place item with mark left of rows
    pub(crate) fn placeOut(&mut self, desired: Vec2) -> Rect {
        let rect: Rect = self.place(desired);
        let wide: Rect = self.outdented(rect);
        if self.region().axis() == Axis::Vertical {
            return wide;
        }

        self.region().advance(rect.w - wide.w);
        Rect::new(wide.x, wide.y, rect.w, wide.h)
    }

    pub fn allocate(&mut self, desired: Vec2) -> (Id, Rect, Response<'_, 'f>) {
        let id: Id = self.makeId("allocate");
        let rect: Rect = self.place(desired);
        let state: ItemState = self.interact(id, rect, Sense::drag());
        (id, rect, self.add(state, Look::None))
    }

    // room for custom drawing such as a map or sprite view, the painter is clipped to the rect
    pub fn canvas(&mut self, desired: Vec2, draw: impl FnOnce(&mut Painter, &ItemState)) -> Response<'_, 'f> {
        self.canvasWith(desired, Sense::drag(), draw)
    }

    // a canvas that listens to the given input, such as one that takes keyboard focus
    pub fn canvasWith(
        &mut self,
        desired: Vec2,
        sense: Sense,
        draw: impl FnOnce(&mut Painter, &ItemState),
    ) -> Response<'_, 'f> {
        let id: Id = self.makeId("canvas");
        let rect: Rect = self.place(desired);
        let state: ItemState = self.interact(id, rect, sense);
        let painter: &mut Painter = &mut self.m_gui.m_painter;
        painter.pushClip(rect);

        draw(painter, &state);

        painter.popClip();
        self.add(state, Look::None)
    }

    // hover, press, click, drag and keyboard state of one rect this frame
    pub fn interact(&mut self, id: Id, rect: Rect, sense: Sense) -> ItemState {
        self.flushItem();

        let marked: bool = self.m_nextDisabled || self.m_gui.m_wasDisabled.contains(&id);
        let enabled: bool = self.m_disabled == 0 && !marked;
        let mut state: ItemState = ItemState::new(id, rect, enabled);
        let over: bool = self.m_gui.m_input.pointer().is_some_and(|pointer| self.reaches(rect, pointer));
        let free: bool = self.m_gui.m_active.is_none_or(|active| active == id);
        state.m_hovered = over && free;

        let tracked: bool = state.m_hovered || self.m_gui.m_active == Some(id);
        state.m_pointer = self.m_gui.m_input.pointer().filter(|_| tracked).map(|pointer| pointer - rect.pos());

        self.m_gui.m_rects.insert(id, rect);

        if state.m_hovered {
            self.m_gui.m_hot = Some(id);
        }

        if !enabled || self.m_muted > 0 {
            return state;
        }

        if sense.m_focus {
            let plane: Plane = self.m_gui.m_painter.plane();
            self.m_gui.m_focus.register(id, plane);
            if self.m_gui.m_focus.takeReveal(id) {
                self.m_gui.m_reveal = Some(rect);
            }
        }

        let primary: Button = *self.m_gui.m_input.button(PointerButton::Primary);
        let presses: bool = sense.m_click || sense.m_drag;
        if presses && state.m_hovered && primary.m_pressed {
            self.m_gui.m_active = Some(id);
            self.m_gui.m_pressTaken = true;
            state.m_doubleClicked = primary.m_double;

            if sense.m_focus {
                self.m_gui.m_focus.set(Some(id), false);
            }
        }

        if self.m_gui.m_active == Some(id) {
            self.m_gui.m_activeSeen = true;
            state.m_pressed = primary.m_down;
            state.m_dragged = sense.m_drag && primary.m_dragging;
            state.m_dragStarted = sense.m_drag && primary.m_dragStarted;
            state.m_released = primary.m_released;
            state.m_clicked = sense.m_click && primary.m_released && over && !(sense.m_drag && primary.m_dragEnded);
        }

        state.m_focused = self.m_gui.m_focus.m_id == Some(id);

        let keyed: bool = state.m_focused && sense.m_click && !sense.m_typing && self.takeActivate();
        state.m_clicked |= keyed;
        state
    }

    fn takeActivate(&mut self) -> bool {
        let input: &mut Input = &mut self.m_gui.m_input;
        input.take(Shortcut::plain(Key::Enter)) || input.take(Shortcut::plain(Key::Space))
    }

    pub(crate) fn reaches(&self, rect: Rect, pointer: Vec2) -> bool {
        if self.m_muted > 0 {
            return false;
        }

        let painter: &Painter = &self.m_gui.m_painter;
        let plane: Plane = painter.plane();
        let clipped: bool = painter.clip().is_some_and(|clip| !clip.contains(pointer));
        // this frame's blockers catch surfaces drawn earlier in the frame, last frame's the ones drawn later
        let blocked: bool = self
            .m_gui
            .m_blockers
            .iter()
            .chain(&self.m_gui.m_lastBlockers)
            .any(|(above, area)| *above > plane && area.contains(pointer));
        rect.contains(pointer) && !clipped && !blocked
    }

    // queues a widget so modifiers such as tip and primary apply before it paints
    pub(crate) fn add(&mut self, state: ItemState, look: Look) -> Response<'_, 'f> {
        self.flushItem();

        self.m_nextDisabled = false;
        self.m_item =
            Some(Item { m_state: state, m_look: look, m_tone: Tone::Normal, m_tip: None, m_note: None, m_host: None });
        Response::new(self, state)
    }

    pub(crate) fn item(&mut self) -> Option<&mut Item> { self.m_item.as_mut() }

    pub(crate) fn flushItem(&mut self) {
        self.m_frame = None;

        let Some(item) = self.m_item.take() else {
            return;
        };

        let dim: f32 = self.strength(&item.m_state);
        let previous: (f32, f32) = (self.m_gui.m_painter.alpha(), self.m_gui.m_painter.dim());
        self.m_gui.m_painter.setDim(previous.1 * dim);

        self.m_cut = None;

        if self.m_gui.m_painter.near(item.m_state.m_rect) {
            widgets::paint(self, &item);
        }

        self.m_gui.m_painter.setDim(previous.1);
        self.m_gui.m_painter.setAlpha(previous.0);

        let cut: Option<String> = self.m_cut.take();
        if let Some(tip) = item.m_tip.as_ref().or(cut.as_ref()) {
            self.offerTip(item.m_host.as_ref().unwrap_or(&item.m_state), tip);
        }

        if self.recording()
            && let Some(note) = widgets::describe(&item)
        {
            self.record(&item.m_state, note, item.m_tip.as_deref());
        }
    }

    // true while a headless run collects the widget tree, so notes cost nothing otherwise
    pub(crate) fn recording(&self) -> bool { self.m_muted == 0 && self.m_gui.m_record.is_some() }

    // describes a widget with no look such as a tab or list row for the recorded tree
    pub(crate) fn note(&mut self, state: &ItemState, role: Role, label: &str, selected: bool, tip: Option<&str>) {
        if !self.recording() {
            return;
        }

        let note: Note = Note::new(role, label, "", selected);
        self.record(state, note, tip);
    }

    fn record(&mut self, state: &ItemState, note: Note, tip: Option<&str>) {
        let depth: u32 = self.m_regions.len() as u32;
        let Some(tree) = self.m_gui.m_record.as_mut() else {
            return;
        };

        tree.push(Widget {
            m_role: note.m_role,
            m_label: note.m_label,
            m_value: note.m_value,
            m_rect: state.m_rect,
            m_enabled: state.m_enabled,
            m_focused: state.m_focused,
            m_selected: note.m_selected,
            m_tip: tip.map(str::to_string),
            m_id: state.m_id,
            m_depth: depth,
        });
    }

    pub(crate) fn offerTip(&mut self, state: &ItemState, text: &str) {
        if !self.tipDue(state) {
            return;
        }

        let layer: Layer = self.m_gui.m_painter.layer().max(Layer::Tooltips);
        self.m_gui.m_tip.m_show = Some((text.to_string(), state.m_rect, layer));
    }

    // true once the pointer rested on the item for the tip delay, asks for a frame at the moment it will be
    fn tipDue(&mut self, state: &ItemState) -> bool {
        let held: bool = self.m_gui.m_input.button(PointerButton::Primary).m_down;
        if !state.m_hovered || held {
            return false;
        }

        let now: f64 = self.m_gui.m_time;
        let radius: f32 = self.m_gui.m_theme.motion.fixation.radius;
        let pointer: Vec2 = self.m_gui.m_input.pointer().unwrap_or_default();
        let tip: &mut Tip = &mut self.m_gui.m_tip;
        if tip.m_id != Some(state.m_id) || tip.m_at.distance(pointer) > radius {
            tip.m_id = Some(state.m_id);
            tip.m_at = pointer;
            tip.m_since = now;
        }
        tip.m_hovered = true;

        let wait: f64 = f64::from(self.m_gui.m_theme.motion.tip) - (now - tip.m_since);
        if wait > 0.0 {
            self.repaintAfter(Duration::from_secs_f64(wait));
            return false;
        }
        true
    }

    // a tip built from widgets beside the item once it is due, placed by the size it measured last frame
    pub(crate) fn richTip(&mut self, state: &ItemState, add: impl FnOnce(&mut Self)) {
        if !self.tipDue(state) {
            return;
        }

        // the widget paints first and any plain tip it offered for cut text gives way to this one
        self.flushItem();

        self.m_gui.m_tip.m_show = None;

        let theme: Theme = self.m_gui.m_theme;
        let padding: f32 = theme.spacing.sm;
        let id: Id = state.m_id.with(TIP_KEY);
        let last: Vec2 = *self.state::<Vec2>(id);
        let rect: Rect = tipRect(
            state.m_rect,
            self.m_gui.m_input.pointer(),
            last,
            self.m_gui.m_screen,
            theme.spacing.lg,
            &theme.style,
        );
        let inner: Rect = Rect::new(rect.x + padding, rect.y + padding, theme.sizes.tip_width - padding * 2.0, rect.h);

        let layer: Layer = self.m_gui.m_painter.layer().max(Layer::Tooltips);
        let previous: Layer = self.m_gui.m_painter.setLayer(layer);
        // the first frame only measures so the tip never shows at a guessed size
        let shown: f32 = if last == Vec2::ZERO { 0.0 } else { 1.0 };
        let alpha: f32 = self.m_gui.m_painter.alpha();
        self.m_gui.m_painter.setAlpha(alpha * shown);
        let measured: Vec2 = self.surface(id, self.exit(Part::Tooltips, Exit::Cut), |ui| {
            ui.sheetScope(Part::Tooltips, id, rect, None, |ui| {
                let mark: Mark = ui.m_gui.m_painter.reserve();
                let content: Vec2 = ui.stackAt("tip", inner, Stack::vertical(), add).1;
                let size: Vec2 = content + Vec2::splat(padding * 2.0);
                ui.m_gui.m_painter.fillMark(mark, |painter| {
                    let back: Rect = Rect::fromPosSize(rect.pos(), size);
                    widgets::tipBox(painter, &theme, back);
                });
                size
            })
        });
        self.m_gui.m_painter.setAlpha(alpha);
        self.m_gui.m_painter.setLayer(previous);

        if measured != last {
            *self.state::<Vec2>(id) = measured;

            self.repaint();
        }
    }

    // a small box of lines beside a point that stays on screen, drawn over everything at once
    pub(crate) fn readout(&mut self, at: Vec2, lines: &[String]) {
        let skin: Style = self.theme().style;
        if lines.is_empty() {
            return;
        }

        let theme: Theme = *self.theme();
        let pad: f32 = theme.spacing.sm;
        let sizes: Vec<Vec2> = lines.iter().map(|line| self.measure(TextStyle::Small, line)).collect();
        let width: f32 = sizes.iter().map(|size| size.x).fold(0.0, f32::max) + pad * 2.0;
        let height: f32 = sizes.iter().map(|size| size.y).sum::<f32>() + pad * 2.0;
        let screen: Rect = self.m_gui.m_screen;
        let right: bool = at.x + pad + width <= screen.right();
        let x: f32 = if right {
            at.x + pad
        } else {
            at.x - pad - width
        };
        let panel: Rect = Rect::new(x, at.y, width, height);

        let previous: Layer = self.painter().setLayer(Layer::Tooltips);
        let ink: Color = self.color(Slot::Text);
        let painter: &mut Painter = self.painter();
        widgets::tipBox(painter, &theme, panel);

        let mut y: f32 = panel.y + pad;
        for (line, size) in lines.iter().zip(&sizes) {
            painter.text(Vec2::new(panel.x + pad, y - skin.touch.lift), Face::Sans, theme.fonts.small, line, ink);

            y += size.y;
        }
        self.painter().setLayer(previous);
    }

    // marks the drag of this item as carrying a value, a label follows the pointer until it lets go
    pub(crate) fn carry(&mut self, id: Id, value: Rc<dyn Any>, label: &str) {
        let dragging: bool = self.m_gui.m_input.button(PointerButton::Primary).m_dragging;
        if self.m_gui.m_active != Some(id) || !dragging {
            return;
        }

        // escape lets go of the item, not only of the value
        if self.m_gui.m_input.take(Shortcut::plain(Key::Escape)) {
            self.m_gui.m_active = None;
            self.m_gui.m_carried = None;
            return;
        }

        self.m_gui.m_carried = Some(Carried { m_value: value, m_source: id });

        self.setCursor(Cursor::Grabbing);

        if let Some(pointer) = self.m_gui.m_input.pointer() {
            self.readout(pointer, &[label.to_string()]);
        }
    }

    // the carried value of the asked type when it is let go over the rect, the rect lights while it hovers
    pub(crate) fn drop<T: Clone + 'static>(&mut self, id: Id, rect: Rect) -> Option<T> {
        let skin: Style = self.theme().style;
        let carried: &Carried = self.m_gui.m_carried.as_ref()?;
        let value: T = carried.m_value.downcast_ref::<T>()?.clone();
        let pointer: Vec2 = self.m_gui.m_input.pointer()?;
        if carried.m_source == id || !self.reaches(rect, pointer) {
            return None;
        }

        let border: f32 = self.theme().sizes.border;
        let accent: Color = self.color(Slot::Accent);
        self.painter().border(rect, border * skin.drop.edge, accent);

        if !self.m_gui.m_input.button(PointerButton::Primary).m_released {
            return None;
        }

        self.m_gui.m_carried = None;
        Some(value)
    }

    fn drawTip(&mut self) {
        let skin: Style = self.theme().style;
        let Some((text, anchor, layer)) = self.m_gui.m_tip.m_show.take() else {
            return;
        };

        let theme: Theme = self.m_gui.m_theme;
        let pad: Vec2 = Vec2::new(skin.tip.pad_x, skin.tip.pad_y);
        let style: TextStyle = TextStyle::Small;
        let size: f32 = style.size(&theme.fonts);
        let wrap: f32 = theme.sizes.tip_width;
        let measured: Vec2 = self.linesSize((style.face(), size), &text, wrap);
        let content: Vec2 = Vec2::new((measured.x + skin.tip.slack).min(wrap), measured.y + skin.tip.slack);
        let bounds: Vec2 = content + pad * 2.0;
        let rect: Rect =
            tipRect(anchor, self.m_gui.m_input.pointer(), bounds, self.m_gui.m_screen, theme.spacing.lg, &theme.style);

        let previous: Layer = self.m_gui.m_painter.setLayer(layer);
        let id: Id = Id::new((TIP_KEY, text.as_str()));
        self.surface(id, self.exit(Part::Tooltips, Exit::Cut), |ui| {
            ui.sheetScope(Part::Tooltips, id, rect, None, |ui| {
                let painter: &mut Painter = &mut ui.m_gui.m_painter;
                widgets::tipBox(painter, &theme, rect);

                let origin: Vec2 = rect.pos() + pad - Vec2::new(0.0, skin.touch.lift);
                ui.linesAt(origin, (style.face(), size), &text, wrap, theme.palette.get(Slot::Text));
            });
        });
        self.m_gui.m_painter.setLayer(previous);
    }

    pub(crate) fn finish(&mut self) {
        self.flushItem();

        while !self.m_regions.is_empty() {
            tracing::warn!("a scope was left open at frame end");

            self.closeRegion();
        }
        self.saveRegion(self.m_root.m_id, self.m_root.measured());

        let held: bool = self.m_gui.m_input.button(PointerButton::Primary).m_down;
        if !held {
            self.m_gui.m_carried = None;
        }
        self.m_gui.m_reveal = None;

        widgets::drawToasts(self);

        self.drawTip();

        self.fadeLost();

        if self.m_gui.m_moving {
            self.repaint();
        }
        self.m_popups = Popups::default();

        // an escape no popup, dialog or text field took closes the window in front on the next frame
        let front: Option<Id> = self.m_gui.frontWindow();
        self.m_gui.m_dismiss = front.filter(|_| self.m_gui.m_input.take(Shortcut::plain(Key::Escape)));
        if self.m_gui.m_dismiss.is_some() {
            self.repaint();
        }

        if self.m_gui.m_focus.settle(&self.m_gui.m_texts) {
            self.repaint();
        }

        let rows: bool = self.m_gui.m_focus.rows();
        let input: &mut Input = &mut self.m_gui.m_input;
        let forward: bool = input.take(Shortcut::plain(Key::Tab)) || rows && input.take(Shortcut::plain(Key::Down));
        let backward: bool =
            input.take(Shortcut::new(Key::Tab, Modifiers::SHIFT)) || rows && input.take(Shortcut::plain(Key::Up));
        if forward || backward {
            self.m_gui.m_focus.advance(backward);

            self.repaint();
        }

        let cursor: Cursor = self.m_gui.m_cursor;
        if cursor != self.m_gui.m_shownCursor {
            self.m_commands.cursor(self.m_window, cursor);

            self.m_gui.m_shownCursor = cursor;
        }
        self.m_gui.end();
    }

    // keeps what a region measured and asks for another frame when it changed so layout settles
    pub(crate) fn saveRegion(&mut self, id: Id, measured: Memory) {
        let memory: &mut Memory = self.m_gui.m_storage.get::<Memory>(id);
        if *memory == measured {
            return;
        }

        *memory = measured;

        self.repaint();
    }

    pub(crate) fn closeRegion(&mut self) -> Option<Region> {
        self.flushItem();

        let region: Region = self.m_regions.pop()?;
        self.saveRegion(region.m_id, region.measured());
        Some(region)
    }

    pub(crate) fn memory(&mut self, id: Id) -> Memory { *self.m_gui.m_storage.get::<Memory>(id) }

    pub(crate) fn tone(&mut self, tone: Tone) {
        if let Some(item) = self.item() {
            item.m_tone = tone;
        }
    }
}

// right of and below the pointer, or on its other side where that leaves the screen
fn tipRect(anchor: Rect, pointer: Option<Vec2>, size: Vec2, screen: Rect, offset: f32, skin: &Style) -> Rect {
    let at: Vec2 = pointer.unwrap_or(Vec2::new(anchor.x, anchor.bottom()));
    let side = |at: f32, size: f32, low: f32, high: f32| {
        if at + offset + size <= high - skin.tip.margin {
            return at + offset;
        }

        (at - size - skin.tip.margin).max(low + skin.tip.margin)
    };
    let x: f32 = side(at.x, size.x, screen.x, screen.right());
    let y: f32 = side(at.y, size.y, screen.y, screen.bottom());
    Rect::fromPosSize(Vec2::new(x, y), size)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::new(0.0, 0.0, 100.0, 100.0);
    const OFFSET: f32 = 10.0;

    #[test]
    fn tipsSitPastThePointerOrOnItsOtherSide() {
        let anchor: Rect = Rect::new(10.0, 10.0, 20.0, 10.0);
        let size: Vec2 = Vec2::new(30.0, 20.0);
        let below: Rect = tipRect(anchor, Some(Vec2::new(15.0, 15.0)), size, SCREEN, OFFSET, &Style::default());
        assert_eq!(below.pos(), Vec2::new(25.0, 25.0));

        let edge: Rect = tipRect(anchor, Some(Vec2::new(95.0, 15.0)), size, SCREEN, OFFSET, &Style::default());
        assert_eq!(edge.x, 61.0);

        let low: Rect = Rect::new(10.0, 80.0, 20.0, 10.0);
        let above: Rect = tipRect(low, Some(Vec2::new(15.0, 85.0)), size, SCREEN, OFFSET, &Style::default());
        assert_eq!(above.y, 61.0);
    }
}
