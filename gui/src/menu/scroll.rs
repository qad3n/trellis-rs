use super::Backdrop;
use crate::context::{Id, Ui};
use crate::host::PointerButton;
use crate::motion::{Clock, Fade, Motion, Part};
use crate::paint::{Painter, grid};
use crate::response::{ItemState, Sense};
use crate::theme::style::{MenuStyle, ScrollStyle};
use crate::theme::{Slot, Style, Theme};
use layout::{bar, fade};
use trellis_core::Vec2;
use trellis_core::math::easing::{edgeWeight, smoothStep};
use trellis_core::math::{Color, Rect, spring};

pub(crate) mod layout {
    pub mod bar {
        // light too faint to draw
        pub const DARK: f32 = 0.004;
        pub const TRACK: f32 = 0.1;
    }

    pub mod fade {
        pub const SLICES: usize = 8;
        pub const TAPERS: usize = 4;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Scroller {
    pub(crate) m_content: f32,
    m_target: f32,
    m_offset: Motion,
    m_length: Motion,
    m_presence: Motion,
    m_hover: Motion,
    m_track: f32,
    // thumb start on track
    m_start: f32,
    // grip point on thumb
    m_grab: Option<f32>,
}

// scroll a page had when it was left
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Seat {
    pub(crate) m_offset: f32,
    m_content: f32,
}

impl Seat {
    pub(crate) fn limit(&self, view: f32) -> f32 { overflow(self.m_content, view) }
}

impl Scroller {
    pub(crate) fn seat(&mut self, clock: &Clock) -> Seat {
        Seat { m_offset: self.m_offset.sample(clock), m_content: self.m_content }
    }

    pub(crate) fn sit(&mut self, seat: Seat, clock: &Clock) {
        self.m_content = seat.m_content;
        self.m_target = seat.m_offset;
        self.m_grab = None;

        self.m_offset.snap(seat.m_offset, clock);
    }

    pub(crate) fn limit(&self, view: f32) -> f32 { overflow(self.m_content, view) }

    pub(crate) fn wheel(&mut self, delta: f32) { self.m_target -= delta; }

    pub(crate) fn reveal(&mut self, top: f32, height: f32, view: f32) {
        self.m_target = self.m_target.min(top).max(top + height - view);
    }

    pub(crate) fn ease(&mut self, limit: f32, clock: &Clock) -> f32 {
        self.m_target = self.m_target.clamp(0.0, limit);
        if self.m_grab.is_some() {
            self.m_offset.snap(self.m_target, clock);
        } else {
            self.m_offset.reel(self.m_target, clock.hand(1.0), clock);
        }

        self.m_offset.sample(clock).clamp(0.0, limit)
    }

    fn rest(&self) -> bool { [self.m_offset, self.m_length, self.m_presence, self.m_hover].iter().all(Motion::rest) }

    fn thumb(&mut self, track: f32, limit: f32, clock: &Clock, skin: &Style) -> f32 {
        let length: f32 = length(track, limit, skin);
        let known: bool = self.m_track > 0.0 && (track - self.m_track).abs() <= bar::TRACK;

        self.m_track = track;

        if known && self.m_grab.is_none() {
            self.m_length.reel(length, clock.hand(1.0), clock);
        } else {
            self.m_length.snap(length, clock);
        }
        self.m_length.sample(clock)
    }

    pub(crate) fn bar(&mut self, ui: &mut Ui<'_>, id: Id, view: Rect, frozen: bool) {
        let theme: Theme = *ui.theme();
        let skin: Style = theme.style;
        let clock: Clock = ui.clock().of(Part::Scroll);
        let limit: f32 = self.limit(view.h);
        let track: Rect = Rect::new(view.right() - theme.sizes.scrollbar, view.y, theme.sizes.scrollbar, view.h);
        let extent: f32 = spring::extent(track.w, track.h);
        let presence: f32 = Fade::release(&mut self.m_presence, limit > 0.0, extent, ui.clock());

        ui.m_gui.m_moving |= !self.rest();

        if presence <= bar::DARK {
            self.m_grab = None;
            return;
        }

        let long: f32 = if limit > 0.0 {
            self.thumb(track.h, limit, &clock, &skin)
        } else {
            self.m_length.goal()
        };
        let travel: f32 = (track.h - long).max(0.0);
        if limit > 0.0 {
            self.m_start = self.m_offset.sample(&clock).clamp(0.0, limit) / limit * travel;
        }

        let thumb: Rect = Rect::new(track.x, track.y + self.m_start.min(travel), track.w, long);
        let hit: Rect = Rect::new(track.x - skin.scroll.reach, track.y, track.w + skin.scroll.reach * 2.0, track.h);
        let state: ItemState = ui.sealed(frozen || limit <= 0.0, |ui| ui.interact(id, hit, Sense::drag()));
        let point: f32 = state.m_pointer.map_or(0.0, |pointer| pointer.y + hit.y);
        self.hold(ui, &state, point, thumb);

        if let Some(grab) = self.m_grab.filter(|_| travel > 0.0) {
            self.m_target = ((point - grab - track.y) / travel).clamp(0.0, 1.0) * limit;
        }

        let over: bool = state.m_hovered && point >= thumb.y && point < thumb.bottom();
        let hover: Clock = ui.clock().of(Part::Hover);
        let lit: f32 = Fade::cut(&mut self.m_hover, over || self.m_grab.is_some(), &hover);
        ui.faded(presence, |ui| paint(ui, track, thumb, lit));
    }

    fn hold(&mut self, ui: &Ui<'_>, state: &ItemState, point: f32, thumb: Rect) {
        if !state.m_pressed {
            self.m_grab = None;
            return;
        }

        if !ui.events().button(PointerButton::Primary).m_pressed {
            return;
        }

        let inside: bool = point >= thumb.y && point < thumb.bottom();
        self.m_grab = Some(if inside {
            point - thumb.y
        } else {
            thumb.h * 0.5
        });
    }

    // fade to page or window picture
    pub(crate) fn fades(&mut self, ui: &mut Ui<'_>, view: Rect, light: f32, behind: Option<(&Backdrop, Rect)>) {
        let skin: Style = ui.theme().style;
        let limit: f32 = self.limit(view.h);
        if limit <= 0.0 {
            return;
        }

        let theme: Theme = *ui.theme();
        let offset: f32 = self.m_offset.sample(ui.clock()).clamp(0.0, limit);
        let backdrop: Color = theme.pageFill().over(theme.palette.get(Slot::Window));
        let width: f32 = view.w - reserve(&theme, true) + skin.scroll.taper * 2.0;
        for (hidden, top) in [(offset, true), (limit - offset, false)] {
            let strength: f32 = (hidden / skin.scroll.band).clamp(0.0, 1.0) * light * light;
            if strength <= 0.0 {
                continue;
            }

            // clip of view may show one pixel more
            let spare: f32 = ui.painter().pixel();
            let y: f32 = if top {
                view.y - spare
            } else {
                view.bottom() - skin.scroll.band
            };
            let band: Rect = Rect::new(view.x - skin.scroll.taper, y, width, skin.scroll.band + spare);
            match behind {
                Some((picture, window)) => {
                    let rows: Vec<(Rect, f32)> = steps(ui.painter(), band, strength, top);

                    picture.blend(ui, window, &rows, theme.pageFill());
                }

                None => shade(ui.painter(), band, backdrop.faded(strength), top, &skin),
            }
        }
    }
}

fn overflow(content: f32, view: f32) -> f32 { (content - view).max(0.0) }

// a scroll offset its caller keeps
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scrolled {
    pub m_offset: f32,
    // where it is easing to, set it to move there
    pub m_target: f32,
    // a hand holds the bar
    pub m_held: bool,
    // the wheel moved it this frame
    pub m_wheeled: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Kept {
    m_scroller: Scroller,
    m_last: Scrolled,
}

impl Ui<'_> {
    // wheel, easing and bar of a view whose rows the caller draws after it, bar false leaves it out
    pub fn scrollAt(&mut self, key: impl std::hash::Hash, view: Rect, content: f32, at: &mut Scrolled, bar: bool) {
        self.flushItem();

        let id: Id = self.makeId(key);
        let mut kept: Kept = *self.state::<Kept>(id);
        let clock: Clock = self.clock().of(Part::Scroll);
        let scroller: &mut Scroller = &mut kept.m_scroller;
        scroller.m_content = content;
        if at.m_target != kept.m_last.m_target {
            scroller.m_target = at.m_target;
        }

        if at.m_offset != kept.m_last.m_offset {
            scroller.m_target = at.m_offset;

            scroller.m_offset.snap(at.m_offset, &clock);
        }

        let limit: f32 = scroller.limit(view.h);
        let over: bool = self.over(view);

        at.m_wheeled = false;
        if over && limit > 0.0 {
            let wheel: Vec2 = self.eventsMut().takeWheel();
            if wheel.y != 0.0 {
                scroller.wheel(wheel.y);

                at.m_wheeled = true;
            }
        }

        if bar {
            scroller.bar(self, id.with("bar"), view, false);
        }

        at.m_offset = whole(scroller.ease(limit, &clock), self.painter().scale());
        at.m_target = scroller.m_target;
        at.m_held = scroller.m_grab.is_some();

        self.m_gui.m_moving |= !scroller.rest();

        kept.m_last = *at;
        *self.state::<Kept>(id) = kept;
    }
}

// room for the bar beside the content
pub(crate) fn reserve(theme: &Theme, scrolls: bool) -> f32 {
    let menu: MenuStyle = theme.style.menu;
    let usual: f32 = if scrolls {
        theme.sizes.scrollbar + menu.margin
    } else {
        0.0
    };
    menu.reserve.unwrap_or(usual)
}

// offset on whole device pixels
pub(crate) fn whole(offset: f32, scale: f32) -> f32 { grid::roundHalfUp(offset * scale) / scale }

fn length(track: f32, limit: f32, skin: &Style) -> f32 { (track * track / (limit + track)).max(skin.scroll.least) }

fn paint(ui: &mut Ui<'_>, track: Rect, thumb: Rect, lit: f32) {
    let theme: Theme = *ui.theme();
    let look: ScrollStyle = theme.style.scroll;
    let back: Color = theme.palette.get(Slot::TitleBar);
    let painter: &mut Painter = ui.painter();
    let thumb: Rect = painter.snap(thumb);
    if let Some(tint) = look.track {
        painter.rect(track, tint.color(&theme.palette));
        painter.rect(thumb.insetBy(Vec2::new(look.inset, 0.0)), theme.scrollThumb());
        return;
    }

    let above: Rect = Rect::new(track.x, track.y, track.w, thumb.y - track.y);
    let below: Rect = Rect::new(track.x, thumb.bottom(), track.w, track.bottom() - thumb.bottom());
    for part in [above, below].into_iter().filter(|part| part.h > 0.0) {
        painter.rect(part, back);
    }
    painter.rect(thumb, theme.scrollThumb());
    painter.rect(thumb, theme.scrollGlow().faded(lit));
}

// device pixel rows with weight
fn steps(painter: &Painter, band: Rect, strength: f32, top: bool) -> Vec<(Rect, f32)> {
    let area: Rect = painter.snap(band);
    let pixel: f32 = painter.pixel();
    let count: usize = grid::roundHalfUp(area.h / pixel) as usize;
    let row = |index: usize| {
        let share: f32 = (index as f32 + 0.5) / count as f32;
        let weight: f32 = strength * edgeWeight(if top { share } else { 1.0 - share });
        (Rect::new(area.x, area.y + pixel * index as f32, area.w, pixel), weight)
    };
    (0..count).map(row).collect()
}

fn shade(painter: &mut Painter, band: Rect, color: Color, top: bool, skin: &Style) {
    let ends = |index: usize| smoothStep(index as f32 / fade::TAPERS as f32);
    let step: f32 = skin.scroll.taper / fade::TAPERS as f32;
    let middle: f32 = band.w - skin.scroll.taper * 2.0;
    shadeColumn(painter, Rect::new(band.x + skin.scroll.taper, band.y, middle, band.h), color, [1.0, 1.0], top);

    for index in 0..fade::TAPERS {
        let (thin, thick): (f32, f32) = (ends(index), ends(index + 1));
        let away: f32 = step * index as f32;
        let left: Rect = Rect::new(band.x + away, band.y, step, band.h);
        let right: Rect = Rect::new(band.right() - away - step, band.y, step, band.h);

        shadeColumn(painter, left, color, [thin, thick], top);
        shadeColumn(painter, right, color, [thick, thin], top);
    }
}

// slices follow curve between edges
fn shadeColumn(painter: &mut Painter, column: Rect, color: Color, sides: [f32; 2], top: bool) {
    let slice: f32 = column.h / fade::SLICES as f32;
    for index in 0..fade::SLICES {
        let depth = |step: usize| {
            let share: f32 = step as f32 / fade::SLICES as f32;
            edgeWeight(if top { share } else { 1.0 - share })
        };
        let [left, right]: [Color; 2] = sides.map(|side| color.faded(side));
        let (upper, lower): (f32, f32) = (depth(index), depth(index + 1));
        let colors: [Color; 4] = [left.faded(upper), right.faded(upper), right.faded(lower), left.faded(lower)];
        painter.gradient(Rect::new(column.x, column.y + slice * index as f32, column.w, slice), colors);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbsShowTheShareInViewButStayGrabbable() {
        assert_eq!(length(400.0, 400.0, &Style::default()), 200.0);
        assert_eq!(length(400.0, 1000000.0, &Style::default()), Style::default().scroll.least);
    }

    #[test]
    fn theOffsetEasesToTheWheelAndStaysInside() {
        let clock: Clock = Clock::default();
        let mut scroller: Scroller = Scroller { m_content: 900.0, ..Scroller::default() };
        scroller.wheel(-5000.0);
        scroller.ease(scroller.limit(400.0), &clock);

        assert_eq!(scroller.m_target, 500.0);

        scroller.reveal(100.0, 50.0, 400.0);

        assert_eq!(scroller.m_target, 100.0);

        scroller.reveal(700.0, 50.0, 400.0);

        assert_eq!(scroller.m_target, 350.0);
    }
}
