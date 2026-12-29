use crate::context::{Id, Ui};
use crate::layout::Stack;
use crate::motion::{Fade, Part, Profile};
use trellis_core::Vec2;
use trellis_core::math::{Rect, spring};

// height of a revealed section when fully open, kept to size the next opening
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Opened(f32);

impl Ui<'_> {
    // content that pays out open and collapses shut with a clip while it fades, drawn until it is shut
    pub fn reveal<R>(&mut self, open: bool, add: impl FnOnce(&mut Self) -> R) -> Option<R> {
        self.revealStack(open, Stack::vertical(), add)
    }

    // the same laid out in the given stack
    pub fn revealStack<R>(&mut self, open: bool, stack: Stack, add: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let id: Id = self.makeId("reveal");
        let full: f32 = self.state::<Opened>(id).0;
        let extent: f32 = spring::extent(self.available().w, full);
        let seed: f32 = if open { 1.0 } else { 0.0 };
        let paid: f32 = self.motionOf(Part::Sections, id.with("payout"), seed, |payout, clock| {
            let profile: Profile = clock.payout(extent, full);
            if open {
                payout.reel(1.0, profile, clock);
            } else {
                payout.vent(0.0, profile, clock);
            }
            payout.light(clock)
        });
        let light: f32 =
            self.motionOf(Part::Sections, id.with("light"), seed, |light, clock| Fade::cut(light, open, clock));
        if paid <= 0.0 && !open {
            return None;
        }

        // the gap before it grows along
        self.flushItem();

        let missing: f32 = self.region().squeeze(1.0 - paid);
        let gap: f32 = if open {
            missing
        } else {
            missing - self.region().gap()
        };

        let limit: Option<f32> = (paid < 1.0).then_some(full * paid);
        let outer: f32 = std::mem::take(&mut self.m_unsettled);
        if let Some((_, flow)) = self.m_flows.last_mut() {
            flow.enter(id);
        }

        let (result, content): (R, Vec2) = self.clipped(limit, light, stack, add);
        if let Some((_, flow)) = self.m_flows.last_mut() {
            flow.exit();
        }

        let settled: f32 = if open {
            content.y + self.m_unsettled
        } else {
            0.0
        };
        self.m_unsettled = outer + settled + gap - limit.unwrap_or(content.y).min(content.y);
        self.state::<Opened>(id).0 = content.y;
        Some(result)
    }

    // draws content in a vertical scope at most the limit tall, clipped there and faded by the light
    pub(crate) fn clipped<R>(
        &mut self,
        limit: Option<f32>,
        light: f32,
        stack: Stack,
        add: impl FnOnce(&mut Self) -> R,
    ) -> (R, Vec2) {
        if let Some(height) = limit {
            let mut clip: Rect = self.available();
            clip.h = height;

            self.painter().pushClip(clip);
        }

        let previous: f32 = self.m_gui.m_painter.alpha();
        self.m_gui.m_painter.setAlpha(previous * light);

        let (result, _, content): (R, Rect, Vec2) = self.scopeLimited(stack, None, limit, add);

        self.flushItem();

        self.m_gui.m_painter.setAlpha(previous);
        if limit.is_some() {
            self.m_gui.m_painter.popClip();
        }
        (result, content)
    }

    // draws the content at the light times the alpha it is in
    pub fn faded<R>(&mut self, light: f32, add: impl FnOnce(&mut Self) -> R) -> R {
        self.flushItem();

        let previous: f32 = self.m_gui.m_painter.alpha();
        self.m_gui.m_painter.setAlpha(previous * light);

        let result: R = add(self);

        self.flushItem();

        self.m_gui.m_painter.setAlpha(previous);
        result
    }
}
