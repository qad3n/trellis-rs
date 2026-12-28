use super::Menu;
use super::backdrop::Backdrop;
use super::geometry::{Edges, clamped, least, rescaled, snapped};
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
use crate::widgets::titleBand;
use trellis_core::Vec2;
use trellis_core::math::easing::smoothStep;
use trellis_core::math::{Color, Rect};

mod layout {
    pub mod edge {
        pub const SLICES: usize = 12;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    // pointer place in window
    Move(Vec2),
    Resize { edges: Edges, from: Vec2, start: Rect },
}

#[derive(Clone, Debug)]
pub(crate) struct Frame {
    pub(crate) m_rect: Rect,
    m_grab: Option<Grab>,
    m_edges: Edges,
    m_glow: Motion,
    m_tint: Motion,
    m_scale: f32,
    // resize ended this frame
    pub(crate) m_settle: bool,
}

impl Frame {
    pub(crate) fn new() -> Self {
        Self {
            m_rect: Rect::default(),
            m_grab: None,
            m_edges: Edges::default(),
            m_glow: Motion::default(),
            m_tint: Motion::default(),
            m_scale: 0.0,
            m_settle: false,
        }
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
        if self.m_rect == Rect::default() {
            let menu: MenuStyle = skin.menu;
            self.m_rect = Rect::new(menu.start, menu.start, menu.width, menu.height);
        }

        if self.m_scale > 0.0 && self.m_scale != scale {
            self.m_rect = rescaled(self.m_rect, self.m_scale / scale, screen, &skin);
        }
        self.m_scale = scale;
        self.m_rect = snapped(clamped(self.m_rect, screen, &skin), screen, scale, &skin);
    }

    pub(crate) fn drag(&mut self, ui: &mut Ui<'_>, id: Id) {
        let skin: Style = ui.theme().style;
        let resized: bool = self.resizing();
        let reach: Rect = self.m_rect.inset(-skin.menu.reach);
        let over: Option<Vec2> = ui.events().pointer().filter(|point| ui.reaches(reach, *point));
        let edges: Edges = over.map_or(Edges::default(), |point| Edges::at(self.m_rect, point, &skin));
        let band: Rect = Rect::new(
            self.m_rect.x + skin.menu.title_pad,
            self.m_rect.y,
            self.m_rect.w - skin.menu.title_pad * 2.0,
            skin.menu.band,
        );
        let held: bool = self.m_grab.is_some();
        if held || edges.any() || over.is_some_and(|point| band.contains(point)) {
            let state: ItemState = ui.interact(id, reach, Sense::drag());
            self.hold(ui, &state, edges);
        }

        if let (Some(grab), Some(point)) = (self.m_grab, ui.events().pointer()) {
            self.m_rect = match grab {
                Grab::Move(at) => Rect::fromPosSize(point - at, self.m_rect.size()),
                Grab::Resize { edges, from, start } => {
                    edges.resize(start, point - from, least(ui.screen().size(), &skin))
                }
            };
            self.fit(ui);
        }

        self.m_settle = resized && !self.resizing();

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
            self.m_grab = None;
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

    fn band(&self, skin: &Style) -> Rect { Rect::new(self.m_rect.x, self.m_rect.y, self.m_rect.w, skin.menu.band) }

    pub(crate) fn draw(&mut self, ui: &mut Ui<'_>, backdrop: Option<&Backdrop>) {
        let skin: Style = ui.theme().style;
        let theme: Theme = *ui.theme();
        let clock: Clock = *ui.clock();
        let radius: f32 = theme.rounding.panel;
        ui.painter().roundRect(self.m_rect, radius, theme.palette.get(Slot::Window));
        if let Some(backdrop) = backdrop {
            backdrop.draw(ui, self.m_rect.inset(theme.sizes.border));
        }

        let band: Rect = self.band(&ui.theme().style);
        let painter: &mut Painter = ui.painter();
        titleBand(painter, &theme, band, theme.glow());

        let tinted: Rect = Rect::new(band.x, band.y, band.w, band.h - theme.sizes.bar);
        painter.rect(tinted, theme.whisper().faded(self.m_tint.light(&clock)));
        painter.border(self.m_rect, radius, theme.sizes.border, theme.palette.get(Slot::Border));

        let glow: f32 = self.m_glow.light(&clock);
        drawEdges(painter, self.m_rect, self.m_edges, theme.palette.get(Slot::EdgeHighlight).faded(glow), &skin);
    }

    pub(crate) fn caption(&self, ui: &mut Ui<'_>, runs: &[(String, Slot)], meta: &str) {
        let skin: Style = ui.theme().style;
        let theme: Theme = *ui.theme();
        let (face, size): (Face, f32) = (TextStyle::Heading.face(), theme.fonts.heading);
        let band: Rect = self.band(&ui.theme().style);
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

fn drawEdges(painter: &mut Painter, rect: Rect, edges: Edges, color: Color, skin: &Style) {
    if color.m_a <= 0.0 {
        return;
    }

    let thick: f32 = skin.menu.edge;
    let left: f32 = if edges.m_left { thick } else { 0.0 };
    let right: f32 = if edges.m_right { thick } else { 0.0 };
    let across: f32 = rect.w - left - right;
    let sides: [(bool, Rect); 4] = [
        (edges.m_left, Rect::new(rect.x, rect.y, thick, rect.h)),
        (edges.m_right, Rect::new(rect.right() - thick, rect.y, thick, rect.h)),
        (edges.m_top, Rect::new(rect.x + left, rect.y, across, thick)),
        (edges.m_bottom, Rect::new(rect.x + left, rect.bottom() - thick, across, thick)),
    ];
    for (_, side) in sides.into_iter().filter(|(lit, _)| *lit) {
        drawEdge(painter, side, color, skin);
    }
}

// line thinning out at both ends
fn drawEdge(painter: &mut Painter, side: Rect, color: Color, skin: &Style) {
    let upright: bool = side.h > side.w;
    let long: f32 = side.w.max(side.h);
    let cap: f32 = skin.menu.edge_taper.min(long * 0.5);
    let part = |from: f32, length: f32| {
        if upright {
            Rect::new(side.x, side.y + from, side.w, length)
        } else {
            Rect::new(side.x + from, side.y, length, side.h)
        }
    };
    let blend = |from: f32, to: f32| {
        let (from, to): (Color, Color) = (color.faded(from), color.faded(to));
        if upright {
            [from, from, to, to]
        } else {
            [from, to, to, from]
        }
    };
    painter.rect(part(cap, long - cap * 2.0), color);

    let step: f32 = cap / layout::edge::SLICES as f32;
    for index in 0..layout::edge::SLICES {
        let share = |place: usize| smoothStep(place as f32 / layout::edge::SLICES as f32);
        let (thin, thick): (f32, f32) = (share(index), share(index + 1));
        let away: f32 = step * index as f32;
        painter.gradient(part(away, step), blend(thin, thick));
        painter.gradient(part(long - away - step, step), blend(thick, thin));
    }
}
