use super::keybind::{Pick, Wash, endWidth};
use super::popup::{self, Side};
use super::{Item, Look, check};
use crate::context::{Id, Ui};
use crate::layout::Align;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::shape::Chosen;
use crate::theme::{Control, Paint, Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

const NOTHING: &str = "-";
const BETWEEN: &str = ", ";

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

fn joined<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    if names.is_empty() {
        NOTHING.to_string()
    } else {
        names.join(BETWEEN)
    }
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
        let skin: Style = self.theme().style;
        let row: ItemState = self.openRow("multi", label);
        let width: f32 = endWidth(self.widest(choices.m_options), row.m_rect.w, &skin);
        let (name, rect): (Rect, Rect) = self.endParts(row.m_rect, width, skin.multi.button_gap);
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
        let skin: Style = self.theme().style;
        let id: Id = self.makeId("cycle");
        let rect: Rect = self.placeFit(options);
        let mut state: ItemState = self.opener(id, rect);
        let column: f32 = names.iter().map(|name| self.measure(skin.multi.noted, name).x).fold(0.0, f32::max);
        let side: Side = self.nearSide(rect);
        popup::show(self, id, rect, side, rect.w, |ui| {
            popup::rows(ui, |ui| {
                for (index, (option, at)) in options.iter().zip(states.iter_mut()).enumerate() {
                    let row: ItemState =
                        ui.entryRow(index, option, skin.multi.pad, skin.multi.state + column + skin.multi.pad, 0.0);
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
        });

        let text: String = self.chosenText(rect, options, states.iter().map(|at| *at != 0));
        let open: bool = popup::opened(self, id);
        self.add(state, Look::Dropdown { text, open })
    }

    // a label and a wide button that shows the value a click moves on from
    pub fn cycleRow(&mut self, label: &str, shown: &str) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let row: ItemState = self.openRow("cycle row", label);
        let (name, rect): (Rect, Rect) = skin.rows.split(row.m_rect);
        self.rowLabel(&row, name, label);

        self.enabled(row.m_enabled);

        let state: ItemState = self.interact(row.m_id.with("press"), rect, Sense::click().focusable());
        self.addRow(
            row,
            state,
            Look::Pick(Pick { m_text: shown.to_string(), m_wash: Wash::None, m_brackets: None }),
            label,
        )
    }

    // a dropdown as wide as its longest option, for the controls beside a toggle
    pub fn dropdownFit(&mut self, selected: &mut usize, options: &[&str]) -> Response<'_, 'f> {
        let width: f32 = self.fitWidth(options);
        self.size(crate::layout::Size::Fixed(width)).dropdown(selected, options)
    }

    fn multiAt(&mut self, id: Id, rect: Rect, chosen: &mut [bool], choices: &Choices<'_>) -> (ItemState, Look) {
        let skin: Style = self.theme().style;

        keepOne(chosen, choices.m_pinned);

        let mut state: ItemState = self.opener(id, rect);
        let side: Side = self.nearSide(rect);
        popup::show(self, id, rect, side, rect.w, |ui| {
            popup::rows(ui, |ui| {
                for (index, option) in choices.m_options.iter().enumerate().take(chosen.len()) {
                    let hint: Hint<'_> = choices.hint(index);
                    let column: f32 = ui.measure(skin.multi.noted, hint.m_note).x;
                    let noted: f32 = if hint.m_note.is_empty() {
                        0.0
                    } else {
                        skin.multi.note + column + skin.multi.pad
                    };
                    let row: ItemState =
                        ui.entryRow(index, option, skin.multi.tick + skin.multi.gap * 2.0, noted, skin.multi.spare);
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
        });

        let text: String = self.chosenText(rect, choices.m_options, chosen.iter().copied());
        (state, Look::Dropdown { text, open: popup::opened(self, id) })
    }

    // button text for chosen set
    fn chosenText(&mut self, rect: Rect, options: &[&str], chosen: impl Iterator<Item = bool> + Clone) -> String {
        let skin: Style = self.theme().style;
        if !skin.multi.names {
            return summary(chosen.filter(|on| *on).count(), options.len());
        }

        let names: String = joined(options.iter().zip(chosen).filter(|(_, on)| *on).map(|(name, _)| *name));
        let text: TextStyle = TextStyle::Compact;
        let size: f32 = text.size(&self.theme().fonts);
        let room: f32 = rect.w - skin.dropdown.left - skin.dropdown.right;
        self.fonts().ellipsize(text.face(), size, &names, room).into_owned()
    }

    // the side a list wider than its button lines up with
    fn nearSide(&mut self, rect: Rect) -> Side {
        let room: Rect = self.region().m_rect;
        if rect.x - room.x > room.right() - rect.right() {
            Side::BelowEnd
        } else {
            Side::Below
        }
    }

    // a button that opens and shuts the popup kept under its id
    fn opener(&mut self, id: Id, rect: Rect) -> ItemState {
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        if state.m_clicked {
            popup::toggle(self, id);
        }
        state
    }

    // a popup row that asks for room for its text and what sits on both sides of it
    fn entryRow(&mut self, index: usize, text: &str, before: f32, after: f32, spare: f32) -> ItemState {
        let skin: Style = self.theme().style;
        let width: f32 = before + self.measure(skin.multi.text, text).x + after + spare;
        popup::want(self, width);

        let rect: Rect = self.place(Vec2::new(width, skin.multi.height));
        let id: Id = self.makeId(("entry", index));
        self.interact(id, rect, Sense::click().focusable())
    }

    fn placeFit(&mut self, options: &[&str]) -> Rect {
        let size: Vec2 = Vec2::new(self.fitWidth(options), self.theme().sizes.entry);
        self.place(size)
    }

    // the width of a button beside a toggle
    fn fitWidth(&mut self, options: &[&str]) -> f32 {
        let skin: Style = self.theme().style;
        let room: f32 = self.region().m_rect.w;
        self.widest(options)
            .max(skin.multi.button_least)
            .min((room * skin.multi.button_share).max(skin.multi.button_least))
    }

    fn widest(&mut self, options: &[&str]) -> f32 {
        let skin: Style = self.theme().style;
        let text: f32 = options.iter().map(|option| self.measure(skin.multi.button_text, option).x).fold(0.0, f32::max);
        text + skin.dropdown.mark_width + skin.multi.button_pad
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, entry: &Entry) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let lit: f32 = super::hovered(ui, state);
    let hover: Paint = theme.chrome(Control::Item).paint(lit, false);
    super::body(ui.painter(), &theme, super::menu::light(rect, &skin), &hover);

    let mut left: f32 = rect.x + skin.multi.pad;
    let mut style: TextStyle = skin.multi.text;
    let mut gap: f32 = skin.multi.state;
    let inked: bool = skin.item.chosen == Chosen::Ink;
    if let Some(on) = entry.m_tick.filter(|_| !inked) {
        let top: f32 = rect.y + (rect.h - skin.multi.tick) * 0.5;
        let square: Rect = Rect::new(rect.x + skin.multi.gap, top, skin.multi.tick, skin.multi.tick);
        check::mark(ui, state.m_id.with("tick"), square, on, state.m_hovered && state.m_enabled);

        left = square.right() + skin.multi.gap;
        style = skin.multi.ticked;
        gap = skin.multi.note;
    }

    let (ink, muted): (Color, Color) = (hover.ink(theme.palette.get(Slot::Text)), theme.palette.get(Slot::MutedText));
    let ink: Color = if inked && entry.m_tick == Some(true) {
        theme.palette.get(Slot::Accent)
    } else {
        ink
    };
    if inked && (entry.m_tick == Some(true) || (state.m_hovered && state.m_enabled)) {
        style = TextStyle::CompactStrong;
    }

    let previous: f32 = ui.painter().alpha();
    let share: f32 = if entry.m_dim { skin.multi.dim } else { 1.0 };
    ui.painter().setAlpha(previous * share);

    let mut right: f32 = rect.right();
    if !entry.m_note.is_empty() {
        let note: Rect = Rect::new(right - skin.multi.pad - entry.m_column, rect.y, entry.m_column, rect.h);
        ui.caption(note, &entry.m_note, skin.multi.noted, Align::Start, muted);

        right = note.x - gap;
    }
    ui.caption(Rect::new(left, rect.y, right - left, rect.h), &entry.m_text, style, Align::Start, ink);

    ui.painter().setAlpha(previous);

    super::focusRing(ui, state);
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
    fn theNamesOfWhatIsChosenJoin() {
        assert_eq!(joined([].into_iter()), "-");
        assert_eq!(joined(["Boxes", "Names"].into_iter()), "Boxes, Names");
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
