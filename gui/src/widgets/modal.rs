use super::Look;
use crate::context::{Exit, Id, Ui};
use crate::input::{Key, Shortcut};
use crate::layout::Stack;
use crate::paint::{Layer, Painter};
use crate::response::{ItemState, Response, Sense};
use crate::text::Face;
use crate::theme::{Slot, Space, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, spring};

const CANCEL: &str = "Cancel";
const CANCEL_TIP: &str = "Close without changes, same as Escape";
const CLOSE: &str = "Close";
const CLOSE_TIP: &str = "Close, same as Enter or Escape";

// the height a dialog measured last frame
#[derive(Clone, Copy, Debug, Default)]
struct Measured(f32);

// what the dialog buttons and keys asked for this frame
#[derive(Default)]
struct Answer {
    m_confirmed: bool,
    m_cancelled: bool,
}

impl<'f> Ui<'f> {
    // a dialog over a dimmed screen that blocks input below, submitted by its primary button or enter,
    // escape and cancel set open false, the caller closes it after a submit it accepts
    pub fn modal(
        &mut self,
        title: &str,
        open: &mut bool,
        primary: &str,
        add: impl FnOnce(&mut Self),
    ) -> Response<'_, 'f> {
        self.dialog(title, open, primary, true, add)
    }

    // a dialog that only tells: one close button, and enter, escape and the cross shut it too
    pub fn info(&mut self, title: &str, open: &mut bool, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        self.dialog(title, open, "", true, add)
    }

    // a modal whose primary button and enter stay off until ready, for forms that validate as they are typed,
    // with no primary text it has nothing to confirm and shows one close button
    pub fn dialog(
        &mut self,
        title: &str,
        open: &mut bool,
        primary: &str,
        ready: bool,
        add: impl FnOnce(&mut Self),
    ) -> Response<'_, 'f> {
        let id: Id = self.makeId(("modal", title));
        let theme: Theme = *self.theme();
        let screen: Rect = self.screen();
        if !*open {
            return self.add(ItemState::new(id, Rect::new(0.0, 0.0, 0.0, 0.0), true), Look::None);
        }

        let band: f32 = theme.sizes.title_band;
        let height: f32 = self.state::<Measured>(id).0.max(band);
        let rect: Rect =
            Rect::centered(screen.center(), Vec2::new(theme.sizes.window_width, height)).keptInside(&screen);
        let mut answer: Answer = Answer::default();
        let content: Vec2 = self.layer(Layer::Modals, |ui| {
            ui.block(screen);
            ui.surface(id, Exit::Cut, |ui| {
                ui.scrim(id, rect);
                ui.sheetScope(id, rect, None, |ui| ui.dialogBody(rect, title, primary, ready, add, &mut answer))
            })
        });
        let input: &mut crate::Input = self.eventsMut();
        answer.m_confirmed |= ready && input.take(Shortcut::plain(Key::Enter));
        answer.m_cancelled |= input.take(Shortcut::plain(Key::Escape));
        answer.m_cancelled |= primary.is_empty() && std::mem::take(&mut answer.m_confirmed);
        if answer.m_cancelled {
            *open = false;
        }

        let measured: f32 = content.y + band;
        if self.state::<Measured>(id).0 != measured {
            self.state::<Measured>(id).0 = measured;

            self.repaint();
        }

        let mut state: ItemState = self.interact(id, rect, Sense::hover());
        state.m_clicked = answer.m_confirmed && !answer.m_cancelled;
        state.m_submitted = state.m_clicked;
        self.add(state, Look::None)
    }

    // the screen dimmed behind a dialog as it lights over the dialog's size
    fn scrim(&mut self, id: Id, rect: Rect) {
        let theme: Theme = *self.theme();
        let screen: Rect = self.screen();
        let light: f32 = self.opening(id, spring::extent(rect.w, rect.h));
        let scrim: Color = theme.palette.get(Slot::Window).withAlpha((1.0 - theme.disabled) * light);
        self.painter().rect(screen, scrim);
    }

    // the dialog box, its title band, the caller's content and the cancel and primary buttons
    fn dialogBody(
        &mut self,
        rect: Rect,
        title: &str,
        primary: &str,
        ready: bool,
        add: impl FnOnce(&mut Self),
        answer: &mut Answer,
    ) -> Vec2 {
        let theme: Theme = *self.theme();
        let band: f32 = theme.sizes.title_band;

        self.dialogFrame(rect, title);

        let crossed: bool = self.dialogClose(Rect::new(rect.x, rect.y, rect.w, band));
        let body: Rect = Rect::new(rect.x, rect.y + band, rect.w, (rect.h - band).max(0.0));
        let stack: Stack = Stack::vertical().withPadding(Space::Md).withGap(Space::Md);
        self.stackAt("dialog", body, stack, |ui| {
            add(ui);
            ui.row(|ui| {
                ui.spacer();
                if primary.is_empty() {
                    answer.m_cancelled = crossed | ui.button(CLOSE).primary().tip(CLOSE_TIP).clicked();
                    return;
                }

                answer.m_cancelled = crossed | ui.button(CANCEL).tip(CANCEL_TIP).clicked();
                let tip: &str = if ready {
                    "Confirm, same as Enter"
                } else {
                    "Fix what the form says first"
                };
                answer.m_confirmed = ui.enabled(ready).button(primary).primary().tip(tip).clicked();
            });
        })
        .1
    }

    // the cross at the end of the title band, it cancels like every window's cross closes it
    fn dialogClose(&mut self, band: Rect) -> bool {
        let theme: Theme = *self.theme();
        let id: Id = self.makeId("close");
        let state: ItemState = self.interact(id, super::closeRect(band), Sense::click());
        let danger: f32 = self.light(id.with(super::lights::HOVER), state.m_hovered);
        super::closeMark(self.painter(), &theme, band, danger);

        let clicked: bool = state.m_clicked;

        self.add(state, Look::None).tip(CANCEL_TIP);
        clicked
    }

    // the dialog box and its title band
    fn dialogFrame(&mut self, rect: Rect, title: &str) {
        let theme: Theme = *self.theme();
        let band: Rect = Rect::new(rect.x, rect.y, rect.w, theme.sizes.title_band);
        let size: f32 = theme.fonts.body;
        let height: f32 = self.fonts().lineHeight(Face::Sans, size);
        let radius: f32 = theme.rounding.popup;
        let painter: &mut Painter = self.painter();
        painter.roundRect(rect, radius, theme.palette.get(Slot::Panel));
        painter.rect(band, theme.palette.get(Slot::TitleBar));
        painter.stroke(Rect::new(band.x, band.y, band.w, theme.sizes.bar), theme.palette.get(Slot::Accent));

        let origin: Vec2 = Vec2::new(band.x + theme.spacing.md, band.center().y - height * 0.5);
        painter.text(origin, Face::Sans, size, title, theme.palette.get(Slot::Text));
        painter.border(rect, radius, theme.sizes.border, theme.palette.get(Slot::Border));
    }
}
