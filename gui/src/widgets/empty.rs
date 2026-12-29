use super::Look;
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::layout::{Align, Stack};
use crate::paint::{BoxMetrics, Painter};
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Slot, Space, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

const FADE: &str = "fade";

// the width of a card in an area
fn width(area: f32, skin: &Style) -> f32 {
    (area - skin.empty.sides).min(skin.empty.most.min(area)).max(skin.empty.least)
}

// the room the actions of a card take with the gap above them
fn reserve(actions: f32, skin: &Style) -> f32 {
    if actions > 0.0 {
        skin.empty.action_gap + actions
    } else {
        0.0
    }
}

impl<'f> Ui<'f> {
    // a card centred in an area that has nothing to show, the response is the button's when it has one
    pub fn emptyCard(&mut self, area: Rect, title: &str, message: &str, action: Option<&str>) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let id: Id = self.makeId(("empty", title));
        let wide: f32 = width(area.w, &skin);
        let lines: Vec<String> = self.broken(message, wide - skin.empty.pad * 2.0);
        let actions: f32 = if action.is_some() {
            skin.empty.action_height
        } else {
            0.0
        };
        let tall: f32 = self.cardHeight(lines.len(), actions);
        let left: f32 = area.x + (area.w - wide) * 0.5;
        let rect: Rect = Rect::new(left, area.y + ((area.h - tall) * 0.5).max(0.0), wide, tall);
        let light: f32 = self.light(id.with(FADE), true);
        self.faded(light, |ui| {
            super::frame(ui.painter(), &theme, rect, theme.blockFill(), theme.palette.get(Slot::ContainerBorder));

            let stripe: Rect = Rect::new(rect.x, rect.y, rect.w, skin.empty.stripe);
            ui.painter().stroke(stripe, theme.palette.get(Slot::Accent));

            ui.cardText(rect, title, &lines);
        });

        let Some(action) = action else {
            let state: ItemState = self.interact(id, rect, Sense::hover());
            return self.add(state, Look::None).said(Role::Label, title, message);
        };

        let shown: ItemState = ItemState::new(id, rect, true);
        self.note(&shown, Role::Label, title, false, None);

        let button: Rect = Rect::new(
            rect.center().x - skin.empty.action_width * 0.5,
            rect.bottom() - skin.empty.bottom - skin.empty.action_height,
            skin.empty.action_width,
            skin.empty.action_height,
        );
        self.pressAt(id.with("action"), button, action)
    }

    // the same text filling the area with no box, a row of the given height below it takes the actions
    pub fn emptyFill(&mut self, area: Rect, title: &str, message: &str, actions: f32, add: impl FnOnce(&mut Self)) {
        let skin: Style = self.theme().style;
        let id: Id = self.makeId(("empty", title));
        let lines: Vec<String> = self.broken(message, area.w - skin.empty.pad * 2.0);
        let tall: f32 = self.cardHeight(lines.len(), actions);
        let shift: f32 = ((area.h - tall) * 0.5).max(0.0);
        let rect: Rect = Rect::new(area.x, area.y + shift, area.w, tall);
        let light: f32 = self.light(id.with(FADE), true);
        self.faded(light, |ui| {
            ui.cardText(rect, title, &lines);

            let shown: ItemState = ItemState::new(id, rect, true);
            ui.note(&shown, Role::Label, title, false, None);

            if actions <= 0.0 {
                return;
            }

            let top: f32 = rect.bottom() - skin.empty.bottom - actions;
            let row: Rect = Rect::new(rect.x + skin.empty.pad, top, rect.w - skin.empty.pad * 2.0, actions);
            ui.stackAt("actions", row, Stack::horizontal(), add);
        });
    }

    // the height a card of this width needs, for sizing the area it goes in
    pub fn emptyHeight(&mut self, wide: f32, message: &str, actions: f32) -> f32 {
        let skin: Style = self.theme().style;
        let lines: usize = self.broken(message, wide - skin.empty.pad * 2.0).len();
        self.cardHeight(lines, actions)
    }

    fn cardHeight(&mut self, lines: usize, actions: f32) -> f32 {
        let skin: Style = self.theme().style;
        let written: f32 = if lines == 0 {
            0.0
        } else {
            skin.empty.gap + self.cardLine() * lines as f32
        };
        skin.empty.top + skin.empty.title + written + reserve(actions, &skin) + skin.empty.bottom
    }

    fn cardLine(&mut self) -> f32 {
        let skin: Style = self.theme().style;
        let size: f32 = skin.empty.text.size(&self.theme().fonts);
        self.fonts().lineHeight(skin.empty.text.face(), size)
    }

    fn cardText(&mut self, rect: Rect, title: &str, lines: &[String]) {
        let skin: Style = self.theme().style;
        let (ink, muted): (Color, Color) = (self.color(Slot::Text), self.color(Slot::MutedText));
        let inner: Rect = Rect::new(
            rect.x + skin.empty.pad,
            rect.y + skin.empty.top,
            rect.w - skin.empty.pad * 2.0,
            skin.empty.title,
        );
        self.caption(inner, title, skin.empty.header, Align::Center, ink);

        let tall: f32 = self.cardLine();
        let size: f32 = skin.empty.text.size(&self.theme().fonts);
        for (index, line) in lines.iter().enumerate() {
            let wide: f32 = self.measure(skin.empty.text, line).x;
            let top: f32 = inner.bottom() + skin.empty.gap + index as f32 * tall;
            let at: Vec2 = Vec2::new(inner.center().x - wide * 0.5, top);
            self.painter().text(at, skin.empty.text.face(), size, line, muted);
        }
    }

    fn broken(&mut self, text: &str, room: f32) -> Vec<String> {
        let theme: Theme = *self.theme();
        let style: TextStyle = theme.style.empty.text;
        self.fonts().broken(style.face(), style.size(&theme.fonts), text, room)
    }
}

impl<'f> Ui<'f> {
    // what an empty area is for in one sentence, for an area whose start action already sits in its header or row bar
    pub fn emptyNote(&mut self, sentence: &str) { self.notice(sentence, 0.0); }

    // what an empty area is for in one sentence and the one button that starts it, the response is the button's
    pub fn emptyState(&mut self, sentence: &str, action: &str) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let shown: Rect = self.notice(sentence, skin.empty.action_gap + skin.empty.action_height);
        let pad: f32 = self.theme().spacing.md;
        let wanted: f32 = self.measure(TextStyle::Body, action).x + pad * 2.0;
        let width: f32 = wanted.max(skin.empty.action_width).min(shown.w);
        let top: f32 = shown.bottom() - skin.empty.pad - skin.empty.action_height;
        let rect: Rect = Rect::new(shown.center().x - width * 0.5, top, width, skin.empty.action_height);
        let id: Id = self.makeId(("button", action));
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        self.add(state, Look::Button { text: action.to_string(), icon: None })
    }

    // the card with its sentence and spare room at its foot
    fn notice(&mut self, sentence: &str, spare: f32) -> Rect {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();

        self.space(Space::Xl);

        let room: f32 = self.available().w;
        let width: f32 = width(room, &skin).min(room);
        let inner: f32 = (width - skin.empty.pad * 2.0).max(1.0);
        let style: TextStyle = skin.empty.text;
        let size: f32 = style.size(&theme.fonts);
        let text: f32 = self.fonts().measureWrapped(style.face(), size, sentence, inner).y;
        let height: f32 = skin.empty.top + text + spare + skin.empty.pad;
        let line: Rect = self.place(Vec2::new(width, height));

        self.space(Space::Xl);

        let rect: Rect = Rect::new(line.center().x - width * 0.5, line.y, width, height);

        let id: Id = self.makeId(("empty", sentence));
        let light: f32 = self.light(id, true);
        self.faded(light, |ui| {
            let painter: &mut Painter = ui.painter();
            super::block(painter, &theme, rect);

            let metrics: BoxMetrics = painter.metrics(rect, theme.rounding.panel, theme.sizes.border);
            painter.stripe(&metrics, skin.empty.stripe, theme.palette.get(Slot::Accent));

            let body: Rect = Rect::new(rect.x + skin.empty.pad, rect.y + skin.empty.top, inner, text);
            ui.inside("empty", body, |ui| ui.centred(sentence, style, Slot::MutedText));
        });
        rect
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cardsStayBetweenTheirLeastAndMostWidth() {
        assert_eq!(width(400.0, &Style::default()), 320.0);
        assert_eq!(width(900.0, &Style::default()), Style::default().empty.most);
        assert_eq!(width(280.0, &Style::default()), Style::default().empty.least);
    }

    #[test]
    fn onlyActionsReserveRoom() {
        assert_eq!(reserve(0.0, &Style::default()), 0.0);
        assert_eq!(reserve(Style::default().empty.action_height, &Style::default()), 40.0);
    }
}
