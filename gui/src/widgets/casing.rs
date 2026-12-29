use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::layout::Align;
use crate::paint::{Painter, grid};
use crate::response::{ItemState, Response, Sense};
use crate::theme::shape::{Corners, TitlePlace};
use crate::theme::style::CardStyle;
use crate::theme::{Slot, Theme, Tint};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// room above a box its border title stands in
pub(crate) fn lift(theme: &Theme) -> f32 {
    match theme.style.card.title {
        TitlePlace::Border => theme.style.card.lift,
        TitlePlace::Above | TitlePlace::Bar => 0.0,
    }
}

// draws a content box at its radius, then the inner line and corners of the style
pub(crate) fn casing(painter: &mut Painter, theme: &Theme, rect: Rect, draw: impl Fn(&mut Painter, f32)) {
    let radius: f32 = theme.rounding.panel;
    if theme.style.card.corners == Corners::All || radius <= 0.0 {
        draw(painter, radius);

        line(painter, theme, rect, radius);
        return;
    }

    let (top, foot): (Rect, Rect) = rect.splitTop(radius);
    for (part, radius) in [(top, radius), (foot, 0.0)] {
        painter.pushClip(part);

        draw(painter, radius);

        line(painter, theme, rect, radius);

        painter.popClip();
    }
}

fn line(painter: &mut Painter, theme: &Theme, rect: Rect, radius: f32) {
    let border: f32 = theme.sizes.border;
    if let Some(line) = theme.style.card.line {
        let width: f32 = grid::snapSize(border, painter.scale());
        painter.border(rect.inset(width), (radius - width).max(0.0), border, line.color(&theme.palette));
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
            (frame.y - look.lift, look.lift * 2.0)
        };
        let width: f32 = self.available().w;
        let taken: Rect = self.place(Vec2::new(width, if bar { height } else { 0.0 }));
        let side: f32 = taken.x - frame.x;

        self.region().abut();

        let rect: Rect = Rect::new(frame.x, top, taken.w + side * 2.0, height);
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

    let color =
        |tint: Option<Tint>, slot: Slot| tint.map_or(theme.palette.get(slot), |tint| tint.color(&theme.palette));
    // text taller than its rect shrinks
    let tall: f32 = rect.h.max(theme.sizes.header);
    let top: f32 = rect.center().y - tall * 0.5;
    let room: Rect = Rect::new(rect.x + look.left, top, (rect.w - look.left * 2.0).max(0.0), tall);
    for (text, align, ink) in [
        (text, Align::Start, color(look.ink, Slot::HeaderTitle)),
        (trailing, Align::End, theme.palette.get(Slot::MutedText)),
    ] {
        if text.is_empty() {
            continue;
        }

        if look.title == TitlePlace::Border {
            let wide: f32 = ui.measure(look.text, text).x.min(room.w);
            let x: f32 = if align == Align::Start {
                room.x
            } else {
                room.right() - wide
            };
            cut(ui.painter(), &theme, Rect::new(x - look.gap, rect.center().y, wide + look.gap * 2.0, 0.0));
        }

        ui.captionEdged(room, text, look.text, align, ink, look.relief);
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
    painter.rect(Rect::new(rect.x, rect.y, rect.w, width * lines), theme.blockFill());
}

fn band(painter: &mut Painter, theme: &Theme, rect: Rect) {
    let look: CardStyle = theme.style.card;
    let width: f32 = grid::snapSize(theme.sizes.border, painter.scale());
    let radius: f32 = (theme.rounding.panel - width).max(0.0);
    let inner: Rect = Rect::new(rect.x + width, rect.y + width, rect.w - width * 2.0, rect.h - width);
    let fill: Color = look.bar.map_or(theme.palette.get(Slot::TitleBar), |bar| bar.color(&theme.palette));

    painter.pushClip(inner);
    // rounded foot falls outside clip
    painter.roundRect(Rect::new(inner.x, inner.y, inner.w, inner.h + radius), radius, fill);
    painter.popClip();
}
