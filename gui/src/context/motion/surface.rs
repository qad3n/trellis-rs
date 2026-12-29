use crate::context::{Id, Ui};
use crate::motion::{Clock, Fade, Motion, Part, Profile};
use crate::paint::{Snapshot, Tape};
use trellis_core::Vec2;
use trellis_core::math::{Rect, spring};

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
    pub(super) m_snapshot: Snapshot,
    pub(super) m_light: Motion,
}

const DAWN_KEY: &str = "window dawn";

impl Ui<'_> {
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
                Exit::Frame(extent) => clock.frameLight(extent),
            };
            light.vent(0.0, profile, &clock);

            self.m_gui.m_ghosts.insert(id, Fading { m_snapshot: snapshot, m_light: light });
        }

        let gui: &mut crate::context::Gui = &mut *self.m_gui;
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

    // how a surface of the part leaves
    pub(crate) fn exit(&self, part: Part, exit: Exit) -> Exit {
        if self.prefs().allows(part) {
            exit
        } else {
            Exit::Snap
        }
    }
}
