use super::geometry::Layout;
use super::page::{MenuView, Stage};
use super::press::press;
use super::scroll::layout::bar;
use super::scroll::{Scroller, whole};
use super::switch::{Switch, Wave};
use super::{Menu, MenuTab};
use crate::context::{Id, Ui};
use crate::layout::Stack;
use crate::motion::{Clock, Fade};
use crate::paint::{Tape, Touch};
use crate::theme::{Control, Slot, Theme};
use crate::widgets::frame;
use layout::{side, subs};
use trellis_core::Vec2;
use trellis_core::math::{Rect, lerp};

mod layout {
    // light left on the content behind a popup
    pub const DIM: f32 = 0.72;

    pub mod side {
        pub const TOP: f32 = 4.0;
        pub const HEIGHT: f32 = 32.0;
        pub const GAP: f32 = 2.0;
        pub const ACCENT: f32 = 3.0;
        pub const INSET: f32 = 4.0;
    }

    pub mod subs {
        pub const HEIGHT: f32 = 28.0;
        pub const GAP: f32 = 12.0;
        pub const ACCENT: f32 = 2.0;
        // least width change that snaps the accent
        pub const EPSILON: f32 = 0.5;
    }
}

// what one tab keeps while others show
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TabState {
    pub(crate) m_sub: usize,
    m_switch: Switch,
    m_scroll: Scroller,
    // width of the sub tab bar
    m_width: f32,
}

// one tab to draw this frame
#[derive(Clone, Copy, Debug)]
struct Scene {
    m_tab: usize,
    m_light: f32,
    // false for a tab on its way out
    m_live: bool,
}

impl Menu {
    pub(crate) fn body(
        &mut self,
        ui: &mut Ui<'_>,
        tabs: &[MenuTab<'_>],
        light: f32,
        add: &mut impl FnMut(&mut Ui<'_>, &mut MenuView<'_>),
    ) {
        let layout: Layout = Layout::new(self.m_frame.m_rect);
        let clock: Clock = *ui.clock();

        self.sidebar(ui, tabs, &layout);

        let tape: Tape = ui.painter().startTape();
        let theme: Theme = *ui.theme();
        frame(ui.painter(), &theme, layout.m_panel, theme.panelFill(), theme.palette.get(Slot::Border));

        let popups: usize = ui.m_gui.m_popupRects.len();
        let shut: bool = !self.m_open || std::mem::take(&mut self.m_shut);
        let closing: bool = std::mem::replace(&mut ui.m_popups.m_close, shut);
        let tab: usize = self.m_tab;
        if let Some((old, fade)) = self.m_switch.outgoing(tab, &clock).filter(|(old, _)| *old < tabs.len()) {
            let scene: Scene = Scene { m_tab: old, m_light: fade, m_live: false };
            ui.sealed(true, |ui| self.scene(ui, tabs, &layout, scene, light, add));
        }

        let scene: Scene = Scene { m_tab: tab, m_light: self.m_switch.incoming(&clock), m_live: true };
        self.scene(ui, tabs, &layout, scene, light, add);

        ui.m_popups.m_close = closing;
        self.m_floating = ui.m_gui.m_popupRects.len() > popups;

        let dark: f32 = Fade::cut(&mut self.m_shade, self.m_floating, &clock) * self.m_dim;

        ui.m_gui.m_moving |= !self.m_shade.rest() || !self.m_switch.rest();

        let shade: f32 = lerp(1.0, layout::DIM, dark.clamp(0.0, 1.0));
        ui.painter().retouch(&tape, &Touch { m_shade: shade, ..Touch::default() });
    }

    fn sidebar(&mut self, ui: &mut Ui<'_>, tabs: &[MenuTab<'_>], layout: &Layout) {
        let theme: Theme = *ui.theme();
        let column: Rect = layout.m_tabs;

        ui.painter().rect(layout.m_sidebar, theme.sidebarFill());
        ui.painter().pushClip(column);

        let cell = |index: usize| {
            let top: f32 = column.y + side::TOP + (side::HEIGHT + side::GAP) * index as f32;
            Rect::new(column.x, top, column.w, side::HEIGHT)
        };
        for (index, tab) in tabs.iter().enumerate() {
            let control: Control = if index == self.m_tab {
                Control::ActiveTab
            } else {
                Control::Tab
            };
            let id: Id = ui.makeId(("tab", index));
            if press(ui, id, cell(index), tab.m_label, control) {
                self.pick(ui, index, cell(index).center());
            }
        }

        let open: Rect = cell(self.m_tab);
        let target: Rect = Rect::new(open.x, open.y + side::INSET, side::ACCENT, open.h - side::INSET * 2.0);
        let marker: Id = ui.makeId("tab accent");
        ui.accent(marker, column.pos(), target, false);
        ui.painter().popClip();
    }

    pub(crate) fn pick(&mut self, ui: &mut Ui<'_>, tab: usize, at: Vec2) {
        if tab == self.m_tab {
            return;
        }

        let trigger: Vec2 = ui.events().pointer().unwrap_or(at);
        self.m_switch.note(self.m_tab, tab, trigger, ui.clock());

        self.m_tab = tab;
        self.m_shut = true;

        self.m_pages.settle();

        ui.repaint();
    }

    pub(crate) fn pickSub(&mut self, ui: &mut Ui<'_>, tab: usize, sub: usize, at: Vec2) {
        let trigger: Vec2 = ui.events().pointer().unwrap_or(at);
        let Some(state) = self.m_tabs.get_mut(tab).filter(|state| state.m_sub != sub) else {
            return;
        };

        state.m_switch.note(state.m_sub, sub, trigger, ui.clock());

        state.m_sub = sub;
        self.m_shut = true;

        self.m_pages.settle();

        ui.repaint();
    }

    fn scene(
        &mut self,
        ui: &mut Ui<'_>,
        tabs: &[MenuTab<'_>],
        layout: &Layout,
        scene: Scene,
        light: f32,
        add: &mut impl FnMut(&mut Ui<'_>, &mut MenuView<'_>),
    ) {
        let tab: &MenuTab<'_> = &tabs[scene.m_tab];
        let view: Rect = layout.view(!tab.m_subs.is_empty());
        ui.id(("menu tab", scene.m_tab), |ui| {
            ui.faded(scene.m_light, |ui| {
                if !tab.m_subs.is_empty() {
                    self.header(ui, tab, scene.m_tab, layout.m_grid);
                }

                self.content(ui, tab, scene, view, add);
            });
            if scene.m_live && !tab.m_ownsScroll {
                self.scroll(ui, scene.m_tab, view, light);
            }
        });
    }

    fn header(&mut self, ui: &mut Ui<'_>, tab: &MenuTab<'_>, index: usize, grid: Rect) {
        let count: usize = tab.m_subs.len();
        let width: f32 = (grid.w - subs::GAP * (count as f32 - 1.0)) / count as f32;
        let cell = |place: usize| Rect::new(grid.x + (width + subs::GAP) * place as f32, grid.y, width, subs::HEIGHT);
        for (place, label) in tab.m_subs.iter().enumerate() {
            let control: Control = if place == self.sub(index) {
                Control::ActiveSub
            } else {
                Control::SubTab
            };
            let id: Id = ui.makeId(("sub", place));
            if press(ui, id, cell(place), &label.to_uppercase(), control) {
                self.pickSub(ui, index, place, cell(place).center());
            }
        }

        let open: Rect = cell(self.sub(index));
        let target: Rect = Rect::new(open.x, open.bottom() - subs::ACCENT, open.w, subs::ACCENT);
        let state: &mut TabState = &mut self.m_tabs[index];
        let resized: bool = (state.m_width - grid.w).abs() > subs::EPSILON;

        state.m_width = grid.w;

        let marker: Id = ui.makeId("sub accent");
        ui.accentSnap(marker, grid.pos(), target, true, resized);
    }

    fn content(
        &mut self,
        ui: &mut Ui<'_>,
        tab: &MenuTab<'_>,
        scene: Scene,
        view: Rect,
        add: &mut impl FnMut(&mut Ui<'_>, &mut MenuView<'_>),
    ) {
        let clock: Clock = *ui.clock();
        let state: &mut TabState = &mut self.m_tabs[scene.m_tab];
        let limit: f32 = if tab.m_ownsScroll {
            0.0
        } else {
            state.m_scroll.limit(view.h)
        };
        let offset: f32 = whole(state.m_scroll.ease(limit, &clock), ui.painter().scale());
        let width: f32 = if tab.m_ownsScroll {
            view.w
        } else {
            view.w - bar::RESERVE
        };
        let region: Rect = Rect::new(view.x, view.y - offset, width, view.h + limit);
        let sub: usize = state.m_sub;
        let old: Option<(usize, f32)> = state.m_switch.outgoing(sub, &clock);
        let incoming: f32 = state.m_switch.incoming(&clock);
        let inner: Option<Wave> = state.m_switch.wave(Id::new(("sub", scene.m_tab)), view.w);
        let wave: Option<Wave> = Wave::latest(self.m_switch.wave(Id::new("tab"), view.w), inner);

        ui.m_gui.m_moving |= !state.m_switch.rest();

        let stage: Stage = Stage {
            m_frozen: self.m_floating || self.m_notice.opened(),
            m_resizing: self.m_frame.resizing(),
            m_settle: self.m_frame.m_settle,
        };
        let mut draw = |ui: &mut Ui<'_>, sub: usize, light: f32, live: bool| {
            let mut page: MenuView<'_> = MenuView {
                m_pages: &mut self.m_pages,
                m_tab: scene.m_tab,
                m_sub: sub,
                m_rect: view,
                m_stage: stage,
                m_wave: wave.filter(|_| live),
                m_live: live,
            };
            ui.sealed(!live, |ui| {
                ui.faded(light, |ui| {
                    ui.id(("page", sub), |ui| ui.stackAt("page", region, Stack::vertical(), |ui| add(ui, &mut page))).1
                })
            })
        };
        ui.painter().pushClip(view);

        if let Some((old, light)) = old.filter(|(old, _)| *old < tab.m_subs.len()) {
            draw(ui, old, light, false);
        }

        let size: Vec2 = draw(ui, sub, incoming, scene.m_live);

        ui.painter().popClip();
        if scene.m_live {
            self.measure(ui, scene.m_tab, region, size.y, view);
        }
    }

    fn measure(&mut self, ui: &mut Ui<'_>, tab: usize, region: Rect, height: f32, view: Rect) {
        let scroll: &mut Scroller = &mut self.m_tabs[tab].m_scroll;
        if scroll.m_content != height {
            scroll.m_content = height;

            ui.repaint();
        }

        let inside: Rect = Rect::new(region.x, region.y, region.w, height);
        if let Some(target) = ui.m_gui.m_reveal.take_if(|target| inside.contains(target.pos())) {
            scroll.reveal(target.y - region.y, target.h, view.h);

            ui.repaint();
        }
    }

    fn scroll(&mut self, ui: &mut Ui<'_>, tab: usize, view: Rect, light: f32) {
        let frozen: bool = self.m_floating || self.m_notice.opened();
        let id: Id = ui.makeId("menu bar");
        let over: bool = ui.events().pointer().is_some_and(|pointer| ui.reaches(view, pointer));
        let scroll: &mut Scroller = &mut self.m_tabs[tab].m_scroll;
        if over && scroll.limit(view.h) > 0.0 {
            let wheel: Vec2 = ui.eventsMut().takeWheel();
            if wheel.y != 0.0 && !frozen {
                scroll.wheel(wheel.y);

                ui.repaint();
            }
        }

        scroll.bar(ui, id, view, frozen);
        scroll.fades(ui, view, light);
    }
}

pub(crate) fn fitTabs(states: &mut Vec<TabState>, tabs: &[MenuTab<'_>]) {
    states.resize_with(tabs.len(), TabState::default);
    for (state, tab) in states.iter_mut().zip(tabs) {
        state.m_sub = state.m_sub.min(tab.m_subs.len().saturating_sub(1));
    }
}
