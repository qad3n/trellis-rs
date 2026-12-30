use super::glyph;
use crate::context::{Id, Ui};
use crate::layout::{Align, Stack, WIDE};
use crate::motion::Part;
use crate::paint::{Painter, grid};
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, FontSet, TextStyle};
use crate::theme::style::ScrollStyle;
use crate::theme::{Slot, Style, Theme};
use std::cell::RefMut;
use std::hash::BuildHasher;
use std::ops::Range;
use trellis_core::math::easing::edgeWeight;
use trellis_core::math::{Color, Rect, spring};
use trellis_core::{FxBuildHasher, FxHashMap, Vec2};

mod fade {
    pub const SLICES: usize = 16;
}

mod bar {
    // presence under which a bar is gone
    pub const FAINT: f32 = 0.004;
}

mod arrow {
    use trellis_core::Vec2;

    pub const SIZE: Vec2 = Vec2::new(5.0, 3.0);
    // from right side then from the near end
    pub const SIDE: f32 = 17.0;
    pub const END: f32 = 9.0;
    pub const SHADE: f32 = 1.0;
}

// which axes a scroll area moves along
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scroll {
    #[default]
    Vertical,
    Horizontal,
    Both,
}

impl Scroll {
    fn vertical(self) -> bool { self != Self::Horizontal }

    fn horizontal(self) -> bool { self != Self::Vertical }
}

// content of scroll area
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fill {
    Page,
    // full width list rows
    Rows,
}

impl Fill {
    // gutter and fade band
    fn ends(self, look: &ScrollStyle) -> [f32; 2] {
        match self {
            Self::Page => [look.gutter, look.band],
            Self::Rows => [look.beside(), look.rows_band.unwrap_or(look.band)],
        }
    }
}

// offset and sizes one scroll area measured last frame
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ScrollState {
    m_offset: Vec2,
    m_content: Vec2,
    m_view: Vec2,
}

// where one bar draws and how much of it shows
#[derive(Clone, Copy, Debug)]
struct Bar {
    m_id: Id,
    m_track: Rect,
    m_upright: bool,
    m_light: f32,
}

// one bar's thumb as last shown and where a hand holds it
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Knob {
    m_start: f32,
    m_size: f32,
    m_track: f32,
    m_grab: Option<f32>,
}

// line heights of a log measured once per text, kept while the width and text size stay
#[derive(Default)]
struct LogHeights {
    m_stamp: [u32; 3],
    m_heights: FxHashMap<u64, f32>,
    // last frame's heights, swapped with the live map so neither grows past the lines kept
    m_spare: FxHashMap<u64, f32>,
    // where each line starts and one past the last, gaps included
    m_tops: Vec<f32>,
}

// how tall one log line stands at a width, wrapped only when it does not fit as the text widget does
fn lineHeight(fonts: &mut FontSet, face: Face, size: f32, text: &str, width: f32) -> f32 {
    let single: Vec2 = fonts.measure(face, size, text);
    if single.x > width && width > 0.0 {
        return fonts.measureWrapped(face, size, text, width).y;
    }

    single.y
}

// the lines whose span meets the view, tops holds each line's start and the end after the last
fn shownLines(tops: &[f32], from: f32, to: f32) -> Range<usize> {
    let count: usize = tops.len().saturating_sub(1);
    let first: usize = tops.partition_point(|top| *top <= from).saturating_sub(1);
    let last: usize = tops.partition_point(|top| *top < to).min(count);
    first.min(last)..last
}

// the rows of a virtual list that show in the view, one past each edge never drawn
fn visible(offset: f32, view: f32, row: f32, count: usize) -> Range<usize> {
    if row <= 0.0 || count == 0 {
        return 0..0;
    }

    let first: usize = ((offset / row).floor().max(0.0) as usize).min(count);
    let last: usize = (((offset + view) / row).ceil().max(0.0) as usize).min(count);
    first..last.max(first)
}

// start and length of a scroll thumb along its track, never shorter than the least length
fn thumb(view: f32, content: f32, offset: f32, track: f32, least: f32) -> (f32, f32) {
    if content <= view || content <= 0.0 {
        return (0.0, track);
    }

    let length: f32 = (track * view / content).clamp(least.min(track), track);
    let travel: f32 = content - view;
    let start: f32 = (offset / travel).clamp(0.0, 1.0) * (track - length);
    (start, length)
}

// the offset a held thumb asks for
fn dragged(at: f32, grab: f32, range: f32, limit: f32) -> f32 {
    if range <= 0.0 {
        return 0.0;
    }

    ((at - grab) / range).clamp(0.0, 1.0) * limit
}

// the offset that keeps a span in view, moving as little as it can
fn reveal(offset: f32, view: f32, span: Range<f32>) -> f32 {
    if span.start < offset {
        return span.start;
    }

    if span.end > offset + view {
        return span.end - view;
    }
    offset
}

// small arrow near right end of a view edge
fn arrowAt(view: Rect, top: bool) -> Rect {
    let y: f32 = if top {
        view.y + arrow::END - arrow::SIZE.y
    } else {
        view.bottom() - arrow::END
    };
    Rect::fromPosSize(Vec2::new(view.right() - arrow::SIDE, y), arrow::SIZE)
}

impl<'f> Ui<'f> {
    // a clipped view that scrolls its content with the wheel and the bar thumbs
    pub fn scroll(&mut self, axes: Scroll, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        self.scrollBody(axes, false, add)
    }

    // a vertical scroll that stays at the bottom while content grows if it was already there, for logs
    pub fn scrollEnd(&mut self, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        self.scrollBody(Scroll::Vertical, true, add)
    }

    // a log of text lines that keeps to its end while lines arrive and only builds the lines in view,
    // each wrapped to the width like plain text in a column
    pub fn scrollLog<'t>(
        &mut self,
        count: usize,
        style: TextStyle,
        line: impl Fn(usize) -> (&'t str, Slot),
    ) -> Response<'_, 'f> {
        let id: Id = self.makeId("log");
        self.scrolled(Scroll::Vertical, true, None, Fill::Page, |ui, region, view| {
            let mut heights: LogHeights = std::mem::take(ui.kept::<LogHeights>(id));
            ui.measureLog(&mut heights, count, style, region.w, &line);

            let gap: f32 = ui.theme().spacing.sm;
            let tops: &[f32] = &heights.m_tops;
            for index in shownLines(tops, view.y - region.y, view.bottom() - region.y) {
                let (text, slot): (&str, Slot) = line(index);
                let height: f32 = tops[index + 1] - tops[index] - gap;
                let rect: Rect = Rect::new(region.x, region.y + tops[index], region.w, height);
                ui.id(index, |ui| {
                    ui.inside("line", rect, |ui| {
                        ui.text(text, style, slot);
                    })
                });
            }

            let total: f32 = (tops[count] - gap).max(0.0);

            *ui.kept::<LogHeights>(id) = heights;
            Vec2::new(region.w, total)
        })
    }

    fn measureLog<'t>(
        &mut self,
        heights: &mut LogHeights,
        count: usize,
        style: TextStyle,
        width: f32,
        line: &impl Fn(usize) -> (&'t str, Slot),
    ) {
        let size: f32 = style.size(&self.theme().fonts);
        let gap: f32 = self.theme().spacing.sm;
        let stamp: [u32; 3] = [width.to_bits(), size.to_bits(), self.zoom().to_bits()];
        if heights.m_stamp != stamp {
            heights.m_stamp = stamp;

            heights.m_heights.clear();
        }

        std::mem::swap(&mut heights.m_heights, &mut heights.m_spare);

        heights.m_heights.clear();

        heights.m_tops.clear();
        heights.m_tops.push(0.0);

        let mut fonts: RefMut<'_, FontSet> = self.fonts();
        for index in 0..count {
            let text: &str = line(index).0;
            let key: u64 = FxBuildHasher.hash_one(text);
            let known: Option<f32> = heights.m_heights.get(&key).or_else(|| heights.m_spare.get(&key)).copied();
            let height: f32 = known.unwrap_or_else(|| lineHeight(&mut fonts, style.face(), size, text, width));
            heights.m_heights.insert(key, height);

            let top: f32 = heights.m_tops[index];
            heights.m_tops.push(top + height + gap);
        }
    }

    // a vertical list that only builds the rows in view, every row is the given height
    pub fn scrollRows(&mut self, count: usize, row: f32, add: impl FnMut(&mut Self, usize)) -> Response<'_, 'f> {
        self.rows(count, row, None, Id::new, add)
    }

    // the same with a key per row such as an id of its name, so rows that join the list light in
    pub fn scrollRowsKeyed(
        &mut self,
        count: usize,
        row: f32,
        key: impl Fn(usize) -> Id,
        add: impl FnMut(&mut Self, usize),
    ) -> Response<'_, 'f> {
        self.rows(count, row, None, key, add)
    }

    // like scroll rows and scrolled so the given row shows
    pub(crate) fn rows(
        &mut self,
        count: usize,
        row: f32,
        show: Option<usize>,
        key: impl Fn(usize) -> Id,
        mut add: impl FnMut(&mut Self, usize),
    ) -> Response<'_, 'f> {
        let arrivals: Id = self.makeId("arrivals");
        let reveal: Option<Range<f32>> = show.map(|index| index as f32 * row..(index + 1) as f32 * row);
        self.scrolled(Scroll::Vertical, false, reveal, Fill::Rows, |ui, region, view| {
            ui.arrivals(arrivals, count);

            let shown: Range<usize> = visible(view.y - region.y, view.h, row, count);
            for index in shown {
                let rect: Rect = Rect::new(region.x, region.y + index as f32 * row, region.w, row);
                let light: f32 = ui.arrive(arrivals, key(index), spring::extent(rect.w, rect.h));
                // a row that joins slides in from the side as it lights
                let slide: f32 = (1.0 - light) * ui.theme().spacing.lg;
                ui.painter().pushOrigin(Vec2::new(slide, 0.0));
                ui.faded(light, |ui| ui.id(index, |ui| ui.inside("row", rect, |ui| add(ui, index))));
                ui.painter().popOrigin();
            }
            Vec2::new(region.w, count as f32 * row)
        })
    }

    fn scrollBody(&mut self, axes: Scroll, follow: bool, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        let align: Align = if axes.horizontal() {
            Align::Start
        } else {
            Align::Stretch
        };
        self.scrolled(axes, follow, None, Fill::Page, |ui, region, _| {
            let stack: Stack = Stack::vertical().withAlign(align);
            ui.stackAt("content", region, stack, add).1
        })
    }

    // runs a body at its scrolled region, the body gets the region and the view and returns its content size
    fn scrolled(
        &mut self,
        axes: Scroll,
        follow: bool,
        show: Option<Range<f32>>,
        fill: Fill,
        add: impl FnOnce(&mut Self, Rect, Rect) -> Vec2,
    ) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let id: Id = self.makeId("scroll");
        let theme: Theme = *self.theme();
        let saved: ScrollState = *self.kept::<ScrollState>(id);
        let bar: f32 = theme.sizes.scrollbar;
        let [gutter, band]: [f32; 2] = fill.ends(&skin.scroll);
        let room: Rect = self.available();
        let tall: f32 = room.h.max(theme.sizes.popup);
        // a view that only scrolls across grows by its bar so the bar never covers the last row
        let across: bool = !axes.vertical() && axes.horizontal() && saved.m_content.x > room.w;
        let (idX, idY): (Id, Id) = (id.with("x"), id.with("y"));
        let below: f32 = if across { bar + gutter } else { 0.0 };
        let desired: Vec2 = Vec2::new(saved.m_content.x.min(room.w), saved.m_content.y.min(tall) + below);
        let rect: Rect = self.place(desired);
        let overY: bool = axes.vertical() && saved.m_content.y > rect.h;
        let lightY: f32 = self.presence(idY.with("presence"), overY, spring::extent(bar, rect.h));
        let showY: bool = overY || lightY > bar::FAINT;
        let overX: bool = axes.horizontal() && saved.m_content.x > rect.w - if showY { bar + gutter } else { 0.0 };
        let lightX: f32 = self.presence(idX.with("presence"), overX, spring::extent(rect.w, bar));
        let showX: bool = overX || lightX > bar::FAINT;
        let sides: Vec2 = Vec2::new(if showY { bar + gutter } else { 0.0 }, if showX { bar + gutter } else { 0.0 });
        let view: Rect = Rect::fromPosSize(rect.pos(), (rect.size() - sides).max(Vec2::ZERO));
        let hover: ItemState = self.interact(id, rect, Sense::hover());

        let limit: Vec2 = (saved.m_content - view.size()).max(Vec2::ZERO);
        let wasEnd: bool = saved.m_offset.y >= (saved.m_content.y - saved.m_view.y).max(0.0);
        let mut offset: Vec2 = saved.m_offset.clamp(Vec2::ZERO, limit);
        if follow && wasEnd {
            offset.y = limit.y;
        }

        // wheel, keys and track pages ease to the target while a thumb drag follows the hand
        let still: bool = !self.prefs().allows(Part::Scroll);
        let shown: Vec2 = Vec2::new(
            self.shown(idX.with("ease"), offset.x, still || self.active() == Some(idX), 1.0),
            self.shown(idY.with("ease"), offset.y, still || self.active() == Some(idY), 1.0),
        )
        .clamp(Vec2::ZERO, limit);

        let scale: f32 = self.m_gui.m_painter.scale();
        let snapped: Vec2 = Vec2::new(grid::roundHalfUp(shown.x * scale), grid::roundHalfUp(shown.y * scale)) / scale;
        let width: f32 = if axes.horizontal() { WIDE } else { view.w };
        let region: Rect = Rect::new(view.x - snapped.x, view.y - snapped.y, width, view.h);

        self.painter().pushClip(view);

        // only what this view draws itself scrolls it
        let outer: Option<Rect> = self.m_gui.m_reveal.take();
        let content: Vec2 = add(self, region, view);
        let limit: Vec2 = (content - view.size()).max(Vec2::ZERO);
        if follow && wasEnd {
            offset.y = limit.y;
        }

        if let Some(span) = show {
            offset.y = reveal(offset.y, view.h, span).clamp(0.0, limit.y);
        }

        if let Some(target) = self.m_gui.m_reveal {
            let top: f32 = target.y - region.y;
            // clear of the bands that fade both ends
            let band: f32 = skin.scroll.band.min(((view.h - target.h) * 0.5).max(0.0));
            offset.y = reveal(offset.y, view.h, top - band..top + target.h + band).clamp(0.0, limit.y);

            let left: f32 = target.x - region.x;
            if axes.horizontal() {
                offset.x = reveal(offset.x, view.w, left..left + target.w).clamp(0.0, limit.x);
            }

            // where it comes to rest for the scroll view around this one
            let rest: Rect = Rect::new(view.x + left - offset.x, view.y + top - offset.y, target.w, target.h);
            self.m_gui.m_reveal = Some(rest);
        } else {
            self.m_gui.m_reveal = outer;
        }
        self.edges(view, shown, (content - view.size()).max(Vec2::ZERO), band);

        self.painter().popClip();

        let sideways: bool = self.events().mods().m_shift || !axes.vertical();
        // nothing to scroll leaves the wheel to the view around it
        let moves: bool = if sideways {
            limit.x > 0.0
        } else {
            limit.y > 0.0
        };
        if hover.m_hovered && moves {
            let wheel: Vec2 = self.eventsMut().takeWheel();
            offset -= if sideways {
                Vec2::new(wheel.y + wheel.x, 0.0)
            } else {
                wheel
            };
        }

        if showY {
            let track: Rect = Rect::new(rect.right() - bar, view.y, bar, view.h);
            let bar: Bar = Bar { m_id: idY, m_track: track, m_upright: true, m_light: lightY };
            offset.y = self.scrollbar(bar, (view.h, content.y), (offset.y, shown.y));
        }

        if showX {
            let track: Rect = Rect::new(view.x, rect.bottom() - bar, view.w, bar);
            let bar: Bar = Bar { m_id: idX, m_track: track, m_upright: false, m_light: lightX };
            offset.x = self.scrollbar(bar, (view.w, content.x), (offset.x, shown.x));
        }

        let next: ScrollState =
            ScrollState { m_offset: offset.clamp(Vec2::ZERO, limit), m_content: content, m_view: view.size() };
        if next != saved {
            *self.kept::<ScrollState>(id) = next;

            self.repaint();
        }
        self.add(hover, super::Look::None)
    }

    // bands at the view's edges fading in while more content lies past them
    fn edges(&mut self, view: Rect, shown: Vec2, limit: Vec2, band: f32) {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let band: f32 = band.min(view.h * 0.5);
        let ground: Color = self.m_gui.m_ground.unwrap_or(theme.panelFill());
        let backdrop: Color = ground.over(theme.palette.get(Slot::Window));
        let above: f32 = (shown.y / skin.scroll.band).clamp(0.0, 1.0);
        let below: f32 = ((limit.y - shown.y) / skin.scroll.band).clamp(0.0, 1.0);
        let painter: &mut Painter = self.painter();
        for (strength, top) in [(above, true), (below, false)] {
            if strength <= 0.0 {
                continue;
            }

            // slices follow the curve between their edges
            let slices: usize = if band > 0.0 { fade::SLICES } else { 0 };
            let slice: f32 = band / fade::SLICES as f32;
            for index in 0..slices {
                let near = |step: usize| backdrop.faded(strength * edgeWeight(step as f32 / fade::SLICES as f32));
                let (from, to): (Color, Color) = (near(index), near(index + 1));
                let depth: f32 = slice * index as f32;
                let y: f32 = if top {
                    view.y + depth
                } else {
                    view.bottom() - depth - slice
                };
                let colors: [Color; 4] = if top {
                    [from, from, to, to]
                } else {
                    [to, to, from, from]
                };
                painter.gradient(Rect::new(view.x, y, view.w, slice), colors);
            }

            let Some(tint) = skin.scroll.arrow else {
                continue;
            };

            let area: Rect = arrowAt(view, top);
            if let Some(shade) = skin.scroll.arrow_shade {
                let step: f32 = if top { arrow::SHADE } else { -arrow::SHADE };
                let behind: Rect = area.translated(Vec2::new(0.0, step));
                glyph::pointer(painter, behind, top, shade.color(&theme.palette).faded(strength));
            }
            glyph::pointer(painter, area, top, tint.color(&theme.palette).faded(strength));
        }
    }

    // draws one bar lit while it is used and returns the target after a thumb drag or a press on the track,
    // sizes are the view and content lengths and offsets the target and the one shown
    fn scrollbar(&mut self, bar: Bar, sizes: (f32, f32), offsets: (f32, f32)) -> f32 {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let Bar { m_id: id, m_track: track, m_upright: upright, m_light: light } = bar;
        let ((view, content), (offset, shown)): ((f32, f32), (f32, f32)) = (sizes, offsets);
        let limit: f32 = (content - view).max(0.0);
        let length: f32 = if upright { track.h } else { track.w };
        let mut knob: Knob = *self.state::<Knob>(id);
        if limit > 0.0 {
            let target: f32 = thumb(view, content, shown, length, skin.scroll.least).1;
            let still: bool = !self.prefs().allows(Part::Scroll);
            let instant: bool = still || knob.m_grab.is_some() || knob.m_track != length;

            knob.m_track = length;
            knob.m_size = self.shown(id.with("thumb"), target, instant, 1.0);
            knob.m_start = (shown / limit).clamp(0.0, 1.0) * (length - knob.m_size);
        }

        let reach: Vec2 = if upright {
            Vec2::new(skin.scroll.reach, 0.0)
        } else {
            Vec2::new(0.0, skin.scroll.reach)
        };
        let hit: Rect = Rect::fromPosSize(track.pos() - reach, track.size() + reach * 2.0);
        let state: ItemState = self.interact(id, hit, Sense::drag());
        let at: Option<f32> = self.events().pointer().map(|pointer| {
            if upright {
                pointer.y - track.y
            } else {
                pointer.x - track.x
            }
        });
        let over = |at: f32| (knob.m_start..knob.m_start + knob.m_size).contains(&at);
        let lit: bool = limit > 0.0 && (knob.m_grab.is_some() || state.m_hovered && at.is_some_and(over));

        // a press past the thumb centres it on the pointer
        let mut next: f32 = offset;
        let held: Option<f32> = at.filter(|_| state.m_pressed && limit > 0.0);
        knob.m_grab = held.map(|at| {
            knob.m_grab.unwrap_or(if over(at) {
                at - knob.m_start
            } else {
                knob.m_size * 0.5
            })
        });
        if let (Some(at), Some(grab)) = (held, knob.m_grab) {
            next = dragged(at, grab, length - knob.m_size, limit);
        }
        *self.state::<Knob>(id) = knob;

        let lit: f32 = self.lightOf(Part::Hover, id.with(super::lights::HOVER), lit);
        let knob: Rect = if upright {
            Rect::new(track.x, track.y + knob.m_start, track.w, knob.m_size)
        } else {
            Rect::new(track.x + knob.m_start, track.y, knob.m_size, track.h)
        };
        self.faded(light, |ui| ui.paintBar(&theme, track, knob, upright, lit));
        next
    }

    // the track around the thumb and the thumb
    fn paintBar(&mut self, theme: &Theme, track: Rect, knob: Rect, upright: bool, lit: f32) {
        let look: ScrollStyle = theme.style.scroll;
        let back: Color = theme.palette.get(Slot::TitleBar);
        let painter: &mut Painter = self.painter();
        let knob: Rect = painter.snap(knob);
        if let Some(tint) = look.track {
            let sides: Vec2 = if upright {
                Vec2::new(look.inset, 0.0)
            } else {
                Vec2::new(0.0, look.inset)
            };
            painter.rect(track, tint.color(&theme.palette));
            painter.rect(knob.insetBy(sides), theme.scrollThumb());
            return;
        }

        let (before, after): (Rect, Rect) = if upright {
            let end: f32 = knob.bottom();
            (
                Rect::new(track.x, track.y, track.w, knob.y - track.y),
                Rect::new(track.x, end, track.w, track.bottom() - end),
            )
        } else {
            let end: f32 = knob.right();
            (
                Rect::new(track.x, track.y, knob.x - track.x, track.h),
                Rect::new(end, track.y, track.right() - end, track.h),
            )
        };
        for part in [before, after].into_iter().filter(|part| part.w > 0.0 && part.h > 0.0) {
            painter.rect(part, back);
        }
        painter.rect(knob, theme.scrollThumb());
        painter.rect(knob, theme.scrollGlow().faded(lit));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: usize = 40;
    const LONG: usize = 4000;

    #[test]
    fn onlyRowsInTheViewAreBuilt() {
        assert_eq!(visible(0.0, 10.0, 2.0, ROWS), 0..5);
        assert_eq!(visible(3.0, 10.0, 2.0, ROWS), 1..7);
        assert_eq!(visible(75.0, 10.0, 2.0, ROWS), 37..ROWS);
        assert_eq!(visible(0.0, 10.0, 0.0, ROWS), 0..0);
        assert_eq!(visible(0.0, 10.0, 2.0, 0), 0..0);

        let far: f32 = (LONG / 2) as f32 * 2.0;
        assert_eq!(visible(far, 4.0, 2.0, LONG).len(), 2);
    }

    #[test]
    fn onlyLogLinesMeetingTheViewAreBuilt() {
        let tops: [f32; 5] = [0.0, 10.0, 30.0, 40.0, 50.0];
        assert_eq!(shownLines(&tops, 0.0, 10.0), 0..1);
        assert_eq!(shownLines(&tops, 15.0, 35.0), 1..3);
        assert_eq!(shownLines(&tops, 45.0, 90.0), 3..4);
        assert_eq!(shownLines(&[0.0], 0.0, 10.0), 0..0);
    }

    #[test]
    fn thumbsShrinkWithContentButNotPastTheLeast() {
        assert_eq!(thumb(10.0, 5.0, 0.0, 10.0, 2.0), (0.0, 10.0));
        assert_eq!(thumb(10.0, 20.0, 0.0, 10.0, 2.0), (0.0, 5.0));
        assert_eq!(thumb(10.0, 20.0, 10.0, 10.0, 2.0), (5.0, 5.0));
        assert_eq!(thumb(10.0, LONG as f32, 0.0, 10.0, 2.0).1, 2.0);
    }

    #[test]
    fn aHeldThumbFollowsThePointerAndStopsAtTheEnds() {
        assert_eq!(dragged(30.0, 10.0, 40.0, 200.0), 100.0);
        assert_eq!(dragged(90.0, 10.0, 40.0, 200.0), 200.0);
        assert_eq!(dragged(0.0, 10.0, 40.0, 200.0), 0.0);
        assert_eq!(dragged(5.0, 0.0, 0.0, 200.0), 0.0);
    }

    #[test]
    fn revealMovesTheLeastItCan() {
        assert_eq!(reveal(0.0, 10.0, 2.0..4.0), 0.0);
        assert_eq!(reveal(0.0, 10.0, 12.0..14.0), 4.0);
        assert_eq!(reveal(8.0, 10.0, 2.0..4.0), 2.0);
    }
}
