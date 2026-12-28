use super::geometry::layout::VEIL;
use super::press::press;
use crate::context::{Id, Ui};
use crate::input::{Input, Key, Shortcut};
use crate::layout::Align;
use crate::motion::{Clock, Fade, Motion};
use crate::paint::{Layer, Painter};
use crate::text::{FontSet, TextStyle};
use crate::theme::{Control, Slot, Theme};
use crate::widgets::footShade;
use std::cell::RefMut;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, spring};

mod layout {
    pub const WIDTH: f32 = 360.0;
    pub const PAD: f32 = 20.0;
    pub const BUTTON_WIDTH: f32 = 90.0;
    pub const BUTTON_HEIGHT: f32 = 32.0;
    pub const BUTTON_GAP: f32 = 10.0;
    pub const SCRIM: f32 = 0.5;
}

const CONFIRM: &str = "OK";
const CANCEL: &str = "Cancel";

#[derive(Clone, Debug, Default)]
pub(crate) struct Notice {
    m_text: String,
    // none for a message with nothing to confirm
    m_key: Option<Id>,
    m_confirmed: Option<Id>,
    m_open: bool,
    m_light: Motion,
}

impl Notice {
    pub(crate) fn opened(&self) -> bool { self.m_open }

    pub(crate) fn open(&mut self, key: Option<Id>, text: String) {
        self.m_open = true;
        self.m_key = key;
        self.m_text = text;
    }

    pub(crate) fn snap(&mut self) {
        self.m_open = false;
        self.m_light = Motion::default();
    }

    pub(crate) fn take(&mut self, key: Id) -> bool { self.m_confirmed.take_if(|confirmed| *confirmed == key).is_some() }

    fn close(&mut self, confirmed: bool) {
        self.m_open = false;
        self.m_confirmed = self.m_key.take().filter(|_| confirmed);
    }

    // quiet while a field holds the keyboard
    pub(crate) fn poll(&mut self, ui: &mut Ui<'_>) {
        if !self.m_open || !ui.interactive() || ui.typing() {
            return;
        }

        let input: &mut Input = ui.eventsMut();
        let confirmed: bool = input.take(Shortcut::plain(Key::Enter));
        if confirmed || input.take(Shortcut::plain(Key::Escape)) {
            self.close(confirmed);
        }
    }

    pub(crate) fn show(&mut self, ui: &mut Ui<'_>, window: Rect, dim: f32) {
        let theme: Theme = *ui.theme();
        let clock: Clock = *ui.clock();
        if !self.m_open && self.m_light.dark() {
            return;
        }

        let wide: f32 = layout::WIDTH - layout::PAD * 2.0;
        let rows: Vec<String> = lines(&mut ui.fonts(), &theme, &self.m_text, wide);
        let line: f32 = ui.fonts().lineHeight(TextStyle::Popup.face(), theme.fonts.popup);
        let text: f32 = line * rows.len() as f32;
        let size: Vec2 = Vec2::new(layout::WIDTH, text + layout::BUTTON_HEIGHT + layout::PAD * 3.0);
        let rect: Rect = Rect::centered(window.center(), size);
        let light: f32 = Fade::frame(&mut self.m_light, self.m_open, spring::extent(size.x, size.y), &clock);

        ui.m_gui.m_moving |= !self.m_light.rest();

        ui.layer(Layer::Modals, |ui| {
            if self.m_open {
                ui.block(window);
            }

            let scrim: Color = VEIL.withAlpha((layout::SCRIM * dim).clamp(0.0, 1.0) * light);
            ui.painter().rect(window, scrim);
            ui.sealed(!self.m_open, |ui| {
                ui.faded(light, |ui| {
                    drawBox(ui.painter(), &theme, rect);

                    for (index, row) in rows.iter().enumerate() {
                        let top: f32 = rect.y + layout::PAD + line * index as f32;
                        let room: Rect = Rect::new(rect.x + layout::PAD, top, wide, line);
                        ui.caption(room, row, TextStyle::Popup, Align::Center, theme.palette.get(Slot::Text));
                    }

                    self.buttons(ui, rect);
                });
            });
        });
    }

    fn buttons(&mut self, ui: &mut Ui<'_>, rect: Rect) {
        let count: f32 = if self.m_key.is_some() { 2.0 } else { 1.0 };
        let step: f32 = layout::BUTTON_WIDTH + layout::BUTTON_GAP;
        let left: f32 = rect.center().x - (step * count - layout::BUTTON_GAP) * 0.5;
        let top: f32 = rect.bottom() - layout::PAD - layout::BUTTON_HEIGHT;
        let cell = |place: f32| Rect::new(left + step * place, top, layout::BUTTON_WIDTH, layout::BUTTON_HEIGHT);
        let asks: bool = self.m_key.is_some();
        let confirm: Id = ui.makeId(CONFIRM);
        if press(ui, confirm, cell(0.0), CONFIRM, Control::Primary) {
            self.close(true);
        }

        let cancel: Id = ui.makeId(CANCEL);
        if asks && press(ui, cancel, cell(1.0), CANCEL, Control::Button) {
            self.close(false);
        }
    }
}

fn drawBox(painter: &mut Painter, theme: &Theme, rect: Rect) {
    let (radius, window): (f32, Color) = (theme.rounding.popup, theme.palette.get(Slot::Window));
    painter.roundRect(rect, radius, window);
    painter.border(rect, radius, theme.sizes.border, theme.palette.get(Slot::PopupBorder));

    footShade(painter, theme, rect, window);
}

// the text broken at spaces to the width
fn lines(fonts: &mut RefMut<'_, FontSet>, theme: &Theme, text: &str, width: f32) -> Vec<String> {
    let style: TextStyle = TextStyle::Popup;
    let mut lines: Vec<String> = Vec::new();
    for paragraph in text.lines() {
        let mut line: String = String::new();
        for word in paragraph.split_whitespace() {
            let longer: String = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if line.is_empty() || fonts.measure(style.face(), style.size(&theme.fonts), &longer).x <= width {
                line = longer;
                continue;
            }

            lines.push(std::mem::replace(&mut line, word.to_string()));
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onlyTheConfirmedKeyAnswersAndOnlyOnce() {
        let (key, other): (Id, Id) = (Id::new("reset"), Id::new("other"));
        let mut notice: Notice = Notice::default();
        notice.open(Some(key), String::new());
        notice.close(true);

        assert!(!notice.take(other));
        assert!(notice.take(key) && !notice.take(key));

        notice.open(Some(key), String::new());
        notice.close(false);

        assert!(!notice.take(key));
    }
}
