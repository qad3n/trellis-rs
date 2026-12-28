use crate::context::Id;
use crate::error::GuiError;
use crate::host::{Commands, WindowKey, WindowSpec};
use saved::{FORMAT, Saved};
pub use tree::Home;
use tree::{Drop, Node, Side, Span, Stack};
use trellis_core::math::Rect;
use trellis_render::Sprite;

mod drag;
mod draw;
mod geometry;
mod saved;
mod tree;

mod defaults {
    // the room the first layout is shaped for before the dock learns its real size
    pub const AREA_WIDTH: f32 = 1280.0;
    pub const AREA_HEIGHT: f32 = 800.0;
    // width or height a side view asks for when it names none
    pub const SIZE: f32 = 280.0;
    // most of the dock an edge drop takes
    pub const EDGE_SHARE: f32 = 0.33;
    // a view popped out into its own system window
    pub const WINDOW_WIDTH: u32 = 640;
    pub const WINDOW_HEIGHT: u32 = 480;
}

// one panel the dock can place, named by an id that stays the same between runs
#[derive(Clone, Debug)]
pub struct View {
    pub m_id: String,
    pub m_title: String,
    pub m_tip: String,
    pub m_icon: Option<Sprite>,
    pub m_home: Home,
    pub m_size: f32,
    pub m_shown: bool,
    pub m_dirty: bool,
}

impl View {
    pub fn new(id: &str, title: &str) -> Self {
        Self {
            m_id: id.to_string(),
            m_title: title.to_string(),
            m_tip: String::new(),
            m_icon: None,
            m_home: Home::Centre,
            m_size: defaults::SIZE,
            m_shown: true,
            m_dirty: false,
        }
    }

    pub fn withTip(mut self, tip: &str) -> Self {
        self.m_tip = tip.to_string();
        self
    }

    pub fn withIcon(mut self, icon: Sprite) -> Self {
        self.m_icon = Some(icon);
        self
    }

    // where it docks first and its width, or height at the bottom, in logical pixels
    pub fn withHome(mut self, home: Home, size: f32) -> Self {
        self.m_home = home;
        self.m_size = size;
        self
    }

    // false keeps it closed until someone opens it from the view menu
    pub fn withShown(mut self, shown: bool) -> Self {
        self.m_shown = shown;
        self
    }
}

// a change asked for during the frame, applied once every stack is drawn
#[derive(Clone, Debug)]
enum Action {
    Close(String),
    PopOut(String),
    DockBack(String),
    Land(String, Drop),
}

// the tabs, splits and system windows one editor window arranges its views in
pub struct Dock {
    m_id: Id,
    m_views: Vec<View>,
    m_root: Node,
    m_windows: Vec<(WindowKey, String)>,
    m_pending: Vec<String>,
    m_last: Vec<(String, u32)>,
    m_next: u32,
    m_area: Rect,
    m_sized: bool,
    m_drag: Option<String>,
    m_focus: Option<u32>,
    m_stacks: Vec<(u32, Rect)>,
    m_spans: Vec<Span>,
    m_actions: Vec<Action>,
}

impl Dock {
    pub fn new(name: &str, views: Vec<View>) -> Self {
        let mut dock: Self = Self {
            m_id: Id::new(("dock", name)),
            m_views: views,
            m_root: Node::default(),
            m_windows: Vec::new(),
            m_pending: Vec::new(),
            m_last: Vec::new(),
            m_next: 1,
            m_area: Rect::new(0.0, 0.0, defaults::AREA_WIDTH, defaults::AREA_HEIGHT),
            m_sized: false,
            m_drag: None,
            m_focus: None,
            m_stacks: Vec::new(),
            m_spans: Vec::new(),
            m_actions: Vec::new(),
        };
        dock.build();
        dock
    }

    pub fn views(&self) -> &[View] { &self.m_views }

    // takes a new list of views, a view no longer listed closes and a new one waits closed until it is opened
    pub fn setViews(&mut self, views: Vec<View>, commands: &mut Commands) {
        let gone: Vec<String> = self
            .m_views
            .iter()
            .filter(|view| !views.iter().any(|kept| kept.m_id == view.m_id))
            .map(|view| view.m_id.clone())
            .collect();
        for id in &gone {
            self.detach(id, commands);

            self.m_last.retain(|(name, _)| name != id);
        }

        self.m_views = views;
    }

    // the unsaved dot on a view's tab
    pub fn setDirty(&mut self, id: &str, dirty: bool) {
        if let Some(view) = self.m_views.iter_mut().find(|view| view.m_id == id) {
            view.m_dirty = dirty;
        }
    }

    // docked or in a window of its own
    pub fn shown(&self, id: &str) -> bool {
        self.holder(id).is_some()
            || self.m_windows.iter().any(|(_, view)| view == id)
            || self.m_pending.iter().any(|view| view == id)
    }

    // shows a closed view where it was last, or at its home
    pub fn open(&mut self, id: &str) {
        if !self.shown(id) {
            self.place(id);
        }

        if let Some(stack) = self.holder(id).and_then(|holder| self.stackMut(holder)) {
            stack.show(id);
        }
    }

    pub fn close(&mut self, id: &str, commands: &mut Commands) { self.detach(id, commands); }

    // the view on top of the stack last clicked, or of the centre stack
    pub fn current(&self) -> Option<&str> {
        let id: u32 = self.m_focus.filter(|id| self.stack(*id).is_some()).or_else(|| self.m_root.central())?;
        self.stack(id)?.current()
    }

    // true when the window shows a view popped out of this dock
    pub fn owns(&self, window: WindowKey) -> bool { self.m_windows.iter().any(|(key, _)| *key == window) }

    // every system window a popped out view has, for closing them with the dock's own window
    pub fn windows(&self) -> Vec<WindowKey> { self.m_windows.iter().map(|(key, _)| *key).collect() }

    pub fn toggle(&mut self, id: &str, commands: &mut Commands) {
        if self.shown(id) {
            self.close(id, commands);
        } else {
            self.open(id);
        }
    }

    // closes popped out windows and puts every view back where it started
    pub fn reset(&mut self, commands: &mut Commands) {
        for (key, _) in self.m_windows.drain(..) {
            commands.close(key);
        }
        self.m_pending.clear();

        self.build();
    }

    // opens the system windows a loaded layout had, call it from the app start
    pub fn start(&mut self, commands: &mut Commands) {
        for view in std::mem::take(&mut self.m_pending) {
            self.popOut(&view, commands);
        }
    }

    // a popped out window was closed by the system, its view docks back, false when the window was not one
    pub fn closed(&mut self, window: WindowKey) -> bool {
        let Some(index) = self.m_windows.iter().position(|(key, _)| *key == window) else {
            return false;
        };

        let (_, view): (WindowKey, String) = self.m_windows.remove(index);
        self.place(&view);
        true
    }

    pub fn save(&self) -> Result<String, GuiError> {
        let mut windows: Vec<String> = self.m_windows.iter().map(|(_, view)| view.clone()).collect();
        windows.extend(self.m_pending.iter().cloned());
        let hidden: Vec<String> =
            self.m_views.iter().filter(|view| !self.shown(&view.m_id)).map(|view| view.m_id.clone()).collect();
        let area: Option<[f32; 4]> = saved::rect([self.m_area.x, self.m_area.y, self.m_area.w, self.m_area.h])
            .map(|area| [area.x, area.y, area.w, area.h]);
        Saved { format: FORMAT, area, windows, hidden, root: self.m_root.clone() }.toToml()
    }

    // takes a saved layout, unknown views drop with a log line and new views go home, a bad layout leaves the dock as it was
    pub fn load(&mut self, text: &str) -> Result<(), GuiError> {
        let views: &[View] = &self.m_views;
        let known = |id: &str| views.iter().any(|view| view.m_id == id);
        let saved: Saved = Saved::parse(text)?.clean(&known)?;

        self.m_root = saved.root;
        // the first frame anchors side panels from this area to the real one
        self.m_area = saved.area.and_then(saved::rect).unwrap_or_default();
        self.m_pending = saved.windows;

        self.m_last.clear();

        self.m_drag = None;
        self.m_focus = None;
        self.m_sized = true;

        let mut highest: u32 = 0;
        self.m_root.visit(&mut |stack| highest = highest.max(stack.id));

        self.m_next = highest + 1;

        let fresh: Vec<String> = self
            .m_views
            .iter()
            .filter(|view| view.m_shown && !self.shown(&view.m_id) && !saved.hidden.contains(&view.m_id))
            .map(|view| view.m_id.clone())
            .collect();
        for view in fresh {
            self.place(&view);
        }
        Ok(())
    }

    fn view(&self, id: &str) -> Option<&View> { self.m_views.iter().find(|view| view.m_id == id) }

    fn nextId(&mut self) -> u32 {
        let id: u32 = self.m_next;

        self.m_next += 1;
        id
    }

    fn stack(&self, id: u32) -> Option<&Stack> { self.m_root.stack(id) }

    fn stackMut(&mut self, id: u32) -> Option<&mut Stack> { self.m_root.stackMut(id) }

    fn holder(&self, view: &str) -> Option<u32> { self.m_root.holder(view) }

    // the default arrangement: left and right run full height, the bottom sits under the centre
    fn build(&mut self) {
        self.m_next = 1;

        self.m_last.clear();

        self.m_drag = None;

        let mut centre: Stack = Stack::new(self.nextId(), Some(Home::Centre));
        centre.central = true;
        centre.tabs = self.members(Home::Centre);
        self.m_root = Node::Stack(centre);

        let area: Rect = self.m_area;
        let left: f32 = self.homeSize(Home::Left).unwrap_or(0.0);
        let shapes: [(Home, Side, f32); 3] = [
            (Home::Bottom, Side::Bottom, area.h),
            (Home::Right, Side::Right, area.w - left),
            (Home::Left, Side::Left, area.w),
        ];
        for (home, side, extent) in shapes {
            let Some(size) = self.homeSize(home) else {
                continue;
            };

            let mut stack: Stack = Stack::new(self.nextId(), Some(home));
            stack.tabs = self.members(home);

            self.m_root.wrap(side, stack, size / extent.max(1.0));
        }
    }

    fn members(&self, home: Home) -> Vec<String> {
        self.m_views.iter().filter(|view| view.m_shown && view.m_home == home).map(|view| view.m_id.clone()).collect()
    }

    // the largest size the shown views of a home ask for, None when it has none
    fn homeSize(&self, home: Home) -> Option<f32> {
        self.m_views.iter().filter(|view| view.m_shown && view.m_home == home).map(|view| view.m_size).reduce(f32::max)
    }

    // the share of the dock a view takes when it docks against an edge
    fn share(&self, view: &str, side: Side) -> f32 {
        let size: f32 = self.view(view).map_or(defaults::SIZE, |view| view.m_size);
        let extent: f32 = match side {
            Side::Left | Side::Right => self.m_area.w,
            Side::Top | Side::Bottom => self.m_area.h,
        };
        size / extent.max(1.0)
    }

    // the share an edge drop previews and lands with
    fn edgeShare(&self, view: &str, side: Side) -> f32 { self.share(view, side).min(defaults::EDGE_SHARE) }

    // puts a view in the stack it left last, else with its home stack, else against its home edge
    fn place(&mut self, view: &str) {
        let Some(home) = self.view(view).map(|known| known.m_home) else {
            tracing::warn!(view, "dock asked to place a view it does not have");
            return;
        };

        let last: Option<u32> = self.m_last.iter().find(|(name, _)| name == view).map(|(_, id)| *id);

        self.m_last.retain(|(name, _)| name != view);

        // a page never lands back in a side panel's home stack, so the centre is where pages open
        let kept = |stack: &Stack| home != Home::Centre || stack.home.is_none_or(|own| own == Home::Centre);
        let target: Option<u32> = last.filter(|id| self.stack(*id).is_some_and(kept)).or_else(|| match home {
            Home::Centre => self.m_root.central(),
            _ => self.m_root.find(&|stack| stack.home == Some(home)).map(|stack| stack.id),
        });
        if let Some(stack) = target.and_then(|id| self.stackMut(id)) {
            stack.add(view);
            return;
        }

        let Some(side) = home.side() else {
            tracing::warn!(view, "dock has no centre stack");
            return;
        };

        let mut stack: Stack = Stack::new(self.nextId(), Some(home));
        stack.add(view);

        let share: f32 = self.share(view, side);
        self.m_root.wrap(side, stack, share);
    }

    // takes a view out of wherever it is and remembers its stack for a later open
    fn detach(&mut self, view: &str, commands: &mut Commands) {
        if let Some(id) = self.m_root.holder(view) {
            self.m_last.retain(|(name, _)| name != view);
            self.m_last.push((view.to_string(), id));
        }

        if self.m_root.remove(view) {
            return;
        }

        self.m_pending.retain(|pending| pending != view);
        if let Some(index) = self.m_windows.iter().position(|(_, name)| name == view) {
            let (key, _): (WindowKey, String) = self.m_windows.remove(index);
            commands.close(key);
        }
    }

    fn popOut(&mut self, view: &str, commands: &mut Commands) {
        let Some(title) = self.view(view).map(|known| known.m_title.clone()) else {
            return;
        };

        self.detach(view, commands);
        let spec: WindowSpec = WindowSpec {
            m_title: title,
            m_width: defaults::WINDOW_WIDTH,
            m_height: defaults::WINDOW_HEIGHT,
            ..WindowSpec::default()
        };
        let key: WindowKey = commands.open(spec);
        self.m_windows.push((key, view.to_string()));
    }

    // where a dragged tab lands, a drop that changes nothing or misses the dock is skipped
    fn land(&mut self, view: &str, drop: Drop, commands: &mut Commands) {
        let from: Option<u32> = self.holder(view);
        let lone: bool = from.and_then(|id| self.stack(id)).is_some_and(|stack| stack.tabs.len() == 1);
        let idle: bool = match drop {
            Drop::Join(target) => from == Some(target),
            Drop::Split(target, _) => from == Some(target) && lone,
            Drop::Outside => true,
            Drop::Edge(_) => false,
        };
        if idle {
            if let Some(stack) = from.and_then(|id| self.stackMut(id)) {
                stack.show(view);
            }
            return;
        }

        match drop {
            Drop::Join(target) => {
                self.detach(view, commands);

                match self.stackMut(target) {
                    Some(stack) => stack.add(view),
                    None => self.place(view),
                }
            }

            Drop::Split(target, side) => {
                self.detach(view, commands);

                let mut stack: Stack = Stack::new(self.nextId(), None);
                stack.add(view);

                let half: f32 = 0.5;
                if self.m_root.split(target, side, stack, half).is_err() {
                    self.place(view);
                }
            }

            Drop::Edge(side) => {
                self.detach(view, commands);

                let mut stack: Stack = Stack::new(self.nextId(), None);
                stack.add(view);

                let share: f32 = self.edgeShare(view, side);
                self.m_root.wrap(side, stack, share);
            }

            Drop::Outside => {}
        }
        self.m_focus = self.holder(view);
    }
}
