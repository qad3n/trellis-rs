use super::{Look, Scroll};
use crate::context::{Exit, Hold, Id, Ui};
use crate::input::{Key, Shortcut};
use crate::layout::{Align, Size, Stack};
use crate::motion::Part;
use crate::paint::Layer;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Slot, Space, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, spring};

pub(super) const CANCEL: &str = "Cancel";
const CANCEL_TIP: &str = "Close without changes, same as Escape";
const CLOSE: &str = "Close";
const CLOSE_TIP: &str = "Close, same as Enter or Escape";

// the height a dialog measured last frame and how much of it the caller's content took
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Measured {
    m_whole: f32,
    m_body: f32,
}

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
        let height: f32 = self.state::<Measured>(id).m_whole.max(band);
        let rect: Rect =
            Rect::centered(screen.center(), Vec2::new(theme.sizes.window_width, height).min(screen.size()))
                .keptInside(&screen);
        let mut answer: Answer = Answer::default();
        let measured: Measured = *self.state::<Measured>(id);
        // past the screen the content scrolls and the buttons stay
        let view: Option<f32> = (measured.m_whole > rect.h + 1.0 && rect.h > band)
            .then(|| (measured.m_body - (measured.m_whole - rect.h)).max(theme.sizes.row));
        let next: Measured = self.layer(Layer::Modals, |ui| {
            ui.block(screen);
            ui.holdFocus(id, Hold::Form);
            ui.surface(id, ui.exit(Part::Popups, Exit::Frame(spring::extent(rect.w, rect.h))), |ui| {
                ui.scrim(id, rect);
                ui.sheetScope(Part::Popups, id, rect, None, |ui| {
                    ui.dialogBody(rect, view, title, (primary, ready), add, &mut answer)
                })
            })
        });
        let input: &mut crate::Input = self.eventsMut();
        answer.m_confirmed |= ready && input.take(Shortcut::plain(Key::Enter));
        answer.m_cancelled |= input.take(Shortcut::plain(Key::Escape));
        answer.m_cancelled |= primary.is_empty() && std::mem::take(&mut answer.m_confirmed);
        if answer.m_cancelled {
            *open = false;
        }

        if next != measured {
            *self.state::<Measured>(id) = next;

            self.repaint();
        }

        let mut state: ItemState = self.interact(id, rect, Sense::hover());
        state.m_clicked = answer.m_confirmed && !answer.m_cancelled;
        state.m_submitted = state.m_clicked;
        self.add(state, Look::None)
    }

    // the screen dimmed behind a dialog as it lights over the dialog's size
    pub(super) fn scrim(&mut self, id: Id, rect: Rect) {
        let skin: Style = self.theme().style;
        let screen: Rect = self.screen();
        let light: f32 = self.opening(Part::Popups, id, spring::extent(rect.w, rect.h));
        let dim: f32 = (skin.modal.scrim * self.prefs().m_dim).clamp(0.0, 1.0);
        let scrim: Color = self.color(Slot::Veil).withAlpha(dim * light);
        self.painter().rect(screen, scrim);
    }

    // the dialog box, its title band, the caller's content and the cancel and primary buttons
    fn dialogBody(
        &mut self,
        rect: Rect,
        view: Option<f32>,
        title: &str,
        (primary, ready): (&str, bool),
        add: impl FnOnce(&mut Self),
        answer: &mut Answer,
    ) -> Measured {
        let theme: Theme = *self.theme();
        let band: f32 = theme.sizes.title_band;

        self.dialogFrame(rect, title);

        let crossed: bool = self.dialogClose(Rect::new(rect.x, rect.y, rect.w, band));
        let body: Rect = Rect::new(rect.x, rect.y + band, rect.w, (rect.h - band).max(0.0));
        let stack: Stack = Stack::vertical().withPadding(Space::Md).withGap(Space::Md);
        let (inner, content): (f32, Vec2) = self.stackAt("dialog", body, stack, |ui| {
            let mut inner: f32 = 0.0;
            match view {
                Some(view) => {
                    ui.size(Size::Fixed(view)).scroll(Scroll::Vertical, |ui| {
                        add(ui);

                        inner = ui.used();
                    });
                }

                None => {
                    add(ui);

                    inner = ui.used();
                }
            }

            if primary.is_empty() {
                let [middle, _]: [Rect; 2] = ui.answers(&[CLOSE]);
                answer.m_cancelled = crossed | ui.answer(CLOSE, middle).primary().tip(CLOSE_TIP).clicked();
                return inner;
            }

            let tip: &str = if ready {
                "Confirm, same as Enter"
            } else {
                "Fix what the form says first"
            };
            let [first, second]: [Rect; 2] = ui.answers(&[primary, CANCEL]);
            answer.m_confirmed = ui.enabled(ready).answer(primary, first).primary().tip(tip).clicked();
            answer.m_cancelled = crossed | ui.answer(CANCEL, second).tip(CANCEL_TIP).clicked();
            inner
        });
        let hidden: f32 = view.map_or(0.0, |view| inner - view);
        Measured { m_whole: content.y + band + hidden, m_body: inner }
    }

    // how far the items of this stack reach down it
    fn used(&mut self) -> f32 {
        self.flushItem();

        self.region().content().y
    }

    // a centred line of equal buttons
    pub(super) fn answers(&mut self, texts: &[&str]) -> [Rect; 2] {
        let skin: Style = self.theme().style;
        let pad: f32 = self.theme().spacing.sm;
        let widest: f32 = texts.iter().map(|text| self.measure(TextStyle::Strong, text).x).fold(0.0, f32::max);
        let width: f32 = (widest + pad * 2.0).max(skin.modal.button_width);
        let count: f32 = texts.len() as f32;
        let whole: f32 = width * count + skin.modal.button_gap * (count - 1.0);
        let room: f32 = self.available().w;
        let line: Rect = self.place(Vec2::new(whole.max(room), skin.modal.button_height));
        let left: f32 = line.center().x - whole * 0.5;
        [0.0, width + skin.modal.button_gap].map(|offset| Rect::new(left + offset, line.y, width, line.h))
    }

    pub(super) fn answer(&mut self, text: &str, rect: Rect) -> Response<'_, 'f> {
        let id: Id = self.makeId(("button", text));
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        self.add(state, Look::Button { text: text.to_string(), icon: None })
    }

    // the cross at the end of the title band, it cancels like every window's cross closes it
    fn dialogClose(&mut self, band: Rect) -> bool {
        let theme: Theme = *self.theme();
        let id: Id = self.makeId("close");
        let state: ItemState = self.interact(id, super::closeRect(band), Sense::click());
        let danger: f32 = self.lightOf(Part::Hover, id.with(super::lights::HOVER), state.m_hovered);
        super::closeMark(self.painter(), &theme, band, danger);

        let clicked: bool = state.m_clicked;

        self.add(state, Look::None).tip(CANCEL_TIP);
        clicked
    }

    // the dialog box and its title band
    fn dialogFrame(&mut self, rect: Rect, title: &str) {
        let theme: Theme = *self.theme();
        let band: Rect = Rect::new(rect.x, rect.y, rect.w, theme.sizes.title_band);
        let pad: f32 = theme.spacing.md;

        super::dialogBox(self.painter(), &theme, rect);

        let room: Rect = Rect::new(band.x + pad, band.y, (super::closeRect(band).x - band.x - pad).max(0.0), band.h);
        self.caption(room, title, TextStyle::Heading, Align::Start, theme.palette.get(Slot::Text));
    }
}
