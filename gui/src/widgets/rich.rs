use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::paint::grid;
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, FontSet, Layout, Markup, Run, TextStyle};
use crate::theme::{Slot, Style, Theme};
use std::ops::Range;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// widths come back from layout a hair short
const SLACK: f32 = 0.5;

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
    // text with b, size and color tags, wrapped like any label
    pub fn rich(&mut self, source: &str, style: TextStyle, slot: Slot) -> Response<'_, 'f> {
        let id: Id = self.makeId(("rich", source));
        let markup: Markup = Markup::parse(source);
        let base: Base = Base { m_face: style.face(), m_size: style.size(&self.theme().fonts) };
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
    let scale: f32 = ui.painter().scale();
    let mut top: f32 = rect.y + ((rect.h - rich.m_height) * 0.5).max(0.0) - skin.touch.lift;
    let lines: Vec<Range<usize>> = base.lines(&mut ui.fonts(), &markup, rich.m_wrap);
    for range in lines {
        let (height, ascent): (f32, f32) = base.line(&mut ui.fonts(), &markup, range.clone());
        let baseline: f32 = grid::roundHalfUp((top + ascent) * scale) / scale;
        let mut x: f32 = rect.x;
        for run in markup.runs(range) {
            let (face, size): (Face, f32) = (base.face(&run), base.size(&run));
            let color: Color = run.m_color.unwrap_or(ink);
            let text: &str = &markup.text()[run.m_range];
            let at: Vec2 = Vec2::new(x, baseline - ui.fonts().line(face, size).1);
            ui.painter().text(at, face, size, text, color);

            x += ui.fonts().extent(face, size, text).x;
        }

        top += height;
    }
}
