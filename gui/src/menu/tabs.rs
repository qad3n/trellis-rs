use super::geometry::Layout;
use super::page::{MenuView, Stage};
use super::press::{Face, join, press};
use super::scroll::{Scroller, Seat, reserve, whole};
use super::switch::Switch;
use super::window::Strip;
use super::{Backdrop, Menu, MenuTab};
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

// rail line at page side
const SIDE: Lines = Lines { m_left: false, m_top: false, m_right: true, m_foot: false };

#[derive(Clone, Debug, Default)]
pub(crate) struct TabState {
    pub(crate) m_sub: usize,
    m_switch: Switch,
    m_scroll: Scroller,
    // one per sub tab
    m_seats: Vec<Seat>,
    // width of sub tab bar
    m_width: f32,
}

impl TabState {
    fn turn(&mut self, sub: usize, clock: &Clock) {
        self.m_switch.note(self.m_sub, sub, clock);

        self.m_seats[self.m_sub] = self.m_scroll.seat(clock);
        self.m_scroll.sit(self.m_seats[sub], clock);

        self.m_sub = sub;
    }
}

// edges of a rail stretch that get lines
#[derive(Clone, Copy, Debug, Default)]
struct Lines {
    m_left: bool,
    m_top: bool,
    m_right: bool,
    m_foot: bool,
}

#[derive(Clone, Copy, Debug)]
struct Scene {
    m_tab: usize,
    m_light: f32,
    // false for tab fading out
    m_live: bool,
    // opening of a joined rail
    m_gap: Option<Rect>,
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

        let gap: Option<Rect> = self.sidebar(ui, tabs, &layout);

        let tape: Tape = ui.painter().startTape();
        let theme: Theme = *ui.theme();
        let edge: Color = theme.tinted(skin.menu.panel_edge, Slot::Border);
        frame(ui.painter(), &theme, layout.m_panel, theme.pageFill(), edge);

        let popups: usize = ui.m_gui.m_popupRects.len();
        let shut: bool = !self.m_open || std::mem::take(&mut self.m_shut);
        let closing: bool = std::mem::replace(&mut ui.m_popups.m_close, shut);
        let tab: usize = self.m_tab;
        if let Some((old, fade)) = self.m_switch.outgoing(tab, &clock).filter(|(old, _)| *old < tabs.len()) {
            let scene: Scene = Scene { m_tab: old, m_light: fade, m_live: false, m_gap: gap };
            ui.sealed(true, |ui| self.scene(ui, tabs, &layout, scene, light, add));
        }

        let scene: Scene = Scene { m_tab: tab, m_light: self.m_switch.incoming(&clock), m_live: true, m_gap: gap };
        self.scene(ui, tabs, &layout, scene, light, add);

        ui.m_popups.m_close = closing;
        self.m_floating = ui.m_gui.m_popupRects.len() > popups;

        let popping: Clock = ui.clock().of(Part::Popups);
        let dark: f32 = Fade::cut(&mut self.m_shade, self.m_floating, &popping) * ui.prefs().m_dim;

        ui.m_gui.m_moving |= !self.m_shade.rest() || !self.m_switch.rest();

        let shade: f32 = lerp(1.0, skin.menu.dim, dark.clamp(0.0, 1.0));
        ui.painter().retouch(&tape, &Touch { m_shade: shade, ..Touch::default() });
    }

    // returns the opening of a joined rail
    fn sidebar(&mut self, ui: &mut Ui<'_>, tabs: &[MenuTab<'_>], layout: &Layout) -> Option<Rect> {
        let skin: Style = ui.theme().style;
        let theme: Theme = *ui.theme();
        let column: Rect = layout.m_tabs;

        let cell = |index: usize| layout.tab(index, tabs.len(), &skin);
        let open: Rect = cell(self.m_tab);
        let marker: Id = ui.makeId("tab accent");
        let opening: Option<Rect> = match skin.side.mark {
            RailMark::Whole => {
                rail(ui.painter(), &theme, layout.m_sidebar, SIDE);
                None
            }

            RailMark::Join => {
                let gap: Rect = ui.anchored(marker, column.pos(), open, false);
                let (above, below): (Rect, Rect) = (
                    layout.m_sidebar.splitTop(gap.y - column.y).0,
                    layout.m_sidebar.splitTop(gap.bottom() - column.y).1,
                );
                rail(ui.painter(), &theme, above, Lines { m_foot: true, ..SIDE });
                rail(ui.painter(), &theme, below, Lines { m_top: true, ..SIDE });
                Some(gap)
            }
        };

        ui.painter().pushClip(column);

        for (index, tab) in tabs.iter().enumerate() {
            let control: Control = if index == self.m_tab {
                Control::ActiveTab
            } else {
                Control::Tab
            };
            let id: Id = ui.makeId(("tab", index));
            if press(ui, id, cell(index), Face { m_label: tab.m_label, m_icon: tab.m_icon }, control) {
                self.pick(ui, index);
            }
        }

        ui.painter().popClip();
        opening
    }

    pub(crate) fn pick(&mut self, ui: &mut Ui<'_>, tab: usize) {
        if tab == self.m_tab {
            return;
        }

        self.m_switch.note(self.m_tab, tab, &ui.clock().of(Part::Tabs));

        self.m_tab = tab;
        self.m_shut = true;

        self.m_pages.settle();

        ui.repaint();
    }

    pub(crate) fn pickSub(&mut self, ui: &mut Ui<'_>, tab: usize, sub: usize) {
        let Some(state) = self.m_tabs.get_mut(tab).filter(|state| state.m_sub != sub) else {
            return;
        };

        state.turn(sub, &ui.clock().of(Part::Tabs));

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
        if scene.m_live {
            self.m_frame.m_strip = None;
        }

        ui.id(("menu tab", scene.m_tab), |ui| {
            ui.faded(scene.m_light, |ui| {
                if !tab.m_subs.is_empty() {
                    self.header(ui, tab, scene, layout);
                }

                self.content(ui, tab, scene, view, add);
            });
            if scene.m_live && !tab.m_ownsScroll {
                self.scroll(ui, scene.m_tab, view, light);
            }
        });
    }

    fn header(&mut self, ui: &mut Ui<'_>, tab: &MenuTab<'_>, scene: Scene, layout: &Layout) {
        let index: usize = scene.m_tab;
        let skin: Style = ui.theme().style;
        let joined: bool = skin.subs.mark == RailMark::Join;
        let bar: Rect = layout.bar(&skin);
        let count: f32 = tab.m_subs.len() as f32;
        let space: f32 = if joined { 0.0 } else { skin.subs.gap };
        let width: f32 = (bar.w - space * (count - 1.0)) / count;
        let cell = |place: usize| Rect::new(bar.x + (width + space) * place as f32, bar.y, width, bar.h);

        let state: &mut TabState = &mut self.m_tabs[index];
        let resized: bool = (state.m_width - bar.w).abs() > layout::subs::EPSILON;

        state.m_width = bar.w;

        if joined {
            let open: Rect = cell(self.sub(index));
            let closed: Rect = bar.splitLeft(strip(ui, bar, open, resized).x - bar.x).0;
            if let Some(gap) = scene.m_gap {
                let theme: Theme = *ui.theme();
                seam(ui.painter(), &theme, closed, gap);
            }

            if scene.m_live {
                self.m_frame.m_strip = Some(Strip { m_bar: bar, m_open: open });
            }
        }

        for (place, label) in tab.m_subs.iter().enumerate() {
            let opened: bool = place == self.sub(index);
            let id: Id = ui.makeId(("sub", place));
            let picked: bool = if joined {
                join(ui, id, cell(place), Face::text(label), opened)
            } else {
                let control: Control = if opened {
                    Control::ActiveSub
                } else {
                    Control::SubTab
                };
                press(ui, id, cell(place), Face::text(&label.to_uppercase()), control)
            };
            if picked {
                self.pickSub(ui, index, place);
            }
        }

        let marker: Id = ui.makeId("sub accent");
        if let Some(target) = skin.tabs.mark.bar(cell(self.sub(index)), skin.subs.accent) {
            ui.accentSnap(marker, bar.pos(), target, true, resized);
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
        let (theme, scale): (Theme, f32) = (*ui.theme(), ui.painter().scale());
        let region = |offset: f32, limit: f32| {
            let width: f32 = if tab.m_ownsScroll {
                view.w
            } else {
                view.w - reserve(&theme, limit > 0.0)
            };
            Rect::new(view.x, view.y - whole(offset, scale), width, view.h + limit)
        };
        let shown: Rect = region(state.m_scroll.ease(limit, &clock), limit);
        let sub: usize = state.m_sub;
        let turning: Clock = ui.clock().of(Part::Tabs);
        let old: Option<(usize, f32)> =
            state.m_switch.outgoing(sub, &turning).filter(|(old, _)| *old < tab.m_subs.len());
        // left page keeps its own scroll
        let left: Option<(usize, f32, Rect)> = old.map(|(old, light)| {
            let seat: Seat = state.m_seats[old];
            let limit: f32 = if tab.m_ownsScroll {
                0.0
            } else {
                seat.limit(view.h)
            };
            (old, light, region(seat.m_offset.clamp(0.0, limit), limit))
        });
        let incoming: f32 = state.m_switch.incoming(&turning);

        ui.m_gui.m_moving |= !state.m_switch.rest();

        let stage: Stage = Stage {
            m_frozen: self.m_floating || self.m_notice.opened(),
            m_resizing: self.m_frame.resizing(),
            m_settle: self.m_frame.m_settle,
        };
        let mut draw = |ui: &mut Ui<'_>, sub: usize, light: f32, region: Rect, live: bool| {
            let mut page: MenuView<'_> = MenuView {
                m_pages: &mut self.m_pages,
                m_tab: scene.m_tab,
                m_sub: sub,
                m_rect: view,
                m_foot: region.y + view.h,
                m_stage: stage,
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

        if let Some((old, light, region)) = left {
            draw(ui, old, light, region, false);
        }

        // only what the page draws itself scrolls it
        let outer: Option<Rect> = ui.m_gui.m_reveal.take();
        let size: Vec2 = draw(ui, sub, incoming, shown, scene.m_live);

        ui.painter().popClip();
        if scene.m_live {
            self.measure(ui, scene.m_tab, shown, size.y, view);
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

        let behind: Option<(&Backdrop, Rect)> = self.m_backdrop.as_ref().map(|back| (back, self.m_frame.m_rect));
        scroll.fades(ui, view, light, behind);
    }
}

impl Ui<'_> {
    // the sub tab strip of a menu at a rect of the caller, returns the tab pressed
    pub fn stripAt(&mut self, key: impl std::hash::Hash, bar: Rect, labels: &[&str], selected: usize) -> Option<usize> {
        if labels.is_empty() {
            return None;
        }

        self.flushItem();

        self.beginId(key);

        let width: f32 = bar.w / labels.len() as f32;
        let cell = |place: usize| Rect::new(bar.x + width * place as f32, bar.y, width, bar.h);
        strip(self, bar, cell(selected), false);

        let mut picked: Option<usize> = None;
        for (place, label) in labels.iter().enumerate() {
            let id: Id = self.makeId(("sub", place));
            if join(self, id, cell(place), Face::text(label), place == selected) {
                picked = Some(place);
            }
        }

        self.endId();
        picked.filter(|place| *place != selected)
    }
}

// closed parts of sub tab bar around open tab, returns the opening
fn strip(ui: &mut Ui<'_>, bar: Rect, open: Rect, snap: bool) -> Rect {
    let theme: Theme = *ui.theme();
    let marker: Id = ui.makeId("sub gap");
    let gap: Rect = ui.anchored(marker, bar.pos(), open, snap);
    parted(ui.painter(), &theme, bar, gap);
    gap
}

// rail line beside closed sub tabs at open tab
fn seam(painter: &mut Painter, theme: &Theme, closed: Rect, gap: Rect) {
    let (closed, gap): (Rect, Rect) = (painter.snap(closed), painter.snap(gap));
    let (top, foot): (f32, f32) = (closed.y.max(gap.y), closed.bottom().min(gap.bottom()));
    if closed.w <= 0.0 || foot <= top {
        return;
    }

    let line: f32 = grid::snapSize(theme.sizes.border, painter.scale());
    if let Some(edge) = theme.style.side.edge {
        painter.rect(Rect::new(closed.x - line, top, line, foot - top), edge.color(&theme.palette));
    }

    // stop above strip foot lines
    let deep: f32 = foot.min(closed.bottom() - line * 2.0) - top;
    if let Some(shade) = theme.style.side.shade.filter(|_| deep > 0.0) {
        painter.rect(Rect::new(closed.x, top, line.min(closed.w), deep), shade.color(&theme.palette));
    }
}

// a strip with an opening where its tab joins the page
pub(crate) fn parted(painter: &mut Painter, theme: &Theme, bar: Rect, gap: Rect) {
    let (before, after): (Rect, Rect) = (bar.splitLeft(gap.x - bar.x).0, bar.splitLeft(gap.right() - bar.x).1);
    rail(painter, theme, before, Lines { m_right: true, m_foot: true, ..Lines::default() });
    rail(painter, theme, after, Lines { m_left: true, m_foot: true, ..Lines::default() });
}

// a rail that stands alone on its page
pub(crate) fn closedRail(painter: &mut Painter, theme: &Theme, rect: Rect) {
    rail(painter, theme, rect, Lines { m_left: true, m_top: true, m_right: true, m_foot: true });
}

// a closed strip across its page
pub(crate) fn shelf(painter: &mut Painter, theme: &Theme, bar: Rect) {
    rail(painter, theme, bar, Lines { m_foot: true, ..Lines::default() });
}

// one closed stretch of a rail or strip
fn rail(painter: &mut Painter, theme: &Theme, rect: Rect, lines: Lines) {
    let rect: Rect = painter.snap(rect);
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }

    painter.rect(rect, theme.bandFill());

    let line: f32 = grid::snapSize(theme.sizes.border, painter.scale());
    let room = |drawn: bool| if drawn { line } else { 0.0 };
    let [left, top, right, foot]: [f32; 4] = [lines.m_left, lines.m_top, lines.m_right, lines.m_foot].map(room);
    let mut area: Rect = rect;
    for tint in [theme.style.side.edge, theme.style.side.shade] {
        if let Some(tint) = tint {
            let color: Color = tint.color(&theme.palette);
            painter.rect(area.splitLeft(left).0, color);
            painter.rect(area.splitTop(top).0, color);
            painter.rect(area.splitRight(right).1, color);
            painter.rect(area.splitBottom(foot).1, color);
        }

        area = Rect::new(area.x + left, area.y + top, area.w - left - right, area.h - top - foot);
    }
}

pub(crate) fn fitTabs(states: &mut Vec<TabState>, tabs: &[MenuTab<'_>]) {
    states.resize_with(tabs.len(), TabState::default);
    for (state, tab) in states.iter_mut().zip(tabs) {
        state.m_sub = state.m_sub.min(tab.m_subs.len().saturating_sub(1));

        state.m_seats.resize_with(tab.m_subs.len().max(1), Seat::default);
    }
}
