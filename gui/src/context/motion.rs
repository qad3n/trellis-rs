use super::{Id, Ui};
use crate::layout::Stack;
use crate::motion::flow::{ARMED_FRAMES, Ghost, Row};
use crate::motion::{Clock, Fade, Flow, Motion, Part, Prefs, Profile};
use crate::paint::{Snapshot, Tape};
use crate::theme::{Slot, Space, Theme};
use std::hash::Hash;
use trellis_core::math::{Color, Rect, lerp, spring};
use trellis_core::{FxHashSet, Vec2};

const DAWN_KEY: &str = "window dawn";

// how a surface leaves once it stops drawing, by what took it away
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    // the person took it away
    Cut,
    // the system let it go
    Release,
    // gone at once
    Snap,
}

// a surface that stopped drawing, replayed from its last frame while its light fades
#[derive(Clone, Debug)]
pub(crate) struct Fading {
    m_snapshot: Snapshot,
    m_light: Motion,
}

// keys of the rows a virtual list drew so rows that join it light in while the ones it had stay
#[derive(Clone, Debug, Default)]
struct Arrivals {
    m_count: usize,
    m_frame: u64,
    m_last: FxHashSet<Id>,
    m_now: FxHashSet<Id>,
    m_grew: bool,
}

// the latest value and the one before it
#[derive(Clone, Copy, Debug)]
struct Kept<T> {
    m_now: T,
    m_before: T,
}

// height of a revealed section when fully open, kept to size the next opening
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Opened(f32);

// how one flow row shows this frame
#[derive(Clone, Copy, Debug, Default)]
struct Entry {
    m_paid: f32,
    m_light: f32,
    m_offset: f32,
    m_hop: f32,
    m_full: f32,
    m_index: usize,
}

// where a gliding marker started and where it is going
#[derive(Clone, Copy, Debug, Default)]
struct Marker {
    m_from: Rect,
    m_to: Rect,
    m_payout: Motion,
    m_known: bool,
}

// an accent that grows from the pointer while the one before it fades
#[derive(Clone, Copy, Debug, Default)]
struct Underline {
    m_target: Rect,
    m_origin: Rect,
    m_payout: Motion,
    m_leaving: Rect,
    m_light: Motion,
    m_known: bool,
}

impl Underline {
    fn aim(&mut self, target: Rect, pointer: Vec2, horizontal: bool, snap: bool, clock: &Clock) {
        if !self.m_known || snap {
            let full: Motion = Motion::at(1.0, clock);
            *self = Self { m_target: target, m_origin: target, m_payout: full, m_known: true, ..Self::default() };
        }

        // resized strip carry accent along
        let drift: Vec2 = (self.m_target.pos() - target.pos()).abs();
        let moved: bool = drift.max_element() >= clock.tokens().solver.rest;
        if moved {
            self.m_leaving = blend(self.m_origin, self.m_target, self.m_payout.light(clock));
            self.m_light = Motion::at(1.0, clock);

            self.m_light.vent(0.0, clock.light(), clock);

            self.m_origin = collapsed(target, pointer, horizontal);
            self.m_payout = Motion::at(0.0, clock);

            let length: f32 = if horizontal { target.w } else { target.h };
            self.m_payout.reel(1.0, clock.payout(spring::extent(target.w, target.h), length), clock);
        }
        self.m_target = target;
    }
}

// the page a switch showed last and the ghost of the one before
#[derive(Clone, Debug, Default)]
struct Page {
    m_key: Option<Id>,
    m_incoming: Motion,
    m_left: Option<Id>,
    m_ghost: Option<Fading>,
}

impl Page {
    // starts the way to another page, one still fading carries on from its light
    fn turn(&mut self, to: Id, snapshot: Option<Snapshot>, clock: &Clock) {
        let ghost: Option<Fading> = self.m_ghost.take().filter(|_| self.m_left == Some(to));
        let incoming: Motion = ghost.map_or_else(|| Motion::at(0.0, clock), |ghost| ghost.m_light);
        let mut leaving: Motion = std::mem::replace(&mut self.m_incoming, incoming);
        leaving.vent(0.0, clock.light(), clock);

        self.m_ghost = snapshot.map(|snapshot| Fading { m_snapshot: snapshot, m_light: leaving });
        self.m_left = self.m_key;
    }
}

// what a sheet shows this frame while it opens: its light and the part of it uncovered
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sheet {
    m_light: f32,
    m_clip: Option<Rect>,
    m_shift: f32,
}

impl Ui<'_> {
    pub fn clock(&self) -> &Clock { &self.m_gui.m_clock }

    pub fn prefs(&self) -> Prefs { self.m_gui.m_clock.prefs() }

    // sets animation on, reduced motion and speed for every window sharing this one
    pub fn setPrefs(&mut self, prefs: Prefs) {
        self.m_gui.setPrefs(prefs);

        self.commands().redrawAll();
    }

    // the motion kept under the id, seeded at the value the first time, driven by the closure, keeping frames
    // coming while it moves
    pub fn motion(&mut self, id: Id, seed: f32, drive: impl FnOnce(&mut Motion, &Clock) -> f32) -> f32 {
        let gui: &mut super::Gui = &mut *self.m_gui;
        let clock: &Clock = &gui.m_clock;
        let motion: &mut Motion = gui.m_storage.getOr(id, || Motion::at(seed, clock));
        let value: f32 = drive(motion, clock);

        gui.m_moving |= !motion.rest();
        value
    }

    // the same, at its goal at once while the part is off
    pub(crate) fn motionOf(
        &mut self,
        part: Part,
        id: Id,
        seed: f32,
        drive: impl FnOnce(&mut Motion, &Clock) -> f32,
    ) -> f32 {
        self.motion(id, seed, |motion, clock| drive(motion, &clock.of(part)))
    }

    pub(crate) fn lightOf(&mut self, part: Part, id: Id, on: bool) -> f32 {
        self.motionOf(part, id, 0.0, |light, clock| Fade::cut(light, on, clock))
    }

    // the light of something on or off, already there the first time
    pub(crate) fn toggled(&mut self, id: Id, on: bool) -> f32 {
        let seed: f32 = if on { 1.0 } else { 0.0 };
        self.motion(id, seed, |light, clock| Fade::cut(light, on, clock))
    }

    // how a surface of the part leaves
    pub(crate) fn exit(&self, part: Part, exit: Exit) -> Exit {
        if self.prefs().allows(part) {
            exit
        } else {
            Exit::Snap
        }
    }

    // hover, press and focus light, cut fast when it goes
    pub fn light(&mut self, id: Id, on: bool) -> f32 {
        self.motion(id, 0.0, |light, clock| Fade::cut(light, on, clock))
    }

    // light of something the system shows and lets go, fading over its size
    pub fn presence(&mut self, id: Id, present: bool, extent: f32) -> f32 {
        self.motion(id, 0.0, |light, clock| Fade::release(light, present, extent, clock))
    }

    // light that only dims to the level once the change outlasts a reading fixation
    pub fn settle(&mut self, id: Id, on: bool, level: f32) -> f32 {
        self.motion(id, 1.0, |light, clock| Fade::settle(light, on, level, clock))
    }

    // 0 to 1 that glides between off and on with an end stop, such as a switch thumb, starting where it is
    pub fn glide(&mut self, id: Id, on: bool, extent: f32) -> f32 {
        let goal: f32 = if on { 1.0 } else { 0.0 };
        self.motion(id, goal, |value, clock| {
            value.reel(goal, clock.glide(extent), clock);
            value.light(clock)
        })
    }

    // a position that springs to the goal as a body of the given size, starting there
    pub fn body(&mut self, id: Id, goal: f32, extent: f32) -> f32 {
        self.motion(id, goal, |value, clock| {
            value.reel(goal, clock.body(extent, 1.0), clock);
            value.sample(clock)
        })
    }

    // the value a slider, bar or scrub shows, gliding to the real one and following the hand while held
    pub fn shown(&mut self, id: Id, target: f32, held: bool, track: f32) -> f32 {
        self.motion(id, target, |value, clock| {
            let profile: Profile = if held {
                Profile::INSTANT
            } else {
                clock.hand(track)
            };
            value.reel(target, profile, clock);
            value.sample(clock)
        })
    }

    // a light that starts full, holds and then releases over the size, such as a toast
    pub fn spawn(&mut self, id: Id, hold: f32, extent: f32) -> f32 {
        let gui: &mut super::Gui = &mut *self.m_gui;
        let clock: &Clock = &gui.m_clock;
        let light: &mut Motion = gui.m_storage.getOr(id, || Fade::spawn(hold, extent, clock));
        let value: f32 = light.light(clock);

        gui.m_moving |= !light.rest();
        value
    }

    // the value seen before the latest change and the light of the new one, so a change such as a status
    // colour crossfades
    pub fn changed<T: Copy + PartialEq + 'static>(&mut self, id: Id, value: T) -> (T, f32) {
        let (before, fresh): (T, bool) = {
            let kept: &mut Kept<T> = self.m_gui.m_storage.getOr(id, || Kept { m_now: value, m_before: value });
            let fresh: bool = kept.m_now != value;
            if fresh {
                kept.m_before = kept.m_now;
                kept.m_now = value;
            }
            (kept.m_before, fresh)
        };
        let light: f32 = self.motion(id, 1.0, |light, clock| {
            if fresh {
                light.snap(0.0, clock);
            }
            Fade::cut(light, true, clock)
        });
        (before, light)
    }

    // the rect a marker such as a tab underline or selection bar shows while it glides to the target, held
    // follows the hand at once
    pub fn marker(&mut self, id: Id, target: Rect, held: bool) -> Rect {
        let gui: &mut super::Gui = &mut *self.m_gui;
        let clock: &Clock = &gui.m_clock;
        let marker: &mut Marker = gui.m_storage.get::<Marker>(id);
        if !marker.m_known || held {
            *marker = Marker { m_from: target, m_to: target, m_payout: Motion::at(1.0, clock), m_known: true };
            return target;
        }

        let paid: f32 = marker.m_payout.light(clock);
        if marker.m_to != target {
            let live: Rect = blend(marker.m_from, marker.m_to, paid);
            let span: f32 = (target.pos() - live.pos()).length().max((target.size() - live.size()).length());

            marker.m_from = live;
            marker.m_to = target;
            marker.m_payout = Motion::at(0.0, clock);

            marker.m_payout.reel(1.0, clock.payout(spring::extent(target.w, target.h), span), clock);
        }

        let paid: f32 = marker.m_payout.light(clock);

        gui.m_moving |= !marker.m_payout.rest();
        blend(marker.m_from, marker.m_to, paid)
    }

    // the share a card sits off its side and whether it came to rest there
    pub(crate) fn slide(&mut self, id: Id, leaving: bool, extent: f32, travel: f32) -> (f32, bool) {
        let mut rests: bool = false;
        let share: f32 = self.motionOf(Part::Toasts, id, 1.0, |slide, clock| {
            if leaving {
                slide.vent(1.0, clock.body(extent, travel), clock);
            } else {
                slide.reel(0.0, clock.body(extent, travel), clock);
            }

            let share: f32 = slide.sample(clock);

            rests = slide.rest();
            share
        });
        (share, rests)
    }

    // paints the accent of the picked item, it grows from the pointer and fades where it was
    pub fn accent(&mut self, id: Id, anchor: Vec2, target: Rect, horizontal: bool) {
        self.accentSnap(id, anchor, target, horizontal, false);
    }

    // snap land on target at once
    pub(crate) fn accentSnap(&mut self, id: Id, anchor: Vec2, target: Rect, horizontal: bool, snap: bool) {
        let target: Rect = target.translated(-anchor);
        let pointer: Vec2 = self.events().pointer().map_or(target.center(), |pointer| pointer - anchor);
        let gui: &mut super::Gui = &mut *self.m_gui;
        let clock: &Clock = &gui.m_clock;
        let line: &mut Underline = gui.m_storage.get::<Underline>(id);
        line.aim(target, pointer, horizontal, snap, clock);

        let live: Rect = blend(line.m_origin, target, line.m_payout.light(clock)).translated(anchor);
        let (leaving, fade): (Rect, f32) = (line.m_leaving.translated(anchor), line.m_light.light(clock));

        gui.m_moving |= !line.m_payout.rest() || !line.m_light.rest();

        let color: Color = gui.m_theme.palette.get(Slot::Accent);
        gui.m_painter.stroke(leaving, color.faded(fade));
        gui.m_painter.stroke(live, color);
    }

    // a marker that glides in the frame of the anchor so moving the window or panel around it carries it at once
    pub fn anchored(&mut self, id: Id, anchor: Vec2, target: Rect, held: bool) -> Rect {
        self.marker(id, target.translated(-anchor), held).translated(anchor)
    }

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
        self.m_unsettled = outer + settled - limit.unwrap_or(content.y).min(content.y);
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

    // records a surface's shapes under the id so it fades out from its last frame by the exit once it
    // stops drawing
    pub fn surface<R>(&mut self, id: Id, exit: Exit, add: impl FnOnce(&mut Self) -> R) -> R {
        self.flushItem();

        self.m_gui.m_ghosts.remove(&id);

        let tape: Tape = self.m_gui.m_painter.startTape();
        let result: R = add(self);

        self.flushItem();

        self.m_gui.m_painter.endTape(id, tape);

        self.m_gui.m_exits.insert(id, exit);
        result
    }

    // true when the surface drew last frame, so a fresh one can start its opening from nothing
    fn shownBefore(&self, id: Id) -> bool { self.m_gui.m_lastExits.contains_key(&id) }

    // the light of a surface opening over its size, starting dark when it did not draw last frame
    pub(crate) fn opening(&mut self, part: Part, id: Id, extent: f32) -> f32 {
        let fresh: bool = !self.shownBefore(id);
        self.motionOf(part, id.with("light"), 0.0, |light, clock| {
            if fresh {
                light.snap(0.0, clock);
            }

            if part == Part::Tooltips {
                return Fade::cut(light, true, clock);
            }
            Fade::frame(light, true, extent, clock)
        })
    }

    // the light and uncovered part of a sheet opening from its anchor side, up above the anchor
    fn sheet(&mut self, part: Part, id: Id, rect: Rect, row: f32, from: Option<bool>) -> Sheet {
        let fresh: bool = !self.shownBefore(id);
        let light: f32 = self.opening(part, id, spring::extent(rect.w, rect.h));
        let Some(up) = from else {
            return Sheet { m_light: light, m_clip: None, m_shift: 0.0 };
        };

        let paid: f32 = self.motionOf(part, id.with("payout"), 0.0, |payout, clock| {
            if fresh {
                payout.snap(0.0, clock);
            }
            payout.reel(1.0, clock.payout(spring::extent(rect.w, row), rect.h), clock);
            payout.light(clock)
        });
        if paid >= 1.0 {
            return Sheet { m_light: light, m_clip: None, m_shift: 0.0 };
        }

        let shown: f32 = (rect.h * paid).max(1.0);
        let hidden: f32 = rect.h - shown;
        let top: f32 = if up { rect.bottom() - shown } else { rect.y };
        let shift: f32 = if up { hidden } else { -hidden };
        Sheet { m_light: light, m_clip: Some(Rect::new(rect.x, top, rect.w, shown)), m_shift: shift }
    }

    // draws a sheet such as a popup, menu or dialog lighting over its size, uncovered from its anchor side
    // when it has one, true when it opens upward
    pub(crate) fn sheetScope<R>(
        &mut self,
        part: Part,
        id: Id,
        rect: Rect,
        from: Option<bool>,
        add: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let row: f32 = self.theme().sizes.row;
        let sheet: Sheet = self.sheet(part, id, rect, row, from);

        self.flushItem();

        let previous: f32 = self.m_gui.m_painter.setAlpha(self.m_gui.m_painter.alpha() * sheet.m_light);
        if let Some(clip) = sheet.m_clip {
            self.m_gui.m_painter.pushClip(clip);
            self.m_gui.m_painter.pushOrigin(Vec2::new(0.0, sheet.m_shift));
        }

        let result: R = add(self);

        self.flushItem();

        if sheet.m_clip.is_some() {
            self.m_gui.m_painter.popOrigin();
            self.m_gui.m_painter.popClip();
        }
        self.m_gui.m_painter.setAlpha(previous);
        result
    }

    // a page of a switch such as a tab body, the one it replaced fading out as a ghost below it that never
    // takes input while the new one fades in
    pub fn page<R>(&mut self, id: Id, key: impl Hash, add: impl FnOnce(&mut Self) -> R) -> R {
        self.flushItem();

        let current: Id = id.with(key);
        let mut page: Page = std::mem::take(self.state::<Page>(id));
        let clock: Clock = self.m_gui.m_clock.of(Part::Tabs);
        match page.m_key {
            None => page.m_incoming = Motion::at(1.0, &clock),

            Some(last) if last != current => {
                let snapshot: Option<Snapshot> = self.m_gui.m_painter.lost(last);
                page.turn(current, snapshot, &clock);
            }

            Some(_) => {}
        }
        page.m_key = Some(current);
        if let Some(ghost) = &mut page.m_ghost {
            let alpha: f32 = ghost.m_light.light(&clock);

            self.m_gui.m_moving |= !ghost.m_light.rest();

            self.m_gui.m_painter.replay(&ghost.m_snapshot, alpha, Vec2::ZERO, None);
            if ghost.m_light.dark() {
                page.m_ghost = None;
            }
        }

        let incoming: f32 = Fade::cut(&mut page.m_incoming, true, &clock);

        self.m_gui.m_moving |= !page.m_incoming.rest();

        *self.state::<Page>(id) = page;

        let previous: f32 = self.m_gui.m_painter.alpha();
        self.m_gui.m_painter.setAlpha(previous * incoming);

        let tape: Tape = self.m_gui.m_painter.startTape();
        let result: R = add(self);

        self.flushItem();

        self.m_gui.m_painter.endTape(current, tape);
        self.m_gui.m_painter.setAlpha(previous);
        result
    }

    // a container whose rows from present appear, leave and hop to new places with motion
    pub fn flow<R>(&mut self, key: impl Hash, add: impl FnOnce(&mut Self) -> R) -> R { self.flowRows(key, false, add) }

    // bulk flow settle at once on big change
    pub(crate) fn flowRows<R>(&mut self, key: impl Hash, bulk: bool, add: impl FnOnce(&mut Self) -> R) -> R {
        self.flushItem();

        let id: Id = self.makeId(("flow", key));
        let frame: u64 = self.m_gui.m_storage.frame();
        let mut flow: Flow = std::mem::take(self.state::<Flow>(id));
        flow.m_bulk = bulk;

        flow.begin(frame);

        self.m_flows.push((id, flow));

        let result: R = add(self);

        self.flushItem();
        let Some((_, mut flow)) = self.m_flows.pop() else {
            return result;
        };

        let tail: usize = flow.m_cursor;
        let end: usize = flow.m_order.len();
        self.leave(&mut flow, tail..end);
        while let Some(index) = flow.nextGhost().or_else(|| flow.m_ghosts.iter().position(|ghost| !ghost.m_emitted)) {
            self.emitGhost(&mut flow, index);
        }
        flow.end(&self.m_gui.m_clock);

        *self.state::<Flow>(id) = flow;
        result
    }

    // the next shuffle of the innermost flow hops its rows from where they were
    pub fn shuffled(&mut self) {
        if let Some((_, flow)) = self.m_flows.last_mut() {
            flow.m_armed = ARMED_FRAMES;
        }
    }

    // one row of the innermost flow, paid out and lit when it joins, collapsed and faded when it leaves
    pub fn present<R>(&mut self, key: impl Hash, add: impl FnOnce(&mut Self) -> R) -> R {
        self.flushItem();
        let Some((id, mut flow)) = self.m_flows.pop() else {
            return self.vertical(add);
        };

        let row: Id = id.with(key);
        if !flow.mark(row) {
            self.m_flows.push((id, flow));
            return self.vertical(add);
        }

        if let Some(old) = flow.m_rows.get(&row).map(|known| known.m_index) {
            let skipped: std::ops::Range<usize> = flow.skipped(old);
            if !flow.armed() {
                self.leave(&mut flow, skipped);
            }
        }

        if let Some(ghost) = flow.adopt(row) {
            let returned: Row = self.back(&ghost, flow.container());
            flow.m_rows.insert(row, returned);

            flow.arrive();
        }

        while let Some(index) = flow.nextGhost() {
            self.emitGhost(&mut flow, index);
        }
        flow.m_emitted = Some(row);

        self.m_flows.push((id, flow));
        self.drawRow(row, add)
    }

    // open from room ghost left
    fn back(&self, ghost: &Ghost, container: Option<Id>) -> Row {
        let clock: &Clock = &self.m_gui.m_clock;
        let mut row: Row = Row {
            m_height: ghost.m_height,
            m_top: ghost.m_top,
            m_payout: ghost.m_payout,
            m_light: Motion::at(0.0, clock),
            m_offset: Motion::at(0.0, clock),
            m_container: container,
            ..Row::default()
        };
        row.m_payout.reel(1.0, clock.payout(ghost.m_height, ghost.m_height), clock);

        row.m_light.reel(1.0, clock.light(), clock);
        row
    }

    // draws a row of the innermost flow, which stays open while the row's own content runs
    fn drawRow<R>(&mut self, row: Id, add: impl FnOnce(&mut Self) -> R) -> R {
        let place: Rect = self.available();
        let entry: Entry = self.enter(row, place);
        let limit: Option<f32> = (entry.m_paid < 1.0).then_some(entry.m_full * entry.m_paid);
        let shifted: bool = entry.m_offset != 0.0;
        if shifted {
            self.m_gui.m_painter.pushOrigin(Vec2::new(0.0, entry.m_offset));
        }

        let tape: Tape = self.m_gui.m_painter.startTape();
        let stack: Stack = Stack::vertical().withGap(Space::None);
        let (result, content): (R, Vec2) = self.clipped(limit, entry.m_light, stack, add);
        self.m_unsettled += content.y - limit.unwrap_or(content.y).min(content.y);

        self.m_gui.m_painter.endTape(row, tape);

        let drawn: Rect = Rect::new(place.x, place.y, content.x.max(place.w), content.y);
        if entry.m_hop > 0.0 {
            let theme: Theme = *self.theme();
            let glow: Color = theme.hopGlow().faded(entry.m_hop);
            self.m_gui.m_painter.border(drawn, theme.rounding.panel, theme.sizes.border, glow);
        }

        if shifted {
            self.m_gui.m_painter.popOrigin();
        }

        let measured: Option<&mut Row> = self.m_flows.last_mut().and_then(|(_, flow)| flow.m_rows.get_mut(&row));
        if let Some(state) = measured {
            state.m_height = content.y;
            state.m_width = drawn.w;
            state.m_top = place.y;
            state.m_index = entry.m_index;
            if state.m_offset.rest() {
                state.m_hop = 0.0;
            }
        }
        result
    }

    // where a row of the innermost flow stands this frame, joining with motion when the flow drew last frame
    // and hopping from where it was while a shuffle is armed
    fn enter(&mut self, row: Id, place: Rect) -> Entry {
        let clock: Clock = self.m_gui.m_clock.of(Part::Sections);
        let hops: Clock = self.m_gui.m_clock.of(Part::Shuffle);
        let Some((_, flow)) = self.m_flows.last_mut() else {
            return Entry::default();
        };

        let index: usize = flow.m_seen.len() - 1;
        let animate: bool = flow.joins();
        let armed: bool = flow.armed();
        let container: Option<Id> = flow.container();
        if !flow.m_rows.contains_key(&row) {
            flow.arrive();
        }

        let state: &mut Row = flow.m_rows.entry(row).or_insert_with(|| {
            let start: f32 = if animate { 0.0 } else { 1.0 };
            let mut fresh: Row = Row {
                m_payout: Motion::at(start, &clock),
                m_light: Motion::at(start, &clock),
                m_offset: Motion::at(0.0, &clock),
                m_top: place.y,
                ..Row::default()
            };
            fresh.m_payout.reel(1.0, clock.payout(place.w, 1.0), &clock);

            fresh.m_light.reel(1.0, clock.light(), &clock);
            fresh
        });

        state.m_container = container;

        let jump: f32 = state.m_top - place.y;
        if armed && jump.abs() >= clock.tokens().solver.rest {
            state.m_offset.offsetBy(jump, &hops);
            state.m_offset.reel(0.0, hops.glide(spring::extent(state.m_width, state.m_height)), &hops);

            state.m_hop = state.m_offset.sample(&clock).abs();
        }

        state.m_payout.retune(clock.payout(spring::extent(state.m_width, state.m_height), state.m_height));

        let offset: f32 = state.m_offset.sample(&clock);
        let hop: f32 = if state.m_hop > 0.0 {
            (offset.abs() / state.m_hop).min(1.0)
        } else {
            0.0
        };
        let entry: Entry = Entry {
            m_paid: state.m_payout.light(&clock),
            m_light: state.m_light.light(&clock),
            m_offset: offset,
            m_hop: hop,
            m_full: state.m_height,
            m_index: index,
        };
        let moving: bool = !(state.m_payout.rest() && state.m_light.rest() && state.m_offset.rest());
        self.m_gui.m_moving |= moving;
        entry
    }

    // ghosts every old row in the range that was not seen, which left this frame
    fn leave(&mut self, flow: &mut Flow, range: std::ops::Range<usize>) {
        let clock: Clock = self.m_gui.m_clock.of(Part::Sections);
        for index in range {
            let Some(key) = flow.m_order.get(index).copied() else {
                break;
            };

            if flow.seen(key) || flow.ghosted(key) {
                continue;
            }

            let Some(state) = flow.m_rows.get(&key).copied().filter(|state| flow.lingers(state)) else {
                continue;
            };

            let mut payout: Motion = state.m_payout;
            payout.vent(0.0, clock.payout(spring::extent(state.m_width, state.m_height), state.m_height), &clock);
            flow.m_ghosts.push(Ghost {
                m_key: key,
                m_after: flow.m_emitted,
                m_height: state.m_height,
                m_top: state.m_top,
                m_payout: payout,
                m_snapshot: self.m_gui.m_painter.lost(key),
                m_emitted: false,
            });
        }
    }

    // keeps a left row's shrinking room and replays its last look there
    fn emitGhost(&mut self, flow: &mut Flow, index: usize) {
        let clock: Clock = self.m_gui.m_clock;
        let Some(ghost) = flow.m_ghosts.get_mut(index) else {
            return;
        };

        ghost.m_emitted = true;
        flow.m_emitted = Some(ghost.m_key);

        let paid: f32 = ghost.m_payout.light(&clock);

        self.m_gui.m_moving |= !ghost.m_payout.rest();

        let place: Rect = self.available();
        let height: f32 = ghost.m_height * paid;
        if let Some(snapshot) = &ghost.m_snapshot {
            let clip: Rect = Rect::new(place.x, place.y, place.w, height);
            self.m_gui.m_painter.replay(snapshot, paid, Vec2::new(0.0, place.y - ghost.m_top), Some(clip));
        }

        let gap: f32 = self.region().gap();
        self.region().advance((ghost.m_height + gap) * paid);

        self.m_unsettled -= (ghost.m_height + gap) * paid;
    }

    // starts a frame of a virtual list's rows, rows only light in when the list drew last frame with another count
    pub(crate) fn arrivals(&mut self, id: Id, count: usize) {
        let frame: u64 = self.m_gui.m_storage.frame();
        let arrivals: &mut Arrivals = self.state::<Arrivals>(id);
        arrivals.m_grew = arrivals.m_frame + 1 == frame && arrivals.m_count != count;
        arrivals.m_count = count;
        arrivals.m_frame = frame;

        std::mem::swap(&mut arrivals.m_last, &mut arrivals.m_now);

        arrivals.m_now.clear();
    }

    // the light of one virtual row, lighting in over its size when it joined the list this frame
    pub(crate) fn arrive(&mut self, id: Id, key: Id, extent: f32) -> f32 {
        let arrivals: &mut Arrivals = self.state::<Arrivals>(id);
        let fresh: bool = arrivals.m_grew && !arrivals.m_last.contains(&key);

        arrivals.m_now.insert(key);

        let seed: f32 = if fresh { 0.0 } else { 1.0 };
        self.motion(id.with(key), seed, |light, clock| Fade::release(light, true, extent, clock))
    }

    // a new window lights in over its size on its first frames
    pub(crate) fn dawn(&mut self) {
        let screen: Rect = self.screen();
        let extent: f32 = spring::extent(screen.w, screen.h);
        let light: f32 =
            self.motionOf(Part::Window, Id::new(DAWN_KEY), 0.0, |light, clock| Fade::frame(light, true, extent, clock));
        self.m_gui.m_painter.setAlpha(light);
    }

    // fades out surfaces that stopped drawing this frame and replays every fading one, at frame end
    pub(crate) fn fadeLost(&mut self) {
        let clock: Clock = self.m_gui.m_clock;
        let lost: Vec<(Id, Exit)> = self
            .m_gui
            .m_lastExits
            .iter()
            .filter(|(_, exit)| **exit != Exit::Snap)
            .filter(|(id, _)| !self.m_gui.m_painter.taped(**id) && !self.m_gui.m_ghosts.contains_key(id))
            .map(|(id, exit)| (*id, *exit))
            .collect();
        for (id, exit) in lost {
            let Some(snapshot) = self.m_gui.m_painter.lost(id) else {
                continue;
            };

            let mut light: Motion = Motion::at(1.0, &clock);
            let profile: Profile = match exit {
                Exit::Cut | Exit::Snap => clock.light(),
                Exit::Release => clock.release(snapshot.extent()),
            };
            light.vent(0.0, profile, &clock);

            self.m_gui.m_ghosts.insert(id, Fading { m_snapshot: snapshot, m_light: light });
        }

        let gui: &mut super::Gui = &mut *self.m_gui;
        for fading in gui.m_ghosts.values_mut() {
            let alpha: f32 = fading.m_light.light(&gui.m_clock);

            gui.m_moving |= !fading.m_light.rest();

            let previous: crate::paint::Layer = gui.m_painter.setLayer(fading.m_snapshot.layer());

            gui.m_painter.replay(&fading.m_snapshot, alpha, Vec2::ZERO, None);
            gui.m_painter.setLayer(previous);
        }
        gui.m_ghosts.retain(|_, fading| !fading.m_light.dark());

        std::mem::swap(&mut gui.m_lastExits, &mut gui.m_exits);

        gui.m_exits.clear();
    }
}

// a rect with no length at the point nearest the pointer
fn collapsed(target: Rect, pointer: Vec2, horizontal: bool) -> Rect {
    if horizontal {
        return Rect::new(pointer.x.max(target.x).min(target.right()), target.y, 0.0, target.h);
    }

    Rect::new(target.x, pointer.y.max(target.y).min(target.bottom()), target.w, 0.0)
}

// the rect between two by the share, edges blended so size and place glide together
fn blend(from: Rect, to: Rect, share: f32) -> Rect {
    let left: f32 = lerp(from.x, to.x, share);
    let top: f32 = lerp(from.y, to.y, share);
    Rect::new(left, top, lerp(from.right(), to.right(), share) - left, lerp(from.bottom(), to.bottom(), share) - top)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::Prefs;
    use crate::theme::Tokens;

    const FRAME: f64 = 1.0 / 60.0;
    const UPPER: Rect = Rect::new(0.0, 8.0, 3.0, 24.0);
    const LOWER: Rect = Rect::new(0.0, 42.0, 3.0, 24.0);

    fn clock(frame: u32) -> Clock {
        let mut clock: Clock = Clock::default();
        for index in 0..=frame {
            clock.sync(f64::from(index) * FRAME, Tokens::default(), Prefs::new(), false);
        }
        clock
    }

    fn shown(line: &mut Underline, frame: u32) -> Rect {
        let paid: f32 = line.m_payout.light(&clock(frame));
        blend(line.m_origin, line.m_target, paid)
    }

    #[test]
    fn theAccentGrowsFromThePointerWhileTheOldOneFades() {
        let mut line: Underline = Underline::default();
        line.aim(UPPER, UPPER.center(), false, false, &clock(0));

        assert_eq!(shown(&mut line, 0), UPPER);

        line.aim(LOWER, LOWER.center(), false, false, &clock(1));

        assert_eq!(shown(&mut line, 1), collapsed(LOWER, LOWER.center(), false));
        assert_eq!(line.m_leaving, UPPER);
        assert_eq!(line.m_light.light(&clock(1)), 1.0);

        let partial: Rect = shown(&mut line, 4);
        assert!(partial.h > 0.0 && partial.h < LOWER.h);
        assert!(line.m_light.light(&clock(4)) < 1.0);

        assert_eq!(shown(&mut line, 120), LOWER);
        assert_eq!(line.m_light.light(&clock(120)), 0.0);
    }

    #[test]
    fn aSnapPutsTheAccentInPlaceAtOnce() {
        let mut line: Underline = Underline::default();
        line.aim(UPPER, UPPER.center(), true, false, &clock(0));
        line.aim(LOWER, LOWER.center(), true, true, &clock(1));

        assert_eq!(shown(&mut line, 1), LOWER);

        assert!(line.m_payout.rest() && line.m_light.rest());
    }
}
