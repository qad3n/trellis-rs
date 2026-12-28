use super::Look;
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::layout::{Align, Stack};
use crate::response::{ItemState, Response, Sense};
use crate::theme::{Slot, Theme};
use layout::{action, sheet};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod layout {
    use crate::text::TextStyle;

    pub mod sheet {
        use super::TextStyle;

        pub const HEADER: TextStyle = TextStyle::Heading;
        pub const TEXT: TextStyle = TextStyle::Compact;
        pub const LEAST: f32 = 240.0;
        pub const MOST: f32 = 380.0;
        pub const SIDES: f32 = 80.0;
        pub const PAD: f32 = 18.0;
        pub const TOP: f32 = 16.0;
        pub const BOTTOM: f32 = 18.0;
        pub const TITLE: f32 = 24.0;
        pub const GAP: f32 = 6.0;
        pub const STRIPE: f32 = 3.0;
    }

    pub mod action {
        pub const GAP: f32 = 12.0;
        pub const HEIGHT: f32 = 28.0;
        pub const WIDTH: f32 = 110.0;
    }
}

const FADE: &str = "fade";

// the width of a card in an area
fn width(area: f32) -> f32 { (area - sheet::SIDES).min(sheet::MOST.min(area)).max(sheet::LEAST) }

// the room the actions of a card take with the gap above them
fn reserve(actions: f32) -> f32 {
    if actions > 0.0 {
        action::GAP + actions
    } else {
        0.0
    }
}

impl<'f> Ui<'f> {
    // a card centred in an area that has nothing to show, the response is the button's when it has one
    pub fn emptyCard(&mut self, area: Rect, title: &str, message: &str, action: Option<&str>) -> Response<'_, 'f> {
        let theme: Theme = *self.theme();
        let id: Id = self.makeId(("empty", title));
        let wide: f32 = width(area.w);
        let lines: Vec<String> = self.broken(message, wide - sheet::PAD * 2.0);
        let actions: f32 = if action.is_some() {
            action::HEIGHT
        } else {
            0.0
        };
        let tall: f32 = self.cardHeight(lines.len(), actions);
        let left: f32 = area.x + (area.w - wide) * 0.5;
        let rect: Rect = Rect::new(left, area.y + ((area.h - tall) * 0.5).max(0.0), wide, tall);
        let light: f32 = self.light(id.with(FADE), true);
        self.faded(light, |ui| {
            super::frame(ui.painter(), &theme, rect, theme.blockFill(), theme.palette.get(Slot::ContainerBorder));

            let stripe: Rect = Rect::new(rect.x, rect.y, rect.w, sheet::STRIPE);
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
            rect.center().x - action::WIDTH * 0.5,
            rect.bottom() - sheet::BOTTOM - action::HEIGHT,
            action::WIDTH,
            action::HEIGHT,
        );
        self.pressAt(id.with("action"), button, action)
    }

    // the same text filling the area with no box, a row of the given height below it takes the actions
    pub fn emptyFill(&mut self, area: Rect, title: &str, message: &str, actions: f32, add: impl FnOnce(&mut Self)) {
        let id: Id = self.makeId(("empty", title));
        let lines: Vec<String> = self.broken(message, area.w - sheet::PAD * 2.0);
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

            let top: f32 = rect.bottom() - sheet::BOTTOM - actions;
            let row: Rect = Rect::new(rect.x + sheet::PAD, top, rect.w - sheet::PAD * 2.0, actions);
            ui.stackAt("actions", row, Stack::horizontal(), add);
        });
    }

    // the height a card of this width needs, for sizing the area it goes in
    pub fn emptyHeight(&mut self, wide: f32, message: &str, actions: f32) -> f32 {
        let lines: usize = self.broken(message, wide - sheet::PAD * 2.0).len();
        self.cardHeight(lines, actions)
    }

    fn cardHeight(&mut self, lines: usize, actions: f32) -> f32 {
        let written: f32 = if lines == 0 {
            0.0
        } else {
            sheet::GAP + self.cardLine() * lines as f32
        };
        sheet::TOP + sheet::TITLE + written + reserve(actions) + sheet::BOTTOM
    }

    fn cardLine(&mut self) -> f32 {
        let size: f32 = sheet::TEXT.size(&self.theme().fonts);
        self.fonts().lineHeight(sheet::TEXT.face(), size)
    }

    fn cardText(&mut self, rect: Rect, title: &str, lines: &[String]) {
        let (ink, muted): (Color, Color) = (self.color(Slot::Text), self.color(Slot::MutedText));
        let inner: Rect = Rect::new(rect.x + sheet::PAD, rect.y + sheet::TOP, rect.w - sheet::PAD * 2.0, sheet::TITLE);
        self.caption(inner, title, sheet::HEADER, Align::Center, ink);

        let tall: f32 = self.cardLine();
        let size: f32 = sheet::TEXT.size(&self.theme().fonts);
        for (index, line) in lines.iter().enumerate() {
            let wide: f32 = self.measure(sheet::TEXT, line).x;
            let top: f32 = inner.bottom() + sheet::GAP + index as f32 * tall;
            let at: Vec2 = Vec2::new(inner.center().x - wide * 0.5, top);
            self.painter().text(at, sheet::TEXT.face(), size, line, muted);
        }
    }

    // compact text broken into lines so each can be centred
    fn broken(&mut self, text: &str, room: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for paragraph in text.lines() {
            let mut line: String = String::new();
            for word in paragraph.split_whitespace() {
                let longer: String = if line.is_empty() {
                    word.to_string()
                } else {
                    format!("{line} {word}")
                };
                if line.is_empty() || self.measure(sheet::TEXT, &longer).x <= room {
                    line = longer;
                    continue;
                }

                lines.push(std::mem::replace(&mut line, word.to_string()));
            }
            lines.push(line);
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cardsStayBetweenTheirLeastAndMostWidth() {
        assert_eq!(width(400.0), 320.0);
        assert_eq!(width(900.0), sheet::MOST);
        assert_eq!(width(280.0), sheet::LEAST);
    }

    #[test]
    fn onlyActionsReserveRoom() {
        assert_eq!(reserve(0.0), 0.0);
        assert_eq!(reserve(action::HEIGHT), 40.0);
    }
}
