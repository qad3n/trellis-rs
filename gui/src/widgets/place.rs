use super::edges::{Edges, drawEdges};
use super::{Look, Tone, casing, field, toast};
use crate::context::{Id, Ui};
use crate::layout::Align;
use crate::menu::Backdrop;
use crate::paint::{BoxMetrics, Painter};
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::{Control, Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// one line of text a caller hangs on a point
#[derive(Clone, Copy, Debug)]
pub struct LabelLook {
    pub m_style: TextStyle,
    // none takes the size of the style
    pub m_size: Option<f32>,
    pub m_ink: Color,
    pub m_edge: Option<Color>,
}

// boxes of the theme a caller places itself
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backing {
    Block,
    Sunk,
    Sheet,
    Dialog,
    // a picked row
    Plate,
    // a row under the pointer
    Hover,
    // a tint and an outline in the given colour
    Status,
    // a block filled with the given colour
    Lit,
    // a dialog without its title band
    Popup,
    // a field at rest and one being typed in
    Field,
    Typing,
}

// share of its colour a lit block keeps inside its edge
const LIT: f32 = 0.85;

impl<'f> Ui<'f> {
    pub fn backingAt(&mut self, rect: Rect, backing: Backing, color: Color) {
        let theme: Theme = *self.theme();
        let painter: &mut Painter = self.painter();
        match backing {
            Backing::Block => super::block(painter, &theme, rect),

            Backing::Sunk => casing::casing(painter, &theme, rect, theme.insetFill(), theme.blockEdge()),
            Backing::Sheet => super::sheet(painter, &theme, rect),
            Backing::Dialog => super::dialogBox(painter, &theme, rect),
            Backing::Plate => super::plate(painter, &theme, rect, 1.0),
            Backing::Hover => super::rowBack(painter, &theme, rect, (1.0, 0.0)),
            Backing::Status => super::status(painter, &theme, rect, color),
            Backing::Lit => casing::casing(painter, &theme, rect, color.faded(LIT), color),

            Backing::Popup => {
                super::floatBox(painter, &theme, rect, [Slot::Window, Slot::PopupBorder]);
            }

            Backing::Field => field::casing(painter, &theme, rect, false),
            Backing::Typing => field::casing(painter, &theme, rect, true),
        }
    }

    // text colour of a field being typed in
    pub fn typedInk(&self) -> Color {
        let theme: &Theme = self.theme();
        theme.chrome(Control::Field).m_active.ink(theme.palette.get(Slot::Text))
    }

    // a title band of a height and the body below it inside the frame of a pane
    pub fn paneRoom(&mut self, rect: Rect, height: f32) -> (Rect, Rect) {
        let scale: f32 = self.painter().scale();
        super::within(rect, &self.theme().style, scale).splitTop(height)
    }

    // the window of the menu at a rect of the caller, paint only
    pub fn paneAt(&mut self, rect: Rect, height: f32, backdrop: Option<&Backdrop>) {
        self.flushItem();

        let theme: Theme = *self.theme();
        let (band, body): (Rect, Rect) = self.paneRoom(rect, height);
        self.windowBase(rect, band, backdrop);

        let room: Rect = Rect::new(band.x, band.y, band.w, band.h + body.h);
        let painter: &mut Painter = self.painter();
        let metrics: BoxMetrics = painter.metrics(room, 0.0);
        painter.part(&metrics, body, theme.pageFill());

        self.surround(rect);
    }

    // lit sides of a window ready to resize, left, right, top and bottom
    pub fn edgesAt(&mut self, rect: Rect, [left, right, top, bottom]: [bool; 4], light: f32) {
        self.flushItem();

        let theme: Theme = *self.theme();
        let edges: Edges = Edges { m_left: left, m_right: right, m_top: top, m_bottom: bottom };
        drawEdges(self.painter(), rect, edges, theme.palette.get(Slot::EdgeHighlight).faded(light), &theme.style);
    }

    // the card of a notice in its colour, the glow marks a repeat
    pub fn noticeAt(&mut self, rect: Rect, accent: Color, glow: f32) {
        self.flushItem();

        let theme: Theme = *self.theme();
        toast::card(self.painter(), &theme, rect, accent, glow);
    }

    // a push button at a rect of the caller
    pub fn buttonAt(&mut self, rect: Rect, text: &str, tone: Tone) -> Response<'_, 'f> {
        let id: Id = self.makeId(("button at", text));
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        self.add(state, Look::Button { text: text.to_string(), icon: None });

        self.tone(tone);
        Response::new(self, state)
    }

    // a tick box at a rect, the caller keeps the value
    pub fn checkAt(&mut self, rect: Rect, on: bool, hovered: bool) {
        self.flushItem();

        let id: Id = self.makeId("check at");
        super::check::mark(self, id, rect, on, hovered);
    }

    // a tag in its own colour, paint only
    pub fn tagAt(&mut self, rect: Rect, text: &str, color: Color) {
        self.flushItem();

        super::chips::fill(self, rect, color);

        let ink: Color = self.color(Slot::Text);
        let style: TextStyle = self.theme().style.chip.text;
        self.caption(rect, text, style, Align::Center, ink);
    }

    // a line of text whose share of its own size lies on a point, moved sideways to stay in the clip
    pub fn labelAt(&mut self, at: Vec2, share: Vec2, text: &str, look: LabelLook) -> Rect {
        self.flushItem();

        let face: Face = look.m_style.face();
        let size: f32 = look.m_size.unwrap_or_else(|| look.m_style.size(&self.theme().fonts));
        let extent: Vec2 = self.fonts().extent(face, size, text);
        let mut corner: Vec2 = at - extent * share;
        if let Some(clip) = self.painter().clip() {
            corner.x = corner.x.min(clip.right() - extent.x).max(clip.x);
        }

        match look.m_edge {
            Some(edge) => self.painter().textEdged(corner, face, size, text, look.m_ink, edge),
            None => self.painter().text(corner, face, size, text, look.m_ink),
        }
        Rect::fromPosSize(corner, extent)
    }

    // width and height of a tag
    pub fn tagSize(&mut self, text: &str) -> Vec2 {
        let height: f32 = self.theme().style.chip.height;
        Vec2::new(self.tagWidth(text), height)
    }

    // the pointer is on the rect with nothing above it
    pub fn over(&self, rect: Rect) -> bool {
        self.events().pointer().is_some_and(|pointer: Vec2| self.reaches(rect, pointer))
    }

    // a hover text for something the caller painted
    pub fn tipAt(&mut self, rect: Rect, text: &str) {
        let id: Id = self.makeId(("tip at", text));
        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.offerTip(&state, text);
    }
}
