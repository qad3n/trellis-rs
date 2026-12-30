use crate::context::{Id, Ui};
use crate::motion::{Clock, Fade, Motion, Part, Profile};
use crate::paint::{Snapshot, Tape};
use trellis_core::Vec2;
use trellis_core::math::{Rect, spring};

// where a surface keeps its own light
pub(crate) const LIGHT_KEY: &str = "light";
const DAWN_KEY: &str = "window dawn";

// how a surface leaves once it stops drawing, by what took it away
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Exit {
    // the person took it away
    Cut,
    // the system let it go
    Release,
    // window or sheet of this size
    Frame(f32),
    // gone at once
    Snap,
}

// a surface that stopped drawing, replayed from its last frame while its light fades
#[derive(Clone, Debug)]
pub(crate) struct Fading {
    pub(crate) m_snapshot: Snapshot,
    pub(crate) m_light: Motion,
    // light last frame drew it at
    m_drawn: f32,
}

impl Fading {
    pub(crate) fn new(snapshot: Snapshot, mut light: Motion, profile: Profile, clock: &Clock) -> Self {
        let drawn: f32 = light.light(clock);

        light.vent(0.0, profile, clock);
        Self { m_snapshot: snapshot, m_light: light, m_drawn: drawn }
    }

    // share of the recorded look left
    pub(crate) fn alpha(&mut self, clock: &Clock) -> f32 {
        let light: f32 = self.m_light.light(clock);
        if self.m_drawn <= 0.0 {
            return 0.0;
        }

        (light / self.m_drawn).min(1.0)
    }
}

impl Ui<'_> {
    // records a surface's shapes under the id so it fades out from its last frame by the exit once it
    // stops drawing
    pub fn surface<R>(&mut self, id: Id, exit: Exit, add: impl FnOnce(&mut Self) -> R) -> R {
        let tape: Tape = self.beginSurface(id, exit);
        let result: R = add(self);

        self.endSurface(id, exit, tape);
        result
    }

    pub(crate) fn beginSurface(&mut self, id: Id, exit: Exit) -> Tape {
        self.flushItem();

        if let Some(fading) = self.m_gui.m_ghosts.remove(&id) {
            self.resume(id, fading.m_light, exit);
        }

        self.m_gui.m_painter.startTape()
    }

    pub(crate) fn endSurface(&mut self, id: Id, exit: Exit, tape: Tape) {
        self.flushItem();

        self.m_gui.m_painter.endTape(id, tape);

        self.m_gui.m_exits.insert(id, exit);
    }

    // sheet back mid fade carries on from its light
    fn resume(&mut self, id: Id, light: Motion, exit: Exit) {
        let key: Id = id.with(LIGHT_KEY);
        if self.m_gui.m_storage.peek::<Motion>(key).is_none() {
            return;
        }

        *self.state::<Motion>(key) = light;

        self.m_gui.m_lastExits.insert(id, exit);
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

            let kept: Option<Motion> = self.m_gui.m_storage.peek::<Motion>(id.with(LIGHT_KEY)).copied();
            let light: Motion = kept.unwrap_or_else(|| Motion::at(1.0, &clock));
            let profile: Profile = match exit {
                Exit::Cut | Exit::Snap => clock.light(),
                Exit::Release => clock.release(snapshot.extent()),
                Exit::Frame(extent) => clock.frameLight(extent),
            };

            self.m_gui.m_ghosts.insert(id, Fading::new(snapshot, light, profile, &clock));
        }

        let gui: &mut crate::context::Gui = &mut *self.m_gui;
        for fading in gui.m_ghosts.values_mut() {
            let alpha: f32 = fading.alpha(&gui.m_clock);

            gui.m_moving |= !fading.m_light.rest();

            let previous: crate::paint::Layer = gui.m_painter.setLayer(fading.m_snapshot.layer());

            gui.m_painter.replay(&fading.m_snapshot, alpha, Vec2::ZERO, None);
            gui.m_painter.setLayer(previous);
        }
        gui.m_ghosts.retain(|_, fading| !fading.m_light.dark());

        std::mem::swap(&mut gui.m_lastExits, &mut gui.m_exits);

        gui.m_exits.clear();
    }

    // how a surface of the part leaves
    pub(crate) fn exit(&self, part: Part, exit: Exit) -> Exit {
        if self.prefs().allows(part) {
            exit
        } else {
            Exit::Snap
        }
    }
}
