use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::layout::Align;
use crate::paint::{Painter, grid};
use crate::response::{ItemState, Response, Sense};
use crate::theme::shape::TitlePlace;
use crate::theme::style::CardStyle;
use crate::theme::{Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// room above a box its border title stands in
pub(crate) fn lift(theme: &Theme) -> f32 {
    match theme.style.card.title {
        TitlePlace::Border => theme.style.card.lift,
        TitlePlace::Bar => 0.0,
    }
}

// boxes of one menu block from top to bottom
#[derive(Debug)]
pub(crate) struct Split {
    // region that holds rows
    pub(crate) m_depth: usize,
    m_boxes: Vec<Rect>,
}

impl Split {
    pub(crate) fn new(depth: usize, frame: Rect) -> Self { Self { m_depth: depth, m_boxes: vec![frame] } }

    pub(crate) fn boxes(&self) -> &[Rect] { &self.m_boxes }

    // last box ends and next one takes rest
    pub(crate) fn cut(&mut self, end: f32, start: f32) -> Rect {
        let last: Rect = self.m_boxes.last().copied().unwrap_or_default();
        if let Some(open) = self.m_boxes.last_mut() {
            open.h = end - last.y;
        }

        let next: Rect = Rect::new(last.x, start, last.w, (last.bottom() - start).max(0.0));
        self.m_boxes.push(next);
        next
    }
}

// content box with inner line
pub(crate) fn casing(painter: &mut Painter, theme: &Theme, rect: Rect, fill: Color, edge: Color) {
    let border: f32 = theme.sizes.border;
    painter.framed(rect, border, fill, edge);

    if let Some(line) = theme.style.card.line {
        let width: f32 = grid::snapSize(border, painter.scale());
        painter.border(rect.inset(width), border, line.color(&theme.palette));
    }
}

impl<'f> Ui<'f> {
    // title of the box around the content in place of a header row
    pub(crate) fn boxTitle(&mut self, id: Id, frame: Rect, text: &str, trailing: &str) -> Response<'_, 'f> {
        let theme: Theme = *self.theme();
        let look: CardStyle = theme.style.card;
        let bar: bool = look.title == TitlePlace::Bar;
        let (top, height): (f32, f32) = if bar {
            (frame.y, look.height)
        } else {
            (frame.y + theme.sizes.border * 0.5 - look.lift, look.lift * 2.0)
        };
        let width: f32 = self.available().w;
        self.place(Vec2::new(width, if bar { height } else { 0.0 }));

        self.region().abut();

        let rect: Rect = Rect::new(frame.x, top, frame.w, height);
        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::BoxTitle { text: text.to_string(), trailing: trailing.to_string() })
    }
}

pub(crate) fn paintTitle(ui: &mut Ui<'_>, item: &Item, text: &str, trailing: &str) {
    let theme: Theme = *ui.theme();
    let look: CardStyle = theme.style.card;
    let rect: Rect = item.m_state.m_rect;
    if look.title == TitlePlace::Bar {
        band(ui.painter(), &theme, rect);
    }

    // text taller than its rect shrinks
    let tall: f32 = rect.h.max(theme.sizes.header);
    let top: f32 = rect.center().y - tall * 0.5 + look.drop - look.rise;
    let line: f32 = rect.center().y - theme.sizes.border * 0.5;
    let room: Rect = Rect::new(rect.x + look.left, top, (rect.w - look.left * 2.0).max(0.0), tall);
    let past: f32 = if text.is_empty() {
        0.0
    } else {
        ui.measure(look.text, text).x + look.gap * 2.0
    };
    let rest: Rect = room.splitLeft(past).1;
    for (room, text, align, ink) in [
        (room, text, Align::Start, theme.tinted(look.ink, Slot::HeaderTitle)),
        (rest, trailing, Align::End, theme.palette.get(Slot::MutedText)),
    ] {
        if text.is_empty() || room.w <= 0.0 {
            continue;
        }

        let shown: String = ui.fit(look.text.face(), look.text.size(&theme.fonts), text, room.w);
        if look.title == TitlePlace::Border {
            let wide: f32 = ui.measure(look.text, &shown).x.min(room.w);
            let x: f32 = if align == Align::Start {
                room.x
            } else {
                room.right() - wide
            };
            cut(ui.painter(), &theme, Rect::new(x - look.gap, line, wide + look.gap * 2.0, 0.0));
        }

        ui.captionEdged(room, &shown, look.text, align, ink, look.relief);
    }
}

// opens box lines behind a title
fn cut(painter: &mut Painter, theme: &Theme, rect: Rect) {
    let width: f32 = grid::snapSize(theme.sizes.border, painter.scale());
    let lines: f32 = if theme.style.card.line.is_some() {
        2.0
    } else {
        1.0
    };
    painter.rect(Rect::new(rect.x, rect.y, rect.w, width * lines), theme.blockTone());
}

fn band(painter: &mut Painter, theme: &Theme, rect: Rect) {
    let look: CardStyle = theme.style.card;
    let width: f32 = grid::snapSize(theme.sizes.border, painter.scale());
    let inner: Rect = Rect::new(rect.x + width, rect.y + width, rect.w - width * 2.0, rect.h - width);
    painter.rect(inner, theme.tinted(look.bar, Slot::TitleBar));
}
