use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::theme::{Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::Rect;

// seconds the moving segment of an unknown progress takes to cross, and the share of the bar it covers
const SWEEP: f64 = 1.5;
const SEGMENT: f32 = 0.3;

// the span of the moving segment at a time, clipped to the bar
fn segment(time: f64, width: f32) -> (f32, f32) {
    let travel: f32 = (time / SWEEP).fract() as f32 * (1.0 + SEGMENT) - SEGMENT;
    let start: f32 = travel.max(0.0) * width;
    let end: f32 = (travel + SEGMENT).min(1.0) * width;
    (start, (end - start).max(0.0))
}

impl<'f> Ui<'f> {
    // a bar filled to the share given, none shows a moving segment for work of unknown length
    pub fn progress(&mut self, amount: Option<f32>) -> Response<'_, 'f> {
        let id: Id = self.makeId("progress");
        let theme: Theme = *self.theme();
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, theme.sizes.track));
        let state: ItemState = self.interact(id, rect, Sense::hover());
        if amount.is_none() {
            self.animate();
        }
        self.add(state, Look::Progress(amount.map(|share| share.clamp(0.0, 1.0))))
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, amount: Option<f32>) {
    let theme: Theme = *ui.theme();
    let rect: Rect = item.m_state.m_rect;
    let id: Id = item.m_state.m_id;
    let (start, length): (f32, f32) = match amount {
        Some(share) => (0.0, rect.w * ui.shown(id.with(super::lights::ON), share, false, rect.w)),
        None => segment(ui.time(), rect.w),
    };
    let painter: &mut Painter = ui.painter();
    super::frame(painter, &theme, rect, theme.palette.get(Slot::Container), theme.palette.get(Slot::Border));

    painter.pushUnsnapped();
    painter.rect(Rect::new(rect.x + start, rect.y, length, rect.h), theme.palette.get(Slot::Accent));
    painter.popUnsnapped();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theSegmentEntersAndLeavesTheBar() {
        assert_eq!(segment(0.0, 10.0), (0.0, 0.0));

        let (start, length): (f32, f32) = segment(SWEEP * 0.5, 10.0);
        assert!(start > 0.0 && length > 0.0 && start + length <= 10.0);
    }
}
