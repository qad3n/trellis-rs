use super::edges::{Edges, drawEdges};
use super::scroll::Scroll;
use super::{Look, glyph};
use crate::context::{Exit, Id, Ui};
use crate::headless::Role;
use crate::host::PointerButton;
use crate::layout::Align;
use crate::motion::Part;
use crate::paint::{BoxMetrics, Painter};
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::style::{FloatStyle, WindowStyle};
use crate::theme::{Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, spring};

// where a floating window sits, kept by id
#[derive(Clone, Copy, Debug, Default)]
struct Placement {
    m_rect: Option<Rect>,
}

// a resize held since its press
#[derive(Clone, Copy, Debug, Default)]
struct Resize {
    m_edges: Edges,
    m_from: Vec2,
    m_start: Rect,
}

// pointer from the window corner before a drag
#[derive(Clone, Copy, Debug, Default)]
struct Grab(Vec2);

// never larger than the screen and always inside it
fn settle(rect: Rect, screen: Rect) -> Rect {
    Rect::fromPosSize(rect.pos(), rect.size().min(screen.size())).keptInside(&screen)
}

// where the close cross sits at the end of a title band
pub(crate) fn closeRect(band: Rect) -> Rect { Rect::new(band.right() - band.h, band.y, band.h, band.h) }

// the close cross of a title band, its red hover fill stays above the accent rule like the band it sits in
pub(crate) fn closeMark(painter: &mut Painter, theme: &Theme, band: Rect, danger: f32) {
    let skin: Style = theme.style;
    let close: Rect = closeRect(band);
    let red: Color = theme.palette.get(Slot::Danger);
    let fill: Rect = Rect::new(close.x, close.y, close.w, close.h - theme.sizes.bar);
    painter.rect(fill, red.withAlpha(red.m_a * danger));

    let cross: Color = theme.palette.get(Slot::MutedText).lerp(theme.palette.get(Slot::Text), danger);
    glyph::cross(painter, close.center(), theme.sizes.icon, theme.sizes.border * skin.glyph.stroke, cross, &skin);
}

impl<'f> Ui<'f> {
    // a floating window with a title band, moved by the band and resized by its sides, open false closes it,
    // and so does its cross or an escape no other widget took while it is the window in front
    pub fn window(&mut self, title: &str, open: &mut bool, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        let theme: Theme = *self.theme();
        self.windowSized(title, Vec2::new(theme.sizes.window_width, theme.sizes.window_height), open, add)
    }

    // the same opening at the given size, kept inside the screen
    pub fn windowSized(
        &mut self,
        title: &str,
        size: Vec2,
        open: &mut bool,
        add: impl FnOnce(&mut Self),
    ) -> Response<'_, 'f> {
        let id: Id = self.makeId(("window", title));
        let screen: Rect = self.screen();
        let default: Vec2 = size.min(screen.size());
        let rect: Rect = self.kept::<Placement>(id).m_rect.unwrap_or(Rect::centered(screen.center(), default));
        if !*open {
            return self.add(ItemState::new(id, rect, true), Look::None);
        }

        // opens and closes over its size
        let state: ItemState = self.floating(id, rect, |ui| {
            ui.surface(id, ui.exit(Part::Window, Exit::Frame(spring::extent(rect.w, rect.h))), |ui| {
                ui.sheetScope(Part::Window, id, rect, None, |ui| ui.windowBody(id, rect, title, open, add))
            })
        });
        self.add(state, Look::None).note(Role::Window, title, false)
    }

    // the band, close and grip input, the frame and the scrolled body of an open window
    fn windowBody(
        &mut self,
        id: Id,
        rect: Rect,
        title: &str,
        open: &mut bool,
        add: impl FnOnce(&mut Self),
    ) -> ItemState {
        let theme: Theme = *self.theme();
        let screen: Rect = self.screen();
        let band: Rect = Rect::new(rect.x, rect.y, rect.w, theme.sizes.title_band);

        let (resized, edges): (Option<Rect>, Edges) = self.resizeWindow(id, rect);
        let closed: ItemState = self.interact(id.with("close"), closeRect(band), Sense::click());
        let state: ItemState = self.interact(id.with("band"), band, Sense::drag());

        self.m_gui.m_windows.push(id);

        let dismissed: bool = self.m_gui.m_dismiss.take_if(|front| *front == id).is_some();
        if closed.m_clicked || dismissed {
            *open = false;
        }

        // from the grab point so the window comes back from the screen edge
        let point: Vec2 = self.events().pointer().unwrap_or(rect.pos());
        let pressed: bool = state.m_pressed && self.events().button(PointerButton::Primary).m_pressed;
        let grab: &mut Grab = self.kept::<Grab>(id);
        if pressed {
            grab.0 = point - rect.pos();
        }
        let moved: Vec2 = if state.m_dragged {
            point - grab.0
        } else {
            rect.pos()
        };
        let next: Rect = settle(resized.unwrap_or(Rect::fromPosSize(moved, rect.size())), screen);
        self.kept::<Placement>(id).m_rect = Some(next);

        let danger: f32 = self.lightOf(Part::Hover, closed.m_id.with(super::lights::HOVER), closed.m_hovered);
        self.windowFrame(next, title, danger);

        let body: Rect = Rect::new(next.x, next.y + band.h, next.w, next.h - band.h);
        let ground: Option<Color> = theme.style.float.fill.map(|tint| tint.color(&theme.palette));
        let ground: Option<Color> = self.ground(ground);

        self.painter().pushClip(body);
        self.inside("body", body.inset(theme.spacing.md), |ui| {
            ui.fill().scroll(Scroll::Vertical, add);
        });
        self.painter().popClip();

        self.ground(ground);

        drawEdges(self.painter(), next, edges, theme.palette.get(Slot::Accent), &theme.style);

        self.block(next);
        state
    }

    // the rect a held side or corner drags the window to and the sides to light
    fn resizeWindow(&mut self, id: Id, rect: Rect) -> (Option<Rect>, Edges) {
        let theme: Theme = *self.theme();
        let style: WindowStyle = theme.style.window;
        let corner: f32 = theme.sizes.grip * style.corner;
        let grip: Rect = Rect::new(rect.right() - corner, rect.bottom() - corner, corner, corner);
        let edges: Edges = match self.events().pointer() {
            Some(point) if grip.contains(point) => Edges { m_right: true, m_bottom: true, ..Edges::default() },
            Some(point) if rect.contains(point) => Edges::at(rect, point, style.reach),
            _ => Edges::default(),
        };
        let grab: Id = id.with("edges");
        let held: Resize = *self.kept::<Resize>(grab);
        if !edges.any() && !held.m_edges.any() {
            return (None, edges);
        }

        let state: ItemState = self.interact(grab, rect, Sense::drag());
        let point: Vec2 = self.events().pointer().unwrap_or(held.m_from);
        let hold: Resize = match (state.m_pressed, held.m_edges.any()) {
            (true, true) => held,
            (true, false) => Resize { m_edges: edges, m_from: point, m_start: rect },
            (false, _) => Resize::default(),
        };
        *self.kept::<Resize>(grab) = hold;

        let shown: Edges = if hold.m_edges.any() {
            hold.m_edges
        } else {
            edges
        };
        self.setCursor(shown.cursor());

        let least: Vec2 = Vec2::splat(theme.sizes.window_min);
        let sized = || hold.m_edges.resize(hold.m_start, point - hold.m_from, least);
        let next: Option<Rect> = hold.m_edges.any().then(|| hold.m_edges.bounded(sized(), self.screen()));
        let lit: bool = state.m_hovered || state.m_pressed;
        (next, if lit { shown } else { Edges::default() })
    }

    // the window background, band with its accent rule, title, close cross and resize mark
    fn windowFrame(&mut self, rect: Rect, title: &str, danger: f32) {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let band: Rect = Rect::new(rect.x, rect.y, rect.w, theme.sizes.title_band);
        let pad: f32 = theme.spacing.md;
        let room: Rect = Rect::new(band.x + pad, band.y, (closeRect(band).x - band.x - pad * 2.0).max(0.0), band.h);
        let ink: Color = theme.palette.get(Slot::Text);
        let radius: f32 = theme.windowRadius();
        let corner: f32 = theme.sizes.grip * skin.window.corner;
        let mark: Vec2 = Vec2::new(rect.right(), rect.bottom()) - Vec2::splat(theme.sizes.grip * 0.5);
        let painter: &mut Painter = self.painter();
        let border: f32 = theme.sizes.border;
        let metrics: BoxMetrics = painter.metrics(rect, radius, border);

        let look: FloatStyle = theme.style.float;
        let edge: Color = theme.tinted(theme.style.window.edge.or(look.edge), Slot::Border);
        let page: Color = look.fill.map_or(theme.panelFill(), |tint| tint.color(&theme.palette));

        painter.framed(rect, radius, border, theme.palette.get(Slot::Window), edge);

        super::bandIn(painter, &theme, &metrics, band.h, theme.glow());

        closeMark(painter, &theme, band, danger);

        let body: Rect = Rect::new(rect.x, band.bottom(), rect.w, rect.h - band.h);
        painter.part(&metrics, body, page);
        painter.footShade(&metrics, page);

        super::floatLine(painter, &theme, rect);

        painter.line(mark - Vec2::new(corner, 0.0), mark - Vec2::new(0.0, corner), border, ink);

        self.caption(room, title, TextStyle::Heading, Align::Start, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::new(0.0, 0.0, 40.0, 30.0);

    #[test]
    fn windowsStayOnScreen() {
        assert_eq!(settle(Rect::new(7.0, 6.0, 20.0, 10.0), SCREEN), Rect::new(7.0, 6.0, 20.0, 10.0));
        assert_eq!(settle(Rect::new(35.0, 5.0, 20.0, 10.0), SCREEN).x, 20.0);
        assert_eq!(settle(Rect::new(5.0, 5.0, 90.0, 90.0), SCREEN), SCREEN);
    }
}
