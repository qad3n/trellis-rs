use super::Menu;
use super::backdrop::Backdrop;
use super::geometry::{clamped, least, rescaled, snapped};
use crate::context::{Id, Ui};
use crate::host::PointerButton;
use crate::input::Button;
use crate::layout::Align;
use crate::motion::{Clock, Fade, Motion};
use crate::paint::Painter;
use crate::response::{ItemState, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::style::MenuStyle;
use crate::theme::{Slot, Style, Theme};
use crate::widgets::edges::{Edges, drawEdges};
use crate::widgets::{titleBand, within};
use trellis_core::Vec2;
use trellis_core::math::Rect;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    // pointer place in window
    Move(Vec2),
    Resize { edges: Edges, from: Vec2, start: Rect },
}

// joined sub tabs over drag area
#[derive(Clone, Copy, Debug)]
pub(crate) struct Strip {
    pub(crate) m_bar: Rect,
    pub(crate) m_open: Rect,
}

impl Strip {
    fn closed(&self, point: Vec2) -> bool { self.m_bar.contains(point) && !self.m_open.contains(point) }
}

#[derive(Clone, Debug)]
pub(crate) struct Frame {
    pub(crate) m_rect: Rect,
    // place and size chosen by hand, back once the screen has room
    m_asked: Rect,
    m_grab: Option<Grab>,
    m_edges: Edges,
    m_glow: Motion,
    m_tint: Motion,
    m_zoom: f32,
    // screen changed the size
    m_refit: bool,
    // resize ended this frame
    pub(crate) m_settle: bool,
    pub(crate) m_strip: Option<Strip>,
}

impl Frame {
    pub(crate) fn new() -> Self {
        Self {
            m_rect: Rect::default(),
            m_asked: Rect::default(),
            m_grab: None,
            m_edges: Edges::default(),
            m_glow: Motion::default(),
            m_tint: Motion::default(),
            m_zoom: 0.0,
            m_refit: false,
            m_settle: false,
            m_strip: None,
        }
    }

    pub(crate) fn ask(&mut self, rect: Rect) {
        self.m_asked = rect;
        self.m_rect = rect;
    }

    pub(crate) fn resizing(&self) -> bool { matches!(self.m_grab, Some(Grab::Resize { .. })) }

    pub(crate) fn drop(&mut self) {
        self.m_grab = None;
        self.m_edges = Edges::default();
        self.m_glow = Motion::default();
    }

    pub(crate) fn fit(&mut self, ui: &mut Ui<'_>) {
        let skin: Style = ui.theme().style;
        let (screen, scale): (Vec2, f32) = (ui.screen().size(), ui.painter().scale());
        if self.m_asked == Rect::default() {
            let menu: MenuStyle = skin.menu;
            self.m_asked = Rect::new(menu.start, menu.start, menu.width, menu.height);
        }

        // a monitor's scale leaves the logical screen as it was
        let zoom: f32 = ui.m_gui.zoom();
        if self.m_zoom > 0.0 && self.m_zoom != zoom {
            self.m_asked = rescaled(self.m_asked, self.m_zoom / zoom, screen, &skin);
        }
        self.m_zoom = zoom;

        let before: Vec2 = self.m_rect.size();

        self.m_rect = snapped(clamped(self.m_asked, screen, &skin), screen, scale, &skin);
        self.m_refit |= self.m_rect.size() != before && self.m_grab.is_none();
    }

    pub(crate) fn drag(&mut self, ui: &mut Ui<'_>, id: Id) {
        let skin: Style = ui.theme().style;
        let resized: bool = self.resizing();
        let reach: Rect = self.m_rect.inset(-skin.menu.reach);
        let over: Option<Vec2> = ui.events().pointer().filter(|point| ui.reaches(reach, *point));
        let edges: Edges = over.map_or(Edges::default(), |point| Edges::at(self.m_rect, point, skin.menu.reach));
        let title: Rect = self.band(ui);
        let foot: f32 = title.y + skin.menu.band.max(skin.menu.handle);
        let band: Rect = Rect::new(
            self.m_rect.x + skin.menu.title_pad,
            self.m_rect.y,
            self.m_rect.w - skin.menu.title_pad * 2.0,
            foot - self.m_rect.y,
        );
        let held: bool = self.m_grab.is_some();
        let free = |point: Vec2| band.contains(point) && !self.m_strip.is_some_and(|strip| strip.closed(point));
        if held || edges.any() || over.is_some_and(free) {
            let state: ItemState = ui.interact(id, reach, Sense::drag());
            self.hold(ui, &state, edges);
        }

        if let (Some(grab), Some(point)) = (self.m_grab, ui.events().pointer()) {
            self.m_asked = match grab {
                Grab::Move(at) => Rect::fromPosSize(point - at, self.m_rect.size()),
                Grab::Resize { edges, from, start } => {
                    edges.resize(start, point - from, least(ui.screen().size(), &skin))
                }
            };
            self.fit(ui);
        }

        self.m_settle = (resized && !self.resizing()) || std::mem::take(&mut self.m_refit);

        let shown: Edges = match self.m_grab {
            Some(Grab::Resize { edges, .. }) => edges,
            Some(Grab::Move(_)) => Edges::default(),
            None => edges,
        };
        let clock: Clock = *ui.clock();
        if shown.any() {
            self.m_edges = shown;

            ui.block(reach);
        }
        Fade::cut(&mut self.m_glow, shown.any(), &clock);
        Fade::cut(&mut self.m_tint, matches!(self.m_grab, Some(Grab::Move(_))), &clock);

        ui.m_gui.m_moving |= !self.m_glow.rest() || !self.m_tint.rest();
    }

    fn hold(&mut self, ui: &Ui<'_>, state: &ItemState, edges: Edges) {
        if !state.m_pressed {
            if self.m_grab.take().is_some() {
                self.m_asked = self.m_rect;
            }
            return;
        }

        let primary: Button = *ui.events().button(PointerButton::Primary);
        let Some(point) = ui.events().pointer().filter(|_| primary.m_pressed) else {
            return;
        };

        self.m_grab = Some(if edges.any() {
            Grab::Resize { edges, from: point, start: self.m_rect }
        } else {
            Grab::Move(point - self.m_rect.pos())
        });
    }

    // part of window its frame leaves
    pub(crate) fn room(&self, ui: &mut Ui<'_>) -> Rect {
        let scale: f32 = ui.painter().scale();
        within(self.m_rect, &ui.theme().style, scale)
    }

    fn band(&self, ui: &mut Ui<'_>) -> Rect {
        let height: f32 = ui.theme().style.menu.band;
        self.room(ui).splitTop(height).0
    }

    pub(crate) fn draw(&mut self, ui: &mut Ui<'_>, backdrop: Option<&Backdrop>) {
        let skin: Style = ui.theme().style;
        let theme: Theme = *ui.theme();
        let clock: Clock = *ui.clock();
        let radius: f32 = theme.windowRadius();
        ui.backing(self.m_rect, radius);
        if let Some(backdrop) = backdrop {
            backdrop.draw(ui, self.m_rect.inset(theme.sizes.border));
        }

        let band: Rect = self.band(ui);
        if band.h > 0.0 {
            let painter: &mut Painter = ui.painter();
            titleBand(painter, &theme, band, (radius - band.x + self.m_rect.x).max(0.0), theme.glow());

            let tinted: Rect = Rect::new(band.x, band.y, band.w, band.h - theme.sizes.bar);
            painter.rect(tinted, theme.whisper().faded(self.m_tint.light(&clock)));
        }
        ui.surround(self.m_rect, radius);

        let painter: &mut Painter = ui.painter();
        let glow: f32 = self.m_glow.light(&clock);
        drawEdges(painter, self.m_rect, self.m_edges, theme.palette.get(Slot::EdgeHighlight).faded(glow), &skin);
    }

    pub(crate) fn caption(&self, ui: &mut Ui<'_>, runs: &[(String, Slot)], meta: &str) {
        let skin: Style = ui.theme().style;
        let theme: Theme = *ui.theme();
        let (face, size): (Face, f32) = (TextStyle::Heading.face(), theme.fonts.heading);
        let band: Rect = self.band(ui);
        if band.h <= 0.0 {
            return;
        }

        let mut at: Vec2 = band.pos() + Vec2::new(skin.menu.title_left, skin.menu.title_top);
        for (run, slot) in runs {
            let width: f32 = ui.fonts().measure(face, size, run).x;

            ui.painter().text(at, face, size, run, theme.palette.get(*slot));

            at.x += width;
        }

        let room: Rect =
            Rect::new(band.x + skin.menu.title_pad, band.y, band.w - skin.menu.meta, band.h - theme.sizes.bar);
        ui.caption(room, meta, TextStyle::Body, Align::End, theme.palette.get(Slot::Text));
    }
}

impl Menu {
    pub(crate) fn frame(&mut self, ui: &mut Ui<'_>, id: Id) {
        self.m_frame.drag(ui, id);

        self.m_frame.draw(ui, self.m_backdrop.as_ref());

        self.m_frame.caption(ui, &self.m_title, &self.m_meta);
    }
}
