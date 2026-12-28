mod backdrop;
mod geometry;
mod notice;
mod overlay;
mod page;
mod plan;
mod presets;
mod press;
mod scroll;
mod sticky;
mod switch;
mod window;

use crate::context::{Id, Ui};
use crate::motion::{Clock, Fade, Motion};
use crate::paint::{Tape, Touch};
use crate::theme::Slot;
pub use backdrop::Backdrop;
use notice::Notice;
pub use page::MenuView;
pub use presets::MenuMotion;
use std::hash::Hash;
pub use sticky::Sticky;
use trellis_core::math::{Rect, spring};
use window::Frame;

// a movable window
#[derive(Clone, Debug)]
pub struct Menu {
    m_title: Vec<(String, Slot)>,
    m_meta: String,
    m_backdrop: Option<Backdrop>,
    m_opening: MenuMotion,
    m_closing: MenuMotion,
    // how strongly popups darken what is behind them
    m_dim: f32,
    m_open: bool,
    m_light: Motion,
    m_frame: Frame,
    m_notice: Notice,
    m_toggled: bool,
}

impl Menu {
    pub fn new(title: &str) -> Self {
        Self {
            m_title: vec![(title.to_string(), Slot::Text)],
            m_meta: String::new(),
            m_backdrop: None,
            m_opening: MenuMotion::default(),
            m_closing: MenuMotion::default(),
            m_dim: 1.0,
            m_open: false,
            m_light: Motion::default(),
            m_frame: Frame::new(),
            m_notice: Notice::default(),
            m_toggled: false,
        }
    }

    pub fn withMeta(mut self, meta: &str) -> Self {
        self.m_meta = meta.to_string();
        self
    }

    pub fn withRect(mut self, rect: Rect) -> Self {
        self.m_frame.m_rect = rect;
        self
    }

    pub fn withMotion(mut self, opening: MenuMotion, closing: MenuMotion) -> Self {
        self.m_opening = opening;
        self.m_closing = closing;
        self
    }

    pub fn withBackdrop(mut self, backdrop: Backdrop) -> Self {
        self.m_backdrop = Some(backdrop);
        self
    }

    pub fn setTitle(&mut self, runs: &[(&str, Slot)]) {
        self.m_title = runs.iter().map(|(text, slot)| ((*text).to_string(), *slot)).collect();
    }

    pub fn setMeta(&mut self, meta: &str) { self.m_meta = meta.to_string(); }

    pub fn setBackdrop(&mut self, backdrop: Option<Backdrop>) { self.m_backdrop = backdrop; }

    // the share of the full darkening behind popups
    pub fn setDim(&mut self, share: f32) { self.m_dim = share.clamp(0.0, 1.0); }

    pub fn opened(&self) -> bool { self.m_open }

    pub fn setOpen(&mut self, open: bool) {
        if self.m_open != open {
            self.toggle();
        }
    }

    pub fn toggle(&mut self) {
        self.m_open = !self.m_open;
        self.m_toggled = true;

        self.m_notice.snap();
    }

    pub fn rect(&self) -> Rect { self.m_frame.m_rect }

    pub fn setRect(&mut self, rect: Rect) { self.m_frame.m_rect = rect; }

    // the answer comes through confirmed
    pub fn confirm(&mut self, key: impl Hash, text: &str) { self.m_notice.open(Some(Id::new(key)), text.to_string()); }

    // tells something over the window
    pub fn info(&mut self, text: &str) { self.m_notice.open(None, text.to_string()); }

    // true once per confirmed question
    pub fn confirmed(&mut self, key: impl Hash) -> bool { self.m_notice.take(Id::new(key)) }

    pub fn show(&mut self, ui: &mut Ui<'_>) {
        if std::mem::take(&mut self.m_toggled) {
            ui.setFocus(None);
        }

        self.m_frame.fit(ui);

        let clock: Clock = *ui.clock();
        let rect: Rect = self.m_frame.m_rect;
        let light: f32 = Fade::frame(&mut self.m_light, self.m_open, spring::extent(rect.w, rect.h), &clock);

        ui.m_gui.m_moving |= !self.m_light.rest();

        if light <= 0.0 && !self.m_open {
            self.m_frame.drop();
            return;
        }

        let id: Id = ui.makeId("menu");
        let reach: Rect = rect.inset(-geometry::window::REACH);
        ui.floating(id, reach, |ui| {
            ui.id(id, |ui| {
                ui.sealed(!self.m_open, |ui| ui.faded(light, |ui| self.draw(ui, id, light)));
            });
        });
    }

    fn draw(&mut self, ui: &mut Ui<'_>, id: Id, light: f32) {
        let tape: Tape = ui.painter().startTape();

        self.m_notice.poll(ui);

        self.frame(ui, id.with("frame"));

        if self.m_open {
            ui.block(self.m_frame.m_rect);
        }

        self.m_notice.show(ui, self.m_frame.m_rect, self.m_dim);

        let motion: MenuMotion = if self.m_open {
            self.m_opening
        } else {
            self.m_closing
        };
        if ui.clock().moves() {
            let touch: Touch = motion.touch(self.m_frame.m_rect, light);
            ui.painter().retouch(&tape, &touch);
        }
    }
}
