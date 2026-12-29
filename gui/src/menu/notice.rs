use super::press::{Face, press};
use crate::context::{Hold, Id, Ui};
use crate::input::{Input, Key, Shortcut};
use crate::layout::Align;
use crate::motion::{Clock, Fade, Motion, Part};
use crate::paint::Layer;
use crate::text::TextStyle;
use crate::theme::{Control, Slot, Style, Theme};
use crate::widgets::floating;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, spring};

const CONFIRM: &str = "OK";
const CANCEL: &str = "Cancel";

#[derive(Clone, Debug, Default)]
pub(crate) struct Notice {
    m_text: String,
    // none for plain message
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
        self.m_confirmed = self.m_key.filter(|_| confirmed);
    }

    pub(crate) fn poll(&mut self, ui: &mut Ui<'_>) {
        if !self.m_open || !ui.interactive() || ui.typing() {
            return;
        }

        // focused button reads enter first
        let free: bool = ui.focused().is_none();
        let input: &mut Input = ui.eventsMut();
        let confirmed: bool = free && input.take(Shortcut::plain(Key::Enter));
        if confirmed || input.take(Shortcut::plain(Key::Escape)) {
            self.close(confirmed);
        }
    }

    pub(crate) fn show(&mut self, ui: &mut Ui<'_>, window: Rect) {
        let skin: Style = ui.theme().style;
        let theme: Theme = *ui.theme();
        let clock: Clock = ui.clock().of(Part::Popups);
        if !self.m_open && self.m_light.dark() {
            return;
        }

        let wide: f32 = skin.notice.width - skin.notice.pad * 2.0;
        let rows: Vec<String> = ui.fonts().broken(TextStyle::Popup.face(), theme.fonts.popup, &self.m_text, wide);
        let line: f32 = ui.fonts().lineHeight(TextStyle::Popup.face(), theme.fonts.popup);
        let text: f32 = line * rows.len() as f32;
        let size: Vec2 = Vec2::new(skin.notice.width, text + skin.modal.button_height + skin.notice.pad * 3.0);
        let rect: Rect = Rect::centered(window.center(), size);
        let light: f32 = Fade::frame(&mut self.m_light, self.m_open, spring::extent(size.x, size.y), &clock);

        ui.m_gui.m_moving |= !self.m_light.rest();

        let id: Id = ui.makeId("notice");
        ui.layer(Layer::Modals, |ui| {
            if self.m_open {
                ui.block(window);
                ui.holdFocus(id, Hold::Form);
            }

            let scrim: Color =
                ui.color(Slot::Veil).withAlpha((skin.modal.scrim * ui.prefs().m_dim).clamp(0.0, 1.0) * light);
            ui.painter().roundRect(window, theme.windowRadius(), scrim);
            ui.sealed(!self.m_open, |ui| {
                ui.faded(light, |ui| {
                    floating(
                        ui.painter(),
                        &theme,
                        rect,
                        theme.palette.get(Slot::Window),
                        theme.palette.get(Slot::PopupBorder),
                    );

                    for (index, row) in rows.iter().enumerate() {
                        let top: f32 = rect.y + skin.notice.pad + line * index as f32;
                        let room: Rect = Rect::new(rect.x + skin.notice.pad, top, wide, line);
                        ui.caption(room, row, TextStyle::Popup, Align::Center, theme.palette.get(Slot::Text));
                    }

                    self.buttons(ui, rect);
                });
            });
        });
    }

    fn buttons(&mut self, ui: &mut Ui<'_>, rect: Rect) {
        let skin: Style = ui.theme().style;
        let count: f32 = if self.m_key.is_some() { 2.0 } else { 1.0 };
        let step: f32 = skin.modal.button_width + skin.modal.button_gap;
        let left: f32 = rect.center().x - (step * count - skin.modal.button_gap) * 0.5;
        let top: f32 = rect.bottom() - skin.notice.pad - skin.modal.button_height;
        let cell = |place: f32| Rect::new(left + step * place, top, skin.modal.button_width, skin.modal.button_height);
        let asks: bool = self.m_key.is_some();
        let confirm: Id = ui.makeId(CONFIRM);
        if press(ui, confirm, cell(0.0), Face::text(CONFIRM), Control::Primary) {
            self.close(true);
        }

        let cancel: Id = ui.makeId(CANCEL);
        if asks && press(ui, cancel, cell(1.0), Face::text(CANCEL), Control::Button) {
            self.close(false);
        }
    }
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

    #[test]
    fn aClosedQuestionKeepsBothButtonsWhileItFades() {
        let key: Id = Id::new("reset");
        for confirmed in [true, false] {
            let mut notice: Notice = Notice::default();
            notice.open(Some(key), String::new());
            notice.close(confirmed);

            assert_eq!(notice.m_key, Some(key));
        }
    }
}
