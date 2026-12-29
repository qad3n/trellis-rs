// a canvas over a world bigger than the screen such as a map: the wheel zooms about the pointer, the right or middle
// button pans, fits and jumps glide to their place and a pan follows the hand
use crate::context::{Id, Ui};
use crate::host::PointerButton;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::widgets::Look;
use trellis_core::Vec2;
use trellis_core::math::Rect;

mod limits {
    // the zoom grows by this much for each logical pixel the wheel turns
    pub const WHEEL: f32 = 1.0015;
    pub const MIN_ZOOM: f32 = 0.05;
    pub const MAX_ZOOM: f32 = 8.0;
    pub const HALF: f32 = 0.5;
}

const PANS: [PointerButton; 2] = [PointerButton::Secondary, PointerButton::Middle];

// where the view of a board stands, kept by the page that owns the board
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    // the world point at the top left of the canvas
    m_origin: Vec2,
    m_zoom: f32,
    m_min: f32,
    m_max: f32,
    // the size of the world the next frame fits in view
    m_fit: Option<Vec2>,
    // the world point the next frame centres on
    m_centre: Option<Vec2>,
    m_known: bool,
    // the view still frames the last fit, so a canvas that changes size fits again
    m_fitted: bool,
    m_size: Vec2,
    // a pan button went down over the canvas
    m_held: bool,
}

impl Default for Board {
    fn default() -> Self { Self::new() }
}

// the view a board shows this frame, for mapping world points to the screen and back
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub m_rect: Rect,
    pub m_origin: Vec2,
    pub m_zoom: f32,
}

impl View {
    pub fn screen(&self, world: Vec2) -> Vec2 { self.m_rect.pos() + (world - self.m_origin) * self.m_zoom }

    pub fn world(&self, screen: Vec2) -> Vec2 { self.m_origin + (screen - self.m_rect.pos()) / self.m_zoom }

    // a world rect on the screen
    pub fn area(&self, world: Rect) -> Rect { Rect::fromPosSize(self.screen(world.pos()), world.size() * self.m_zoom) }

    // the world rect the canvas shows
    pub fn shown(&self) -> Rect { Rect::fromPosSize(self.m_origin, self.m_rect.size() / self.m_zoom) }
}

impl Board {
    pub fn new() -> Self {
        Self {
            m_origin: Vec2::ZERO,
            m_zoom: 1.0,
            m_min: limits::MIN_ZOOM,
            m_max: limits::MAX_ZOOM,
            m_fit: None,
            m_centre: None,
            m_known: false,
            m_fitted: false,
            m_size: Vec2::ZERO,
            m_held: false,
        }
    }

    pub fn withZoom(mut self, min: f32, max: f32) -> Self {
        self.m_min = min;
        self.m_max = max;
        self
    }

    pub fn zoom(&self) -> f32 { self.m_zoom }

    // the whole world of this size in view on the next frame
    pub fn fit(&mut self, extent: Vec2) { self.m_fit = Some(extent); }

    // this world point in the middle of the view on the next frame
    pub fn centre(&mut self, world: Vec2) { self.m_centre = Some(world); }

    // true until the board has been shown once or after a fit was asked for
    pub fn fresh(&self) -> bool { !self.m_known || self.m_fit.is_some() }

    fn apply(&mut self, rect: Rect) {
        if let Some(extent) = self.m_fit.take() {
            let wide: f32 = rect.w / extent.x.max(1.0);
            let tall: f32 = rect.h / extent.y.max(1.0);
            self.m_zoom = wide.min(tall).clamp(self.m_min, self.m_max);
            self.m_origin = (extent - rect.size() / self.m_zoom) * limits::HALF;
            self.m_fitted = true;
        }

        if let Some(world) = self.m_centre.take() {
            self.m_origin = world - rect.size() * limits::HALF / self.m_zoom;
            self.m_fitted = false;
        }
    }

    fn zoomAt(&mut self, rect: Rect, screen: Vec2, wheel: f32) {
        let anchor: Vec2 = self.m_origin + (screen - rect.pos()) / self.m_zoom;

        self.m_zoom = (self.m_zoom * limits::WHEEL.powf(wheel)).clamp(self.m_min, self.m_max);
        self.m_origin = anchor - (screen - rect.pos()) / self.m_zoom;
    }

    fn view(&self, rect: Rect) -> View { View { m_rect: rect, m_origin: self.m_origin, m_zoom: self.m_zoom } }
}

impl<'f> Ui<'f> {
    // room for a board of the desired size over a world of the extent, fitted the first time it shows. the closure
    // draws with the view of this frame, gliding while a fit, jump or wheel zoom settles
    pub fn board(
        &mut self,
        board: &mut Board,
        desired: Vec2,
        extent: Vec2,
        draw: impl FnOnce(&mut Painter, &ItemState, &View),
    ) -> Response<'_, 'f> {
        let id: Id = self.makeId("board");
        let rect: Rect = self.place(desired);
        let state: ItemState = self.interact(id, rect, Sense::drag());
        let resized: bool = board.m_fitted && board.m_size != rect.size();
        if !board.m_known || resized {
            board.m_fit = board.m_fit.or(Some(extent));
            board.m_known = true;
        }

        board.m_size = rect.size();

        board.apply(rect);

        let held: bool = self.pan(board, &state, rect);
        let view: View = self.camera(id, board, rect, held);
        let painter: &mut Painter = &mut self.m_gui.m_painter;
        painter.pushClip(rect);

        draw(painter, &state, &view);

        painter.popClip();
        self.add(state, Look::None)
    }

    // the right or middle button drags the world along and the wheel zooms about the pointer, true while a pan
    // follows the hand
    fn pan(&mut self, board: &mut Board, state: &ItemState, rect: Rect) -> bool {
        let pointer: Option<Vec2> = self.m_gui.m_input.pointer();
        let over: bool = pointer.is_some_and(|at| self.reaches(rect, at));
        let pressed = |button: PointerButton| self.m_gui.m_input.button(button).m_pressed;
        let down = |button: PointerButton| self.m_gui.m_input.button(button).m_down;
        let (began, stays): (bool, bool) = (PANS.into_iter().any(pressed), PANS.into_iter().any(down));
        board.m_held = stays && (board.m_held || (began && over));

        let dragging = |button: PointerButton| self.m_gui.m_input.button(button).m_dragging;
        let panning: bool = board.m_held && PANS.into_iter().any(dragging);
        if panning {
            board.m_origin -= self.m_gui.m_input.delta() / board.m_zoom;
            board.m_fitted = false;

            self.repaint();
        }

        let wheel: f32 = if over && state.m_enabled {
            self.eventsMut().takeWheel().y
        } else {
            0.0
        };
        if let Some(at) = pointer.filter(|_| wheel != 0.0) {
            board.zoomAt(rect, at, wheel);

            board.m_fitted = false;
        }

        panning
    }

    // the shown view glides to where the board stands, as a marker of the world rect it frames
    fn camera(&mut self, id: Id, board: &Board, rect: Rect, held: bool) -> View {
        let goal: View = board.view(rect);
        let shown: Rect = self.marker(id.with("camera"), goal.shown(), held);
        let zoom: f32 = if shown.w > 0.0 {
            rect.w / shown.w
        } else {
            goal.m_zoom
        };
        View { m_rect: rect, m_origin: shown.pos(), m_zoom: zoom }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CANVAS: Rect = Rect::new(10.0, 20.0, 200.0, 100.0);
    const NOTCHES: f32 = 200.0;
    const CLOSE: f32 = 0.001;

    #[test]
    fn aFitShowsTheWholeWorldInTheMiddle() {
        let mut board: Board = Board::new();
        board.fit(Vec2::new(400.0, 100.0));
        board.apply(CANVAS);

        assert_eq!(board.m_zoom, 0.5);
        assert_eq!(board.view(CANVAS).screen(Vec2::new(200.0, 50.0)), CANVAS.center());
    }

    #[test]
    fn theWheelKeepsThePointUnderThePointerStill() {
        let mut board: Board = Board::new();
        let pointer: Vec2 = Vec2::new(60.0, 70.0);
        let before: Vec2 = board.view(CANVAS).world(pointer);

        board.zoomAt(CANVAS, pointer, NOTCHES);

        let after: Vec2 = board.view(CANVAS).world(pointer);
        assert!((before - after).length() < CLOSE);
        assert!(board.m_zoom > 1.0);
    }

    #[test]
    fn aCentreJumpPutsThePointInTheMiddle() {
        let mut board: Board = Board::new();
        board.centre(Vec2::new(500.0, 500.0));
        board.apply(CANVAS);

        assert_eq!(board.view(CANVAS).world(CANVAS.center()), Vec2::new(500.0, 500.0));
    }
}
