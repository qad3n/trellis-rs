use super::tree::{self, Cut, Span};
use super::{Action, Carry, Dock, View, geometry};
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::host::{Commands, Cursor, Modifiers, PointerButton, WindowKey};
use crate::input::{Key, Shortcut};
use crate::layout::Stack as Flow;
use crate::paint::{Mark, Painter};
use crate::response::{ItemState, Sense};
use crate::theme::{Slot, Space, Theme};
use crate::widgets::{Look, Shift, Tab, crossRect, keyedTip};
use std::borrow::Cow;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod text {
    pub const POP: &str = "Open in own window";
    pub const BACK: &str = "Dock back";
    pub const CLOSE: &str = "Close";
    pub const RESET: &str = "Reset layout";
    pub const SPLIT: &str = "Drag to resize the panels on both sides";
    pub const WINDOW_KEYS: &str = "Ctrl+W or a middle click closes this view";
    pub const KEYS: &str = "Ctrl+Tab shows the next tab, Ctrl+W or a middle click closes this one, drag to move it";
}

// the tabs one strip shows, key names the stack for the band id
struct Tabs<'a> {
    m_tabs: &'a [String],
    m_active: usize,
    m_key: u32,
    m_popped: bool,
}

impl tree::Stack {
    fn tabs(&self, key: u32, popped: bool) -> Tabs<'_> {
        Tabs { m_tabs: &self.tabs, m_active: self.active, m_key: key, m_popped: popped }
    }
}

// what one tab strip reported this frame
struct Strip {
    m_select: Option<usize>,
    m_drag: Option<usize>,
    // where the tab dragged along its own strip belongs now
    m_slot: Option<usize>,
}

// what a strip draws from: the dock's id, its views and the view a drag carries
struct Source<'a> {
    m_dock: Id,
    m_views: &'a [View],
    m_carried: Option<&'a str>,
}

// the width of every tab of a strip, none for a tab whose view is gone
fn widths(ui: &mut Ui<'_>, views: &[View], tabs: &Tabs<'_>) -> Vec<f32> {
    tabs.m_tabs
        .iter()
        .map(|name| {
            let Some(view) = views.iter().find(|view| view.m_id == *name) else {
                return 0.0;
            };

            ui.tabWidth(&tabOf(view))
        })
        .collect()
}

fn tabOf(view: &View) -> Tab<'_> {
    Tab::new(&view.m_title, &view.m_tip).withIcon(view.m_icon).withDirty(view.m_dirty).withClose()
}

// the tabs of one stack
fn strip(ui: &mut Ui<'_>, source: &Source<'_>, tabs: Tabs<'_>, rect: Rect, actions: &mut Vec<Action>) -> Strip {
    let (dock, views): (Id, &[View]) = (source.m_dock, source.m_views);
    let theme: Theme = *ui.theme();

    let joint: Option<Mark> = ui.tabStrip(rect);

    let widths: Vec<f32> = widths(ui, views, &tabs);
    let shift: Shift = ui.tabSlide(dock.with(("slide", tabs.m_key)), &widths, tabs.m_active, rect);
    ui.painter().pushClip(shift.m_room);

    let middle: bool = ui.events().button(PointerButton::Middle).m_pressed;
    let ids: Vec<Id> = tabs.m_tabs.iter().map(|name| dock.with(("tab", name.as_str()))).collect();
    let (mut select, mut drag): (Option<usize>, Option<usize>) = (ui.tabKeys(&ids, tabs.m_active), None);
    let mut x: f32 = shift.m_room.x - shift.m_offset;
    let mut chosen: Option<Rect> = None;
    let popped: bool = tabs.m_popped;
    // a tab dragged along its own strip sits after every other tab whose middle the pointer has passed
    let along: Option<f32> = ui.events().pointer().filter(|pointer| rect.contains(*pointer)).map(|pointer| pointer.x);
    let carried: Option<&str> = source.m_carried.filter(|view| tabs.m_tabs.iter().any(|name| name == view));
    let mut passed: usize = 0;
    for (index, name) in tabs.m_tabs.iter().enumerate() {
        let Some(view) = views.iter().find(|view| view.m_id == *name) else {
            continue;
        };

        let tab: Tab<'_> = tabOf(view);
        let cell: Rect = Rect::new(x, rect.y, widths[index], rect.h);
        x = cell.right();
        if carried != Some(name.as_str()) && along.is_some_and(|along| cell.center().x < along) {
            passed += 1;
        }

        let id: Id = ids[index];
        let close: ItemState = ui.interact(id.with("close"), crossRect(&theme, cell), Sense::click());
        let selected: bool = index == tabs.m_active;
        let state: ItemState = ui.tabSense(id, cell, selected, Sense::drag());
        if state.m_clicked || state.m_dragStarted {
            select = Some(index);
        }

        if state.m_dragStarted && !popped {
            drag = Some(index);
        }

        if close.m_clicked || (middle && state.m_hovered) {
            actions.push(Action::Close(name.clone()));
        }

        if selected {
            chosen = Some(cell);
        }

        ui.paintTab(&state, &tab, selected, Some(&close));

        let tip: Cow<'_, str> = keyedTip(
            &state,
            &view.m_tip,
            if popped {
                text::WINDOW_KEYS
            } else {
                text::KEYS
            },
        );
        ui.add(state, Look::None)
            .note(Role::Tab, &view.m_title, selected)
            .tip(&tip)
            .contextMenu(|ui| tabMenu(ui, name, popped, actions));
    }
    if let Some(cell) = chosen {
        ui.tabMarker(dock.with(("strip", tabs.m_key)), rect.pos(), cell);
    }
    ui.painter().popClip();

    ui.tabJoint(dock.with(("strip", tabs.m_key)), joint, rect, chosen);

    let slot: Option<usize> = carried.and(along).map(|_| passed);
    Strip { m_select: select, m_drag: drag, m_slot: slot }
}

fn tabMenu(ui: &mut Ui<'_>, view: &str, popped: bool, actions: &mut Vec<Action>) {
    if popped {
        if ui.menuItem(text::BACK, "").tip("Put this view back in the main window").clicked() {
            actions.push(Action::DockBack(view.to_string()));
        }
    } else {
        if ui.menuItem(text::POP, "").tip("Move this view into a window of its own").clicked() {
            actions.push(Action::PopOut(view.to_string()));
        }
    }

    if ui.menuItem(text::CLOSE, "").tip("Hide this view, the View menu brings it back").clicked() {
        actions.push(Action::Close(view.to_string()));
    }
}

// a view's own interface clipped to its rect, its ids follow the view wherever it is docked, and a tab switch
// in the stack fades the view it left out below it
fn content(ui: &mut Ui<'_>, stack: Id, view: &str, rect: Rect, body: &mut impl FnMut(&mut Ui<'_>, &str)) {
    let theme: Theme = *ui.theme();
    // texture covers the panel fill
    let woven: bool = !theme.style.texture.rows.empty();
    let ground: Option<Color> = ui.ground(woven.then(|| theme.palette.get(Slot::Window)));

    ui.painter().pushClip(rect);
    ui.page(stack, view, |ui| {
        ui.id(("dock view", view), |ui| {
            ui.stackAt("view", rect, Flow::vertical().withPadding(Space::Sm), |ui| body(ui, view));
        });
    });
    ui.painter().popClip();

    ui.ground(ground);
}

impl Dock {
    // draws the whole dock in the room left in the current scope, or the one view of a popped out window,
    // the body draws each visible view by id and the rect of an empty centre comes back for an empty state
    pub fn show(&mut self, ui: &mut Ui<'_>, mut body: impl FnMut(&mut Ui<'_>, &str)) -> Option<Rect> {
        let window: WindowKey = ui.windowKey();
        if let Some(index) = self.m_windows.iter().position(|(key, _)| *key == window) {
            self.showPopped(ui, index, &mut body);

            self.shareInput(ui);

            self.apply(ui);
            return None;
        }

        self.m_window = Some(window);

        ui.abut();

        let available: Rect = ui.available();
        let area: Rect = ui.place(available.size());
        let resized: bool = self.m_area != area;
        let real: bool = area.w > 0.0 && area.h > 0.0;
        if self.m_sized && resized && real {
            self.fit(area);
        }

        self.m_area = area;

        if !self.m_sized && real {
            self.build();

            self.m_sized = true;
        }

        let least: f32 = ui.theme().sizes.pane;

        self.m_stacks.clear();

        self.m_spans.clear();

        self.m_root.layout(area, least, &mut self.m_stacks, &mut self.m_spans);

        self.keys(ui);

        let hot: Option<usize> = self.splitters(ui);

        self.glide(ui, resized);

        let mut empty: Option<Rect> = None;
        for index in 0..self.m_stacks.len() {
            let (id, rect): (u32, Rect) = self.m_stacks[index];
            empty = empty.or(self.drawStack(ui, id, rect, &mut body));
        }
        self.paintSplitters(ui, hot);

        self.focus(ui);

        self.drawDrag(ui);

        self.shareInput(ui);

        self.apply(ui);
        empty
    }

    // views may show values another window changes
    fn shareInput(&self, ui: &mut Ui<'_>) {
        if !self.m_windows.is_empty() && ui.events().busy() {
            ui.commands().redrawAll();
        }
    }

    // the view menu half: every view with a check that shows or hides it, then a reset
    pub fn menu(&mut self, ui: &mut Ui<'_>) {
        let mut toggled: Option<usize> = None;
        for (index, view) in self.m_views.iter().enumerate() {
            let mut shown: bool = self.shown(&view.m_id);
            if ui.menuCheck(&mut shown, &view.m_title, "").tip(&view.m_tip).clicked() {
                toggled = Some(index);
            }
        }
        ui.separator();

        let reset: bool = ui.menuItem(text::RESET, "").tip("Put every panel back where it started").clicked();

        if let Some(index) = toggled {
            let id: String = self.m_views[index].m_id.clone();
            self.toggle(&id, ui.commands());
        }

        if reset {
            self.reset(ui.commands());
        }
    }

    fn drawStack(
        &mut self,
        ui: &mut Ui<'_>,
        id: u32,
        rect: Rect,
        body: &mut impl FnMut(&mut Ui<'_>, &str),
    ) -> Option<Rect> {
        let theme: Theme = *ui.theme();
        let band: Rect = Rect::new(rect.x, rect.y, rect.w, theme.style.tabs.band(theme.sizes.title_band));
        let inner: Rect = Rect::new(rect.x, band.bottom(), rect.w, (rect.h - band.h).max(0.0));

        ui.painter().rect(rect, theme.palette.get(Slot::Panel));
        ui.cloth(rect);

        let stack: &tree::Stack = self.m_root.stack(id)?;
        let source: Source<'_> = Source {
            m_dock: self.m_id,
            m_views: &self.m_views,
            m_carried: self.m_drag.as_ref().map(|carry| carry.m_view.as_str()),
        };
        let strip: Strip = strip(ui, &source, stack.tabs(id, false), band, &mut self.m_actions);
        let empty: Option<Rect> = match stack.current() {
            Some(view) => {
                content(ui, self.m_id.with(("page", id)), view, inner, body);
                None
            }

            None => stack.central.then_some(inner),
        };

        let dragged: Option<Carry> = strip.m_drag.and_then(|index| {
            stack.tabs.get(index).map(|view| Carry { m_view: view.clone(), m_stack: id, m_index: index })
        });
        self.take(ui, id, &strip, dragged);
        empty
    }

    // a popped out window shows its one view under a single tab
    fn showPopped(&mut self, ui: &mut Ui<'_>, index: usize, body: &mut impl FnMut(&mut Ui<'_>, &str)) {
        let theme: Theme = *ui.theme();
        let screen: Rect = ui.screen();
        let band: Rect = Rect::new(screen.x, screen.y, screen.w, theme.style.tabs.band(theme.sizes.title_band));
        let inner: Rect = Rect::new(screen.x, band.bottom(), screen.w, (screen.h - band.h).max(0.0));

        ui.painter().rect(screen, theme.palette.get(Slot::Panel));
        ui.cloth(screen);

        let view: &String = &self.m_windows[index].1;
        if ui.eventsMut().take(Shortcut::new(Key::Char('w'), Modifiers::CTRL)) {
            self.m_actions.push(Action::Close(view.clone()));
        }

        let source: Source<'_> = Source { m_dock: self.m_id, m_views: &self.m_views, m_carried: None };
        strip(
            ui,
            &source,
            Tabs { m_tabs: std::slice::from_ref(view), m_active: 0, m_key: 0, m_popped: true },
            band,
            &mut self.m_actions,
        );
        content(ui, self.m_id.with("popped"), view, inner, body);
    }

    // applies a tab click or a drag start from a strip
    fn take(&mut self, ui: &mut Ui<'_>, id: u32, strip: &Strip, dragged: Option<Carry>) {
        if let Some(index) = strip.m_select {
            if let Some(stack) = self.stackMut(id) {
                stack.active = index;
            }
            self.m_focus = Some(id);

            ui.repaint();
        }

        if dragged.is_some() {
            self.m_drag = dragged;
        }

        let carried: Option<String> = strip.m_slot.and(self.m_drag.as_ref()).map(|carry| carry.m_view.clone());
        let Some((view, slot)) = carried.zip(strip.m_slot) else {
            return;
        };

        let moved: bool = self.stackMut(id).is_some_and(|stack| {
            let before: Option<usize> = stack.tabs.iter().position(|tab| *tab == view);

            stack.shift(&view, slot);
            before != Some(slot)
        });
        if moved {
            ui.repaint();
        }
    }

    // a docked view glides to its new place, while the hand or the window resizes it follows at once
    fn glide(&mut self, ui: &mut Ui<'_>, resized: bool) {
        let held: bool = resized || ui.events().button(PointerButton::Primary).m_down;
        let anchor: Vec2 = self.m_area.pos();
        for (id, rect) in &mut self.m_stacks {
            *rect = ui.anchored(self.m_id.with(("place", *id)), anchor, *rect, held);
        }
    }

    // split handles take input before the stacks so a drag near an edge resizes
    fn splitters(&mut self, ui: &mut Ui<'_>) -> Option<usize> {
        let theme: Theme = *ui.theme();
        let mut hot: Option<usize> = None;
        for index in 0..self.m_spans.len() {
            let span: Span = self.m_spans[index];
            let handle: Rect = geometry::handle(&span, theme.sizes.grip);
            let state: ItemState = ui.interact(self.m_id.with(("split", span.m_index)), handle, Sense::drag());
            ui.note(&state, Role::Splitter, "", false, Some(text::SPLIT));
            if !(state.m_hovered || state.m_dragged) {
                continue;
            }

            hot = Some(index);
            let cursor: Cursor = match span.m_cut {
                Cut::Columns => Cursor::ResizeColumn,
                Cut::Rows => Cursor::ResizeRow,
            };
            ui.setCursor(cursor);

            let Some(pointer) = ui.events().pointer().filter(|_| state.m_dragged) else {
                continue;
            };

            let extent: f32 = span.m_cut.extent(span.m_area.size());
            let ratio: f32 = geometry::held(geometry::ratioAt(&span, pointer), extent, span.m_least);
            self.m_root.setRatio(span.m_index, ratio);

            self.m_arranged = None;

            ui.repaint();
        }
        hot
    }

    fn paintSplitters(&self, ui: &mut Ui<'_>, hot: Option<usize>) {
        let theme: Theme = *ui.theme();
        let (rest, lit): (Color, Color) = (theme.palette.get(Slot::Border), theme.palette.get(Slot::Accent));
        for (index, span) in self.m_spans.iter().enumerate() {
            let light: f32 = ui.light(self.m_id.with(("split", span.m_index)), hot == Some(index));
            let (color, area): (Color, Rect) = (rest.lerp(lit, light), span.m_area);
            let painter: &mut Painter = ui.painter();
            match span.m_cut {
                Cut::Columns => painter.vline(span.m_at, area.y, area.bottom(), theme.sizes.border, color),
                Cut::Rows => painter.hline(area.x, area.right(), span.m_at, theme.sizes.border, color),
            }
        }
    }

    // ctrl tab cycles the tabs of the stack used last, shift goes back, ctrl w closes the one in front
    fn keys(&mut self, ui: &mut Ui<'_>) {
        let forward: bool = ui.eventsMut().take(Shortcut::new(Key::Tab, Modifiers::CTRL));
        let back: bool = ui.eventsMut().take(Shortcut::new(Key::Tab, Modifiers::CTRL.with(Modifiers::SHIFT)));
        let close: bool = ui.eventsMut().take(Shortcut::new(Key::Char('w'), Modifiers::CTRL));
        if !forward && !back && !close {
            return;
        }

        let target: Option<u32> = self.m_focus.filter(|id| self.stack(*id).is_some()).or_else(|| self.m_root.central());
        let front: Option<String> =
            target.and_then(|id| self.stack(id)).and_then(|stack| stack.current()).map(str::to_owned);
        if let Some(view) = front.filter(|_| close) {
            self.m_actions.push(Action::Close(view));
            return;
        }

        if let Some(stack) = target.and_then(|id| self.stackMut(id)).filter(|_| forward || back) {
            stack.cycle(back);

            ui.repaint();
        }
    }

    // a press anywhere in a stack makes it the one ctrl tab cycles
    fn focus(&mut self, ui: &mut Ui<'_>) {
        let pressed: bool = ui.events().button(PointerButton::Primary).m_pressed;
        let Some(pointer) = ui.events().pointer().filter(|_| pressed) else {
            return;
        };

        let hit: Option<u32> = self.m_stacks.iter().find(|(_, rect)| rect.contains(pointer)).map(|(id, _)| *id);
        if hit.is_some() {
            self.m_focus = hit;
        }
    }

    fn apply(&mut self, ui: &mut Ui<'_>) {
        if self.m_actions.is_empty() {
            return;
        }

        for action in std::mem::take(&mut self.m_actions) {
            let commands: &mut Commands = ui.commands();
            match action {
                Action::Close(view) => self.detach(&view, commands),
                Action::PopOut(view) => self.popOut(&view, commands),
                Action::DockBack(view) => {
                    self.detach(&view, commands);

                    self.place(&view);
                }

                Action::Land(view, drop) => self.land(&view, drop, commands),
            }
        }
        ui.repaint();
    }
}
