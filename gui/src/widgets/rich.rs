use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::paint::{Painter, grid};
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, FontSet, Layout, Markup, Run, TextStyle};
use crate::theme::{Palette, Slot, Style, Theme};
use std::ops::Range;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// widths come back from layout a hair short
const SLACK: f32 = 0.5;
// type never shrinks below this to fit
const SMALLEST: f32 = 9.0;

// shares of the type size
mod underline {
    pub const DROP: f32 = 0.12;
    pub const THICKNESS: f32 = 0.07;
}

#[derive(Clone, Debug)]
pub(crate) struct Rich {
    pub(crate) m_markup: Markup,
    m_base: Base,
    m_slot: Slot,
    m_wrap: Option<f32>,
    m_height: f32,
}

// what a run without tags draws in
#[derive(Clone, Copy, Debug)]
struct Base {
    m_face: Face,
    m_size: f32,
}

impl Base {
    fn face(self, run: &Run) -> Face {
        if run.m_bold && self.m_face == Face::Sans {
            Face::Bold
        } else {
            self.m_face
        }
    }

    fn size(self, run: &Run) -> f32 { run.m_size.unwrap_or(self.m_size) }

    fn width(self, fonts: &mut FontSet, markup: &Markup, range: Range<usize>) -> f32 {
        let text: &str = markup.text();
        markup.runs(range).map(|run| fonts.extent(self.face(&run), self.size(&run), &text[run.m_range]).x).sum()
    }

    // the tallest height and ascent on a line
    fn line(self, fonts: &mut FontSet, markup: &Markup, range: Range<usize>) -> (f32, f32) {
        let tallest: Option<(f32, f32)> = markup
            .runs(range)
            .map(|run| fonts.line(self.face(&run), self.size(&run)))
            .reduce(|tall, line| (tall.0.max(line.0), tall.1.max(line.1)));
        tallest.unwrap_or_else(|| fonts.line(self.m_face, self.m_size))
    }

    fn lines(self, fonts: &mut FontSet, markup: &Markup, wrap: Option<f32>) -> Vec<Range<usize>> {
        let room: f32 = wrap.unwrap_or(f32::INFINITY);
        Layout::ranged(markup.text(), room, |range| self.width(fonts, markup, range)).ranges().collect()
    }

    fn measure(self, fonts: &mut FontSet, markup: &Markup, wrap: Option<f32>) -> Vec2 {
        let mut size: Vec2 = Vec2::ZERO;
        for range in self.lines(fonts, markup, wrap) {
            size.x = size.x.max(self.width(fonts, markup, range.clone()));

            size.y += self.line(fonts, markup, range).0;
        }
        size.ceil()
    }

    // top left corner of the character at a visible byte
    fn spot(self, fonts: &mut FontSet, markup: &Markup, wrap: Option<f32>, at: usize) -> Vec2 {
        let (mut spot, mut top): (Vec2, f32) = (Vec2::ZERO, 0.0);
        for range in self.lines(fonts, markup, wrap) {
            if range.start > at {
                break;
            }

            spot = Vec2::new(self.width(fonts, markup, range.start..at.min(range.end)), top);

            top += self.line(fonts, markup, range).0;
        }
        spot
    }

    // the visible byte of the character under a point
    fn under(self, fonts: &mut FontSet, markup: &Markup, wrap: Option<f32>, point: Vec2) -> Option<usize> {
        let mut top: f32 = 0.0;
        for range in self.lines(fonts, markup, wrap) {
            let height: f32 = self.line(fonts, markup, range.clone()).0;
            if point.y >= top && point.y < top + height {
                return self.along(fonts, markup, range, point.x);
            }
            top += height;
        }
        None
    }

    // the same on one line
    fn along(self, fonts: &mut FontSet, markup: &Markup, line: Range<usize>, x: f32) -> Option<usize> {
        if x < 0.0 || x >= self.width(fonts, markup, line.clone()) {
            return None;
        }

        let from: usize = line.start;
        let starts: Vec<usize> = markup.text()[line].char_indices().map(|(index, _)| from + index).collect();
        let after: usize = starts.partition_point(|start| self.width(fonts, markup, from..*start) <= x);
        starts.get(after.checked_sub(1)?).copied()
    }

    // the byte end of the text that leaves room for an ellipsis
    fn cut(self, fonts: &mut FontSet, markup: &Markup, room: f32) -> usize {
        let text: &str = markup.text();
        let bounds = text.char_indices().map(|(index, _)| index).chain([text.len()]);
        let ends: Vec<usize> = bounds.collect();
        let fitting: usize = ends.partition_point(|end| {
            let cut: Markup = markup.cut(*end);
            self.width(fonts, &cut, 0..cut.text().len()) <= room
        });
        ends[fitting.saturating_sub(1)]
    }
}

impl<'f> Ui<'f> {
    // text with b, i, u, size and color tags, wrapped like any label
    pub fn rich(&mut self, source: &str, style: TextStyle, slot: Slot) -> Response<'_, 'f> {
        let id: Id = self.makeId(("rich", source));
        let markup: Markup = Markup::parse(source);
        let base: Base = self.base(style);
        let single: Vec2 = base.measure(&mut self.fonts(), &markup, None);
        let wrap: Option<f32> = self.breakAt(single.x);
        let desired: Vec2 = match wrap {
            Some(_) => base.measure(&mut self.fonts(), &markup, wrap),
            None => single,
        };
        let lead: f32 = if wrap.is_none() {
            self.region().lead()
        } else {
            0.0
        };
        let rect: Rect = self.place(Vec2::new(desired.x, desired.y.max(lead)));
        let state: ItemState = self.interact(id, rect, Sense::hover());
        let look: Rich = Rich { m_markup: markup, m_base: base, m_slot: slot, m_wrap: wrap, m_height: desired.y };
        self.add(state, Look::Rich(look))
    }
}

// how text meets a rect too small for it
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Snug {
    // smaller type first and an ellipsis after that
    #[default]
    Shrink,
    Cut,
    Wrap,
    Spill,
}

impl Ui<'_> {
    // size of text with tags, in lines of a width when one is given
    pub fn richSize(&mut self, source: &str, style: TextStyle, wrap: Option<f32>) -> Vec2 {
        let base: Base = self.base(style);
        base.measure(&mut self.fonts(), &Markup::parse(source), wrap)
    }

    // top left corner of the character at a byte of the source, from the corner of the text
    pub fn richSpot(&mut self, markup: &Markup, style: TextStyle, wrap: Option<f32>, index: usize) -> Vec2 {
        self.base(style).spot(&mut self.fonts(), markup, wrap, markup.shown(index))
    }

    // byte in the source of the character under a point, from the corner of the text
    pub fn richIndex(&mut self, markup: &Markup, style: TextStyle, wrap: Option<f32>, at: Vec2) -> Option<usize> {
        let shown: Option<usize> = self.base(style).under(&mut self.fonts(), markup, wrap, at);
        shown.and_then(|shown| markup.source(shown))
    }

    fn base(&self, style: TextStyle) -> Base { Base { m_face: style.face(), m_size: style.size(&self.theme().fonts) } }

    fn tagged(&self, text: &str) -> bool { self.m_gui.m_tags && Markup::marked(text) }

    // size of text in lines of a width
    pub(crate) fn linesSize(&mut self, (face, size): (Face, f32), text: &str, wrap: f32) -> Vec2 {
        if !self.tagged(text) {
            return self.fonts().measureWrapped(face, size, text, wrap);
        }

        Base { m_face: face, m_size: size }.measure(&mut self.fonts(), &Markup::parse(text), Some(wrap))
    }

    // text in lines of a width from a top left corner down
    pub(crate) fn linesAt(&mut self, at: Vec2, (face, size): (Face, f32), text: &str, wrap: f32, color: Color) {
        if !self.tagged(text) {
            self.painter().textWrapped(at, face, size, wrap, text, color);
            return;
        }

        let markup: Markup = Markup::parse(text);
        Base { m_face: face, m_size: size }.draw(self, &markup, at, (wrap, 0.0), Some(wrap), (color, None));
    }

    // size of one line without a tag counted
    pub(crate) fn lineSize(&mut self, style: TextStyle, text: &str) -> Vec2 {
        if self.tagged(text) {
            return self.richSize(text, style, None);
        }

        let size: f32 = style.size(&self.theme().fonts);
        self.fonts().measure(style.face(), size, text)
    }

    // a caption whose tags colour it, false when it has none
    pub(crate) fn captionTagged(&mut self, rect: Rect, text: &str, style: TextStyle, align: f32, color: Color) -> bool {
        if !self.tagged(text) {
            return false;
        }

        let lift: f32 = self.theme().style.touch.lift;
        let raised: Rect = Rect::new(rect.x, rect.y - lift, rect.w, rect.h);
        if self.richAt(raised, text, style, Vec2::new(align, 0.5), Snug::Shrink, (color, None)) {
            self.m_cut = Some(text.to_string());
        }
        true
    }

    // text with tags in a rect of the caller, align runs from zero to one on both axes, true when some was cut
    pub fn richAt(
        &mut self,
        rect: Rect,
        source: &str,
        style: TextStyle,
        align: Vec2,
        snug: Snug,
        (color, shadow): (Color, Option<Color>),
    ) -> bool {
        if rect.w <= 0.0 || source.is_empty() {
            return false;
        }

        self.flushItem();

        let mut base: Base = self.base(style);
        let mut markup: Markup = Markup::parse(source);
        let wrap: Option<f32> = (snug == Snug::Wrap).then_some(rect.w);
        let mut size: Vec2 = base.measure(&mut self.fonts(), &markup, wrap);
        if snug == Snug::Shrink {
            while size.x > rect.w + SLACK && base.m_size > SMALLEST {
                base.m_size = (base.m_size * rect.w / size.x).floor().clamp(SMALLEST, base.m_size - 1.0);
                size = base.measure(&mut self.fonts(), &markup, wrap);
            }
        }

        let cuts: bool = matches!(snug, Snug::Shrink | Snug::Cut) && size.x > rect.w + SLACK;
        if cuts {
            let end: usize = base.cut(&mut self.fonts(), &markup, rect.w);
            markup = markup.cut(end);
            size = base.measure(&mut self.fonts(), &markup, wrap);
        }

        let slack: Vec2 = Vec2::new(rect.w - size.x, (rect.h - size.y).max(0.0));
        let origin: Vec2 = Vec2::new(rect.x, rect.y + slack.y * align.y);
        base.draw(self, &markup, origin, (rect.w, align.x), wrap, (color, shadow));
        cuts
    }
}

impl Base {
    // lines from a top left corner down, each aligned in the width
    fn draw(
        self,
        ui: &mut Ui<'_>,
        markup: &Markup,
        origin: Vec2,
        (width, align): (f32, f32),
        wrap: Option<f32>,
        (ink, shadow): (Color, Option<Color>),
    ) {
        let palette: Palette = ui.theme().palette;
        let scale: f32 = ui.painter().scale();
        let mut top: f32 = origin.y;
        let lines: Vec<Range<usize>> = self.lines(&mut ui.fonts(), markup, wrap);
        for range in lines {
            let (height, ascent): (f32, f32) = self.line(&mut ui.fonts(), markup, range.clone());
            let baseline: f32 = grid::roundHalfUp((top + ascent) * scale) / scale;
            let taken: f32 = if align > 0.0 {
                self.width(&mut ui.fonts(), markup, range.clone())
            } else {
                0.0
            };
            let mut x: f32 = origin.x + (width - taken) * align;
            for run in markup.runs(range) {
                let (face, size): (Face, f32) = (self.face(&run), self.size(&run));
                let color: Color = run.m_color.map_or(ink, |color| color.color(&palette).faded(ink.m_a));
                let text: &str = &markup.text()[run.m_range];
                let at: Vec2 = Vec2::new(x, baseline - ui.fonts().line(face, size).1);
                let advance: f32 = ui.fonts().extent(face, size, text).x;
                let pixel: f32 = 1.0 / scale;
                let painter: &mut Painter = ui.painter();
                for (color, shift) in shadow.map(|shadow| (shadow, pixel)).into_iter().chain([(color, 0.0)]) {
                    let at: Vec2 = at + Vec2::splat(shift);
                    if run.m_italic {
                        painter.textSlanted(at, face, size, text, color);
                    } else {
                        painter.text(at, face, size, text, color);
                    }

                    if run.m_underline {
                        let top: f32 = baseline + shift + size * underline::DROP;
                        let thickness: f32 = (size * underline::THICKNESS).max(pixel);
                        painter.stroke(Rect::new(x + shift, top, advance, thickness), color);
                    }
                }

                x += advance;
            }

            top += height;
        }
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, rich: &Rich) {
    let skin: Style = ui.theme().style;
    let rect: Rect = item.m_state.m_rect;
    let theme: Theme = *ui.theme();
    let base: Base = rich.m_base;
    let whole: &Markup = &rich.m_markup;
    let single: bool = rich.m_wrap.is_none() && !whole.text().contains('\n');
    let long: bool = single && base.width(&mut ui.fonts(), whole, 0..whole.text().len()) > rect.w + SLACK;
    let markup: Markup = if long {
        ui.m_cut = Some(whole.text().to_string());

        let end: usize = base.cut(&mut ui.fonts(), whole, rect.w);
        whole.cut(end)
    } else {
        whole.clone()
    };

    let ink: Color = theme.palette.get(rich.m_slot);
    let top: f32 = rect.y + ((rect.h - rich.m_height) * 0.5).max(0.0) - skin.touch.lift;
    base.draw(ui, &markup, Vec2::new(rect.x, top), (rect.w, 0.0), rich.m_wrap, (ink, None));
}
