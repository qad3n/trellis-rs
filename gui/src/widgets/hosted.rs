use crate::context::{Exit, Hold, Id, OpenLayer, OpenSheet, Ui};
use crate::layout::Align;
use crate::motion::Part;
use crate::paint::{Layer, Tape};
use crate::text::TextStyle;
use crate::theme::{Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, spring};

// a window over the dimmed screen whose band and body the host fills
#[derive(Debug)]
#[must_use]
pub struct OpenWindow {
    m_id: Id,
    m_band: Rect,
    m_body: Rect,
    m_layer: OpenLayer,
    m_depth: u32,
    m_exit: Exit,
    m_tape: Tape,
    m_sheet: OpenSheet,
    m_ground: Option<Color>,
}

impl OpenWindow {
    pub fn band(&self) -> Rect { self.m_band }

    pub fn body(&self) -> Rect { self.m_body }
}

impl Ui<'_> {
    // centred with room for a body of the size, below every floating window and above the rest,
    // the host closes it by drawing it no more
    pub fn beginWindow(&mut self, key: &str, title: &str, size: Vec2) -> OpenWindow {
        let theme: Theme = *self.theme();
        let id: Id = self.makeId(("hosted window", key));
        let screen: Rect = self.screen();
        let height: f32 = theme.sizes.title_band;
        let room: Vec2 = screen.inset(theme.spacing.lg).size();
        let rect: Rect = Rect::centered(screen.center(), Vec2::new(size.x, size.y + height).min(room));
        let (band, body): (Rect, Rect) = rect.splitTop(height);

        let layer: OpenLayer = self.beginLayer(Layer::Windows);
        let depth: u32 = self.m_gui.m_painter.setDepth(0);

        self.block(screen);

        self.holdFocus(id, Hold::Page);

        self.m_gui.m_painter.pushOpenClip(screen);

        let exit: Exit = self.exit(Part::Popups, Exit::Frame(spring::extent(rect.w, rect.h)));
        let tape: Tape = self.beginSurface(id, exit);

        self.scrim(id, rect);

        let sheet: OpenSheet = self.beginSheet(Part::Popups, id, rect, None);
        let ground: Option<Color> = self.ground(theme.style.float.fill.map(|tint| tint.color(&theme.palette)));

        super::dialogBox(self.painter(), &theme, rect);

        let ink: Color = theme.palette.get(Slot::Text);
        self.caption(super::padded(&theme, band), title, TextStyle::Heading, Align::Center, ink);

        OpenWindow {
            m_id: id,
            m_band: band,
            m_body: body,
            m_layer: layer,
            m_depth: depth,
            m_exit: exit,
            m_tape: tape,
            m_sheet: sheet,
            m_ground: ground,
        }
    }

    pub fn endWindow(&mut self, open: OpenWindow) {
        self.ground(open.m_ground);

        self.endSheet(open.m_sheet);

        self.endSurface(open.m_id, open.m_exit, open.m_tape);

        self.m_gui.m_painter.popClip();

        self.m_gui.m_painter.setDepth(open.m_depth);

        self.endLayer(open.m_layer);
    }
}
