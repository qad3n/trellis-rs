use super::{Look, Tone};
use crate::context::{Id, Ui};
use crate::response::{ItemState, Response, Sense};
use crate::theme::Style;
use trellis_core::Vec2;
use trellis_core::math::Rect;

// one button of a row, an empty label keeps its place and draws nothing
#[derive(Clone, Copy, Debug)]
pub struct Action<'a> {
    pub m_label: &'a str,
    pub m_tone: Tone,
    pub m_enabled: bool,
    pub m_tip: Option<&'a str>,
}

impl<'a> Action<'a> {
    pub const fn new(label: &'a str) -> Self {
        Self { m_label: label, m_tone: Tone::Normal, m_enabled: true, m_tip: None }
    }

    pub const fn withTone(mut self, tone: Tone) -> Self {
        self.m_tone = tone;
        self
    }

    pub const fn withEnabled(mut self, enabled: bool) -> Self {
        self.m_enabled = enabled;
        self
    }

    pub const fn withTip(mut self, tip: &'a str) -> Self {
        self.m_tip = Some(tip);
        self
    }
}

// the cells of a row shared out evenly
fn cells(rect: Rect, count: usize, skin: &Style) -> impl Iterator<Item = Rect> {
    let width: f32 = (rect.w - skin.button.gap * count.saturating_sub(1) as f32) / count.max(1) as f32;
    (0..count).map(move |index| Rect::new(rect.x + index as f32 * (width + skin.button.gap), rect.y, width, rect.h))
}

impl<'f> Ui<'f> {
    // buttons of one width side by side, returns the one clicked
    pub fn buttonRow(&mut self, actions: &[Action<'_>]) -> Option<usize> {
        let skin: Style = self.theme().style;
        let size: Vec2 = Vec2::new(self.available().w, self.theme().sizes.control);
        let row: Rect = if actions.len() > 1 {
            self.place(size)
        } else {
            self.short(|ui| ui.place(size))
        };

        self.trail(skin.button.gap);

        let mut clicked: Option<usize> = None;
        self.together(|ui| {
            for (index, (action, rect)) in actions.iter().zip(cells(row, actions.len(), &skin)).enumerate() {
                if ui.actionAt(rect, action) {
                    clicked = Some(index);
                }
            }
        });
        clicked
    }

    // a square button a field high for the end of a row
    pub fn endButton(&mut self, text: &str) -> Response<'_, 'f> {
        let id: Id = self.makeId(("end", text));
        let side: f32 = self.theme().sizes.entry;
        let rect: Rect = self.place(Vec2::splat(side));
        self.pressAt(id, rect, text)
    }

    pub(crate) fn actionAt(&mut self, rect: Rect, action: &Action<'_>) -> bool {
        if action.m_label.is_empty() {
            return false;
        }

        let id: Id = self.makeId(("button", action.m_label));

        self.enabled(action.m_enabled);

        let response: Response<'_, 'f> = self.pressAt(id, rect, action.m_label);
        let clicked: bool = response.clicked();
        if let Some(tip) = action.m_tip {
            response.tip(tip);
        }
        self.tone(action.m_tone);
        clicked
    }

    // a push button at a rect outside the flow
    pub(crate) fn pressAt(&mut self, id: Id, rect: Rect, text: &str) -> Response<'_, 'f> {
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        self.add(state, Look::Button { text: text.to_string(), icon: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttonsShareTheRowWithGapsBetweenThem() {
        let row: Rect = Rect::new(10.0, 0.0, 316.0, 28.0);
        let three: Vec<Rect> = cells(row, 3, &Style::default()).collect();
        assert_eq!(three[0], Rect::new(10.0, 0.0, 100.0, 28.0));
        assert_eq!(three[2], Rect::new(226.0, 0.0, 100.0, 28.0));
        assert_eq!(cells(row, 1, &Style::default()).next(), Some(row));
        assert_eq!(cells(row, 0, &Style::default()).count(), 0);
    }
}
