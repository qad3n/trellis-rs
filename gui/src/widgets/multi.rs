use super::keybind::{Pick, Wash, endWidth};
use super::popup::{self, Side};
use super::rows::LABEL;
use super::{Item, Look, dropdown};
use crate::context::{Id, Ui};
use crate::layout::Align;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Control, Paint, Slot, Theme};
use layout::{button, entry};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod layout {
    use crate::text::TextStyle;

    pub mod button {
        use super::TextStyle;

        pub const TEXT: TextStyle = TextStyle::Compact;
        // text padding at both ends
        pub const PAD: f32 = 30.0;
        pub const LEAST: f32 = 120.0;
        pub const GAP: f32 = 8.0;
        // the most of a row a button beside a toggle takes
        pub const SHARE: f32 = 0.5;
    }

    pub mod entry {
        use super::TextStyle;

        pub const TEXT: TextStyle = TextStyle::Body;
        // beside a box
        pub const TICKED: TextStyle = TextStyle::Compact;
        pub const NOTED: TextStyle = TextStyle::Compact;
        pub const HEIGHT: f32 = 24.0;
        pub const TICK: f32 = 14.0;
        pub const GAP: f32 = 6.0;
        pub const PAD: f32 = 8.0;
        pub const NOTE: f32 = 10.0;
        pub const STATE: f32 = 12.0;
        pub const SPARE: f32 = 10.0;
        pub const DIM: f32 = 0.5;
    }
}

// what one option of a set says beside its name
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hint<'a> {
    pub m_inactive: bool,
    pub m_note: &'a str,
    pub m_tip: &'a str,
}

// the options of a multiple choice and what they say about themselves
#[derive(Clone, Copy, Debug)]
pub struct Choices<'a> {
    pub m_options: &'a [&'a str],
    pub m_hints: &'a [Hint<'a>],
    // one option always stays chosen
    pub m_pinned: bool,
}

impl<'a> Choices<'a> {
    pub const fn new(options: &'a [&'a str]) -> Self { Self { m_options: options, m_hints: &[], m_pinned: false } }

    pub const fn withHints(mut self, hints: &'a [Hint<'a>]) -> Self {
        self.m_hints = hints;
        self
    }

    pub const fn withPinned(mut self) -> Self {
        self.m_pinned = true;
        self
    }

    fn hint(&self, index: usize) -> Hint<'a> { self.m_hints.get(index).copied().unwrap_or_default() }
}

// what a queued popup row of a set paints
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub(crate) m_text: String,
    pub(crate) m_note: String,
    // a box before the text, none for a row that cycles
    pub(crate) m_tick: Option<bool>,
    m_dim: bool,
    // width of the note at the right end
    m_column: f32,
}

fn summary(count: usize, total: usize) -> String {
    match count {
        0 => "None".to_string(),
        count if count == total => "All".to_string(),
        count => format!("{count} selected"),
    }
}

// chooses the first of a pinned set that lost them all
fn keepOne(chosen: &mut [bool], pinned: bool) {
    if !pinned || chosen.contains(&true) {
        return;
    }

    if let Some(first) = chosen.first_mut() {
        *first = true;
    }
}

// flips one option unless it is the last of a pinned set
fn flip(chosen: &mut [bool], index: usize, pinned: bool) -> bool {
    let count: usize = chosen.iter().filter(|on| **on).count();
    let Some(on) = chosen.get_mut(index).filter(|on| !(pinned && **on && count <= 1)) else {
        return false;
    };

    *on = !*on;
    true
}

impl<'f> Ui<'f> {
    // a label and a button that opens a list of boxes
    pub fn multiSelect(&mut self, label: &str, chosen: &mut [bool], choices: &Choices<'_>) -> Response<'_, 'f> {
        let row: ItemState = self.openRow("multi", label);
        let width: f32 = endWidth(self.widest(choices.m_options), row.m_rect.w);
        let rect: Rect = Rect::new(row.m_rect.right() - width, row.m_rect.y, width, row.m_rect.h);
        let name: Rect = Rect::new(row.m_rect.x, row.m_rect.y, rect.x - button::GAP - row.m_rect.x, row.m_rect.h);
        self.rowLabel(&row, name, label);

        self.enabled(row.m_enabled);

        let (state, look): (ItemState, Look) = self.multiAt(row.m_id.with("list"), rect, chosen, choices);
        self.addRow(row, state, look, label)
    }

    // the button alone, for a row that brings its own label
    pub fn multiButton(&mut self, chosen: &mut [bool], choices: &Choices<'_>) -> Response<'_, 'f> {
        let id: Id = self.makeId("multi");
        let rect: Rect = self.placeFit(choices.m_options);
        let (state, look): (ItemState, Look) = self.multiAt(id, rect, chosen, choices);
        self.add(state, look)
    }

    // a button that opens a list where each click moves an option to its next state, zero is neutral
    pub fn cycleButton(&mut self, states: &mut [usize], options: &[&str], names: &[&str]) -> Response<'_, 'f> {
        let id: Id = self.makeId("cycle");
        let rect: Rect = self.placeFit(options);
        let mut state: ItemState = self.opener(id, rect);
        let column: f32 = names.iter().map(|name| self.measure(entry::NOTED, name).x).fold(0.0, f32::max);
        popup::show(self, id, rect, Side::Below, rect.w, |ui| {
            for (index, (option, at)) in options.iter().zip(states.iter_mut()).enumerate() {
                let row: ItemState = ui.entryRow(index, option, entry::PAD, entry::STATE + column + entry::PAD, 0.0);
                if row.m_clicked && !names.is_empty() {
                    *at = (*at + 1) % names.len();
                    state.m_changed = true;
                }

                let look: Entry = Entry {
                    m_text: option.to_string(),
                    m_note: names.get(*at).map_or(String::new(), |name| name.to_string()),
                    m_tick: None,
                    m_dim: *at == 0,
                    m_column: column,
                };
                ui.add(row, Look::Entry(look));
            }
        });

        let count: usize = states.iter().filter(|at| **at != 0).count();
        let open: bool = popup::opened(self, id);
        self.add(state, Look::Dropdown { text: summary(count, states.len()), open })
    }

    // a label and a wide button that shows the value a click moves on from
    pub fn cycleRow(&mut self, label: &str, shown: &str) -> Response<'_, 'f> {
        let row: ItemState = self.openRow("cycle row", label);
        self.rowLabel(&row, Rect::new(row.m_rect.x, row.m_rect.y, LABEL, row.m_rect.h), label);

        self.enabled(row.m_enabled);

        let rect: Rect = Rect::new(row.m_rect.x + LABEL, row.m_rect.y, row.m_rect.w - LABEL, row.m_rect.h);
        let state: ItemState = self.interact(row.m_id.with("press"), rect, Sense::click().focusable());
        self.addRow(row, state, Look::Pick(Pick { m_text: shown.to_string(), m_wash: Wash::None }), label)
    }

    // a dropdown as wide as its longest option, for the controls beside a toggle
    pub fn dropdownFit(&mut self, selected: &mut usize, options: &[&str]) -> Response<'_, 'f> {
        let width: f32 = self.fitWidth(options);
        self.size(crate::layout::Size::Fixed(width)).dropdown(selected, options)
    }

    fn multiAt(&mut self, id: Id, rect: Rect, chosen: &mut [bool], choices: &Choices<'_>) -> (ItemState, Look) {
        keepOne(chosen, choices.m_pinned);

        let mut state: ItemState = self.opener(id, rect);
        popup::show(self, id, rect, Side::Below, rect.w, |ui| {
            for (index, option) in choices.m_options.iter().enumerate().take(chosen.len()) {
                let hint: Hint<'_> = choices.hint(index);
                let column: f32 = ui.measure(entry::NOTED, hint.m_note).x;
                let noted: f32 = if hint.m_note.is_empty() {
                    0.0
                } else {
                    entry::NOTE + column + entry::PAD
                };
                let row: ItemState = ui.entryRow(index, option, entry::TICK + entry::GAP * 2.0, noted, entry::SPARE);
                if row.m_clicked {
                    state.m_changed |= flip(chosen, index, choices.m_pinned);
                }

                let look: Entry = Entry {
                    m_text: option.to_string(),
                    m_note: hint.m_note.to_string(),
                    m_tick: Some(chosen[index]),
                    m_dim: hint.m_inactive,
                    m_column: column,
                };
                let response: Response<'_, '_> = ui.add(row, Look::Entry(look));
                if !hint.m_tip.is_empty() {
                    response.tip(hint.m_tip);
                }
            }
        });

        let count: usize = chosen.iter().filter(|on| **on).count();
        let look: Look =
            Look::Dropdown { text: summary(count, choices.m_options.len()), open: popup::opened(self, id) };
        (state, look)
    }

    // a button that opens and shuts the popup kept under its id
    fn opener(&mut self, id: Id, rect: Rect) -> ItemState {
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        if state.m_clicked {
            let open: bool = popup::opened(self, id);
            popup::set(self, id, !open);
        }
        state
    }

    // a popup row that asks for room for its text and what sits on both sides of it
    fn entryRow(&mut self, index: usize, text: &str, before: f32, after: f32, spare: f32) -> ItemState {
        let width: f32 = before + self.measure(entry::TEXT, text).x + after + spare;
        popup::want(self, width);

        let rect: Rect = self.place(Vec2::new(width, entry::HEIGHT));
        let id: Id = self.makeId(("entry", index));
        self.interact(id, rect, Sense::click())
    }

    fn placeFit(&mut self, options: &[&str]) -> Rect {
        let size: Vec2 = Vec2::new(self.fitWidth(options), self.theme().sizes.entry);
        self.place(size)
    }

    // the width of a button beside a toggle
    fn fitWidth(&mut self, options: &[&str]) -> f32 {
        let room: f32 = self.region().m_rect.w;
        self.widest(options).max(button::LEAST).min((room * button::SHARE).max(button::LEAST))
    }

    fn widest(&mut self, options: &[&str]) -> f32 {
        let caret: f32 = self.measure(button::TEXT, dropdown::CARET).x;
        let text: f32 = options.iter().map(|option| self.measure(button::TEXT, option).x).fold(0.0, f32::max);
        text + caret + button::PAD
    }
}

// a check box of any size
pub(crate) fn tick(ui: &mut Ui<'_>, id: Id, square: Rect, on: bool, over: bool) {
    let theme: Theme = *ui.theme();
    let lit: f32 = ui.light(id.with(super::lights::ON), on);
    let hover: f32 = ui.light(id.with(super::lights::HOVER), over);
    let off: Paint = theme.chrome(Control::CheckOff).paint(hover, false);
    let body: Paint = off.lerp(theme.chrome(Control::CheckOn).paint(hover, false), lit);
    super::frame(ui.painter(), &theme, square, body.m_fill, body.m_border);
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, entry: &Entry) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let lit: f32 = super::hovered(ui, state);
    let hover: Paint = theme.chrome(Control::Item).paint(lit, false);
    super::frame(ui.painter(), &theme, rect, hover.m_fill, hover.m_border);

    let mut left: f32 = rect.x + entry::PAD;
    let mut style: TextStyle = entry::TEXT;
    let mut gap: f32 = entry::STATE;
    if let Some(on) = entry.m_tick {
        let top: f32 = rect.y + (rect.h - entry::TICK) * 0.5;
        let square: Rect = Rect::new(rect.x + entry::GAP, top, entry::TICK, entry::TICK);
        tick(ui, state.m_id.with("tick"), square, on, state.m_hovered && state.m_enabled);

        left = square.right() + entry::GAP;
        style = entry::TICKED;
        gap = entry::NOTE;
    }

    let (ink, muted): (Color, Color) = (theme.palette.get(Slot::Text), theme.palette.get(Slot::MutedText));
    let previous: f32 = ui.painter().alpha();
    let share: f32 = if entry.m_dim { entry::DIM } else { 1.0 };
    ui.painter().setAlpha(previous * share);

    let mut right: f32 = rect.right();
    if !entry.m_note.is_empty() {
        let note: Rect = Rect::new(right - entry::PAD - entry.m_column, rect.y, entry.m_column, rect.h);
        ui.caption(note, &entry.m_note, entry::NOTED, Align::Start, muted);

        right = note.x - gap;
    }
    ui.caption(Rect::new(left, rect.y, right - left, rect.h), &entry.m_text, style, Align::Start, ink);

    ui.painter().setAlpha(previous);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theSummaryCountsWhatIsChosen() {
        assert_eq!(summary(0, 3), "None");
        assert_eq!(summary(2, 3), "2 selected");
        assert_eq!(summary(3, 3), "All");
        assert_eq!(summary(0, 0), "None");
    }

    #[test]
    fn aPinnedSetNeverEmpties() {
        let mut chosen: [bool; 2] = [false, false];
        keepOne(&mut chosen, true);

        assert_eq!(chosen, [true, false]);

        assert!(!flip(&mut chosen, 0, true));
        assert!(flip(&mut chosen, 1, true) && flip(&mut chosen, 0, true));

        assert_eq!(chosen, [false, true]);
    }

    #[test]
    fn aFreeSetMayEmpty() {
        let mut chosen: [bool; 1] = [true];
        assert!(flip(&mut chosen, 0, false));

        keepOne(&mut chosen, false);

        assert_eq!(chosen, [false]);

        assert!(!flip(&mut chosen, 4, false));
    }
}
