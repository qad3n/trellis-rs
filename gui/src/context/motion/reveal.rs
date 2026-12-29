use crate::context::open::{OpenClip, OpenFade};
use crate::context::{Id, Ui};
use crate::layout::Stack;
use crate::motion::{Fade, Part, Profile};
use trellis_core::Vec2;
use trellis_core::math::spring;

// height of a revealed section when fully open, kept to size the next opening
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Opened(f32);

#[derive(Debug)]
#[must_use]
pub struct OpenReveal {
    m_id: Id,
    m_open: bool,
    m_gap: f32,
    m_limit: Option<f32>,
    m_outer: f32,
    m_clip: OpenClip,
}

impl Ui<'_> {
    // content that pays out open and collapses shut with a clip while it fades, drawn until it is shut
    pub fn reveal<R>(&mut self, open: bool, add: impl FnOnce(&mut Self) -> R) -> Option<R> {
        self.revealStack(open, Stack::vertical(), add)
    }

    // the same laid out in the given stack
    pub fn revealStack<R>(&mut self, open: bool, stack: Stack, add: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let scope: OpenReveal = self.beginReveal(open, stack)?;
        let result: R = add(self);

        self.endReveal(scope);
        Some(result)
    }

    // none while fully shut, then nothing is to be drawn or ended
    pub fn beginReveal(&mut self, open: bool, stack: Stack) -> Option<OpenReveal> {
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

        Some(OpenReveal {
            m_id: id,
            m_open: open,
            m_gap: gap,
            m_limit: limit,
            m_outer: outer,
            m_clip: self.beginClip(limit, light, stack),
        })
    }

    pub fn endReveal(&mut self, open: OpenReveal) {
        let content: Vec2 = self.endClip(open.m_clip);
        if let Some((_, flow)) = self.m_flows.last_mut() {
            flow.exit();
        }

        let settled: f32 = if open.m_open {
            content.y + self.m_unsettled
        } else {
            0.0
        };
        self.m_unsettled = open.m_outer + settled + open.m_gap - open.m_limit.unwrap_or(content.y).min(content.y);
        self.state::<Opened>(open.m_id).0 = content.y;
    }

    // draws content in a vertical scope at most the limit tall, clipped there and faded by the light
    pub(crate) fn clipped<R>(
        &mut self,
        limit: Option<f32>,
        light: f32,
        stack: Stack,
        add: impl FnOnce(&mut Self) -> R,
    ) -> (R, Vec2) {
        let open: OpenClip = self.beginClip(limit, light, stack);
        let result: R = add(self);
        (result, self.endClip(open))
    }

    // draws the content at the light times the alpha it is in
    pub fn faded<R>(&mut self, light: f32, add: impl FnOnce(&mut Self) -> R) -> R {
        let open: OpenFade = self.beginFade(light);
        let result: R = add(self);

        self.endFade(open);
        result
    }
}
