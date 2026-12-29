use super::geometry::Layout;
use super::page::{MenuView, Stage};
use super::press::{Face, press};
use super::scroll::{Scroller, reserve, whole};
use super::switch::{Switch, Wave};
use super::{Menu, MenuTab};
use crate::context::{Id, Ui};
use crate::layout::Stack;
use crate::motion::{Clock, Fade, Part};
use crate::paint::{Painter, Tape, Touch, grid};
use crate::theme::shape::RailMark;
use crate::theme::{Control, Slot, Style, Theme};
use crate::widgets::frame;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, lerp};

mod layout {
    pub mod subs {
        // least width change to snap accent
        pub const EPSILON: f32 = 0.5;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TabState {
    pub(crate) m_sub: usize,
    m_switch: Switch,
    m_scroll: Scroller,
    // width of sub tab bar
    m_width: f32,
}

#[derive(Clone, Copy, Debug)]
struct Scene {
    m_tab: usize,
    m_light: f32,
    // false for tab fading out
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
        let skin: Style = ui.theme().style;
        let layout: Layout = Layout::new(self.m_frame.room(ui), &skin);
        let clock: Clock = ui.clock().of(Part::Tabs);

        self.sidebar(ui, tabs, &layout);

        let tape: Tape = ui.painter().startTape();
        let theme: Theme = *ui.theme();
        let edge: Color = theme.tinted(skin.menu.panel_edge, Slot::Border);
        frame(ui.painter(), &theme, layout.m_panel, theme.pageFill(), edge);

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

        let popping: Clock = ui.clock().of(Part::Popups);
        let dark: f32 = Fade::cut(&mut self.m_shade, self.m_floating, &popping) * ui.prefs().m_dim;

        ui.m_gui.m_moving |= !self.m_shade.rest() || !self.m_switch.rest();

        let shade: f32 = lerp(1.0, skin.menu.dim, dark.clamp(0.0, 1.0));
        ui.painter().retouch(&tape, &Touch { m_shade: shade, ..Touch::default() });
    }

    fn sidebar(&mut self, ui: &mut Ui<'_>, tabs: &[MenuTab<'_>], layout: &Layout) {
        let skin: Style = ui.theme().style;
        let theme: Theme = *ui.theme();
        let column: Rect = layout.m_tabs;

        let cell = |index: usize| {
            let top: f32 = column.y + skin.side.top + (skin.side.height + skin.side.gap) * index as f32;
            Rect::new(column.x, top, column.w, skin.side.height)
        };
        let open: Rect = cell(self.m_tab);
        let marker: Id = ui.makeId("tab accent");
        match skin.side.mark {
            RailMark::Bar => rail(ui.painter(), &theme, layout.m_sidebar, [false; 2]),

            RailMark::Join => {
                let gap: Rect = ui.anchored(marker, column.pos(), open, false);
                let (above, below): (Rect, Rect) = (
                    layout.m_sidebar.splitTop(gap.y - column.y).0,
                    layout.m_sidebar.splitTop(gap.bottom() - column.y).1,
                );
                rail(ui.painter(), &theme, above, [false, true]);
                rail(ui.painter(), &theme, below, [true, false]);
            }
        }

        ui.painter().pushClip(column);

        for (index, tab) in tabs.iter().enumerate() {
            let control: Control = if index == self.m_tab {
                Control::ActiveTab
            } else {
                Control::Tab
            };
            let id: Id = ui.makeId(("tab", index));
            if press(ui, id, cell(index), Face { m_label: tab.m_label, m_icon: tab.m_icon }, control) {
                self.pick(ui, index, cell(index).center());
            }
        }

        if skin.side.mark == RailMark::Bar {
            let target: Rect =
                Rect::new(open.x, open.y + skin.side.inset, skin.side.accent, open.h - skin.side.inset * 2.0);
            ui.accent(marker, column.pos(), target, false);
        }
        ui.painter().popClip();
    }

    pub(crate) fn pick(&mut self, ui: &mut Ui<'_>, tab: usize, at: Vec2) {
        if tab == self.m_tab {
            return;
        }

        let trigger: Vec2 = ui.events().pointer().unwrap_or(at);
        self.m_switch.note(self.m_tab, tab, trigger, &ui.clock().of(Part::Tabs));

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

        state.m_switch.note(state.m_sub, sub, trigger, &ui.clock().of(Part::Tabs));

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
        let view: Rect = layout.view(!tab.m_subs.is_empty(), &ui.theme().style);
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
        let skin: Style = ui.theme().style;
        let count: usize = tab.m_subs.len();
        let grid: Rect = Rect::new(grid.x, grid.y, grid.w - skin.menu.reserve.unwrap_or(0.0), grid.h);
        let width: f32 = (grid.w - skin.subs.gap * (count as f32 - 1.0)) / count as f32;
        let cell =
            |place: usize| Rect::new(grid.x + (width + skin.subs.gap) * place as f32, grid.y, width, skin.subs.height);
        for (place, label) in tab.m_subs.iter().enumerate() {
            let control: Control = if place == self.sub(index) {
                Control::ActiveSub
            } else {
                Control::SubTab
            };
            let id: Id = ui.makeId(("sub", place));
            if press(ui, id, cell(place), Face::text(&label.to_uppercase()), control) {
                self.pickSub(ui, index, place, cell(place).center());
            }
        }

        let open: Rect = cell(self.sub(index));
        let state: &mut TabState = &mut self.m_tabs[index];
        let resized: bool = (state.m_width - grid.w).abs() > layout::subs::EPSILON;

        state.m_width = grid.w;

        let marker: Id = ui.makeId("sub accent");
        if let Some(target) = skin.tabs.mark.bar(open, skin.subs.accent) {
            ui.accentSnap(marker, grid.pos(), target, true, resized);
        }
    }

    fn content(
        &mut self,
        ui: &mut Ui<'_>,
        tab: &MenuTab<'_>,
        scene: Scene,
        view: Rect,
        add: &mut impl FnMut(&mut Ui<'_>, &mut MenuView<'_>),
    ) {
        let clock: Clock = ui.clock().of(Part::Scroll);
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
            view.w - reserve(ui.theme(), limit > 0.0)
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
                m_foot: region.y + view.h,
                m_stage: stage,
                m_wave: wave.filter(|_| live),
                m_grid: 0,
                m_live: live,
            };
            let size: Vec2 = ui.sealed(!live, |ui| {
                ui.faded(light, |ui| {
                    ui.id(("page", sub), |ui| ui.stackAt("page", region, Stack::vertical(), |ui| add(ui, &mut page))).1
                })
            });
            if page.close() {
                ui.repaint();
            }
            size
        };
        ui.painter().pushClip(view);

        if let Some((old, light)) = old.filter(|(old, _)| *old < tab.m_subs.len()) {
            draw(ui, old, light, false);
        }

        // only what the page draws itself scrolls it
        let outer: Option<Rect> = ui.m_gui.m_reveal.take();
        let size: Vec2 = draw(ui, sub, incoming, scene.m_live);

        ui.painter().popClip();
        if scene.m_live {
            self.measure(ui, scene.m_tab, region, size.y, view);
        }
        if ui.m_gui.m_reveal.is_none() {
            ui.m_gui.m_reveal = outer;
        }
    }

    fn measure(&mut self, ui: &mut Ui<'_>, tab: usize, region: Rect, height: f32, view: Rect) {
        let scroll: &mut Scroller = &mut self.m_tabs[tab].m_scroll;
        if scroll.m_content != height {
            scroll.m_content = height;

            ui.repaint();
        }

        if let Some(target) = ui.m_gui.m_reveal.take() {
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

// one closed stretch of the rail, joined tells which ends an open tab touches
fn rail(painter: &mut Painter, theme: &Theme, rect: Rect, [top, foot]: [bool; 2]) {
    let rect: Rect = painter.snap(rect);
    if rect.h <= 0.0 {
        return;
    }

    painter.rect(rect, theme.sidebarFill());

    let line: f32 = grid::snapSize(theme.sizes.border, painter.scale());
    let mut area: Rect = rect;
    for tint in [theme.style.side.edge, theme.style.side.shade] {
        if let Some(tint) = tint {
            let color: Color = tint.color(&theme.palette);
            painter.rect(area.splitRight(line).1, color);

            if top {
                painter.rect(area.splitTop(line).0, color);
            }

            if foot {
                painter.rect(area.splitBottom(line).1, color);
            }
        }

        let (above, below): (f32, f32) = (if top { line } else { 0.0 }, if foot { line } else { 0.0 });
        area = Rect::new(area.x, area.y + above, area.w - line, area.h - above - below);
    }
}

pub(crate) fn fitTabs(states: &mut Vec<TabState>, tabs: &[MenuTab<'_>]) {
    states.resize_with(tabs.len(), TabState::default);
    for (state, tab) in states.iter_mut().zip(tabs) {
        state.m_sub = state.m_sub.min(tab.m_subs.len().saturating_sub(1));
    }
}
