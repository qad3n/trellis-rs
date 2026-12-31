use super::Look;
use super::button::buttonWidth;
use super::image::Fit;
use super::selection::Selection;
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::host::{Modifiers, PointerButton};
use crate::input::{Key, Shortcut};
use crate::layout::{Size, Stack};
use crate::paint::{Mark, Painter};
use crate::pictures::Picture;
use crate::response::{ItemState, Response, Sense};
use crate::text::Face;
use crate::theme::style::ListStyle;
use crate::theme::{Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// rows page up and page down move by
const PAGE: isize = 10;
// seconds between typed letters before type to find starts over
const FIND_SECONDS: f64 = 1.0;

mod layout {
    // search share of field width beside row bar
    pub const SEARCH: f32 = 0.5;
}

// what the row bar, the delete key or a context menu asked the owner of a list to do
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowAction {
    Add,
    Copy(Vec<usize>),
    Rename(usize),
    Remove(Vec<usize>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Add,
    Copy,
    Rename,
    Remove,
}

// one action every list offers in the same place
struct ActionRow {
    m_act: Act,
    m_label: &'static str,
    m_tip: &'static str,
    m_keys: &'static str,
    m_shortcut: Shortcut,
    m_selected: bool,
}

const MORE: &str = "More";

const ACTIONS: [ActionRow; 4] = [
    ActionRow {
        m_act: Act::Add,
        m_label: "Add",
        m_tip: "Add a new row with default values",
        m_keys: "Insert",
        m_shortcut: Shortcut::plain(Key::Insert),
        m_selected: false,
    },
    ActionRow {
        m_act: Act::Copy,
        m_label: "Copy",
        m_tip: "Make a copy of the selected rows",
        m_keys: "Ctrl+D",
        m_shortcut: Shortcut::command(Key::Char('d')),
        m_selected: true,
    },
    ActionRow {
        m_act: Act::Rename,
        m_label: "Rename",
        m_tip: "Give the selected row a new name, uses follow it",
        m_keys: "F2",
        m_shortcut: Shortcut::plain(Key::Function(2)),
        m_selected: true,
    },
    ActionRow {
        m_act: Act::Remove,
        m_label: "Remove",
        m_tip: "Remove the selected rows, you can undo it",
        m_keys: "Delete",
        m_shortcut: Shortcut::plain(Key::Delete),
        m_selected: true,
    },
];

// what a row shows beside its label: a dot for unsaved edits and one for faults
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub m_dirty: bool,
    pub m_fault: bool,
}

// selection, find and pending actions of one list, owned by the screen that shows it
#[derive(Clone, Debug, Default)]
pub struct List {
    pub m_selection: Selection,
    pub m_multi: bool,
    pub m_bar: bool,
    m_headed: bool,
    // shares top edge with search field
    m_joined: bool,
    m_actions: Vec<RowAction>,
    m_find: String,
    m_found: f64,
    m_reveal: Option<usize>,
    m_context: Option<usize>,
    m_activated: Option<usize>,
}

impl List {
    pub fn new() -> Self { Self::default() }

    // ctrl and shift clicks pick many rows
    pub fn withMulti(mut self) -> Self {
        self.m_multi = true;
        self
    }

    // the add, copy, rename and remove bar above the rows and their keys
    pub fn withBar(mut self) -> Self {
        self.m_bar = true;
        self
    }

    // actions asked for since the last call
    pub fn actions(&mut self) -> Vec<RowAction> { std::mem::take(&mut self.m_actions) }

    // the row last right clicked, for a context menu
    pub fn context(&self) -> Option<usize> { self.m_context }

    // a row double clicked or entered since the last call
    pub fn activated(&mut self) -> Option<usize> { self.m_activated.take() }

    // scrolls the row into view next frame
    pub fn reveal(&mut self, row: usize) { self.m_reveal = Some(row); }

    // selects and reveals the row the owner shows, call each frame before the list draws
    pub fn follow(&mut self, row: Option<usize>) {
        if self.m_selection.cursor().or(self.m_selection.first()) == row {
            return;
        }

        self.m_selection.clear();
        if let Some(row) = row {
            self.m_selection.select(row);

            self.reveal(row);
        }
    }

    fn act(&mut self, act: Act) {
        let rows: Vec<usize> = self.m_selection.rows().collect();
        let action: Option<RowAction> = match act {
            Act::Add => Some(RowAction::Add),
            Act::Copy => (!rows.is_empty()).then_some(RowAction::Copy(rows)),
            Act::Rename => self.m_selection.cursor().or(self.m_selection.first()).map(RowAction::Rename),
            Act::Remove => (!rows.is_empty()).then_some(RowAction::Remove(rows)),
        };
        self.m_actions.extend(action);
    }
}

// the first row from start on, wrapping, whose label starts with the prefix ignoring case
fn findRow(count: usize, label: impl Fn(usize) -> String, start: usize, prefix: &str) -> Option<usize> {
    let prefix: String = prefix.to_lowercase();
    (0..count).map(|step| (start + step) % count).find(|row| label(*row).to_lowercase().starts_with(&prefix))
}

// box behind the rows of a list held open while they draw
#[derive(Debug)]
#[must_use]
pub(crate) struct OpenWell {
    m_mark: Mark,
    m_ground: Option<Color>,
    // no top edge
    m_joined: bool,
}

impl OpenWell {
    fn joined(mut self, joined: bool) -> Self {
        self.m_joined = joined;
        self
    }
}

impl Ui<'_> {
    pub(crate) fn beginWell(&mut self) -> OpenWell {
        let theme: Theme = *self.theme();
        let fill: Option<Color> = theme.style.list.fill.map(|tint| tint.color(&theme.palette));
        let mark: Mark = self.painter().reserve();
        let ground: Option<Color> = fill.or(self.m_gui.m_ground);
        OpenWell { m_mark: mark, m_ground: self.ground(ground), m_joined: false }
    }

    // edge goes over the rows
    pub(crate) fn endWell(&mut self, open: OpenWell, rect: Rect) {
        self.flushItem();

        self.ground(open.m_ground);

        let theme: Theme = *self.theme();
        let look: ListStyle = theme.style.list;
        let painter: &mut Painter = self.painter();
        if let Some(fill) = look.fill {
            painter.fillMark(open.m_mark, |painter| painter.rect(rect, fill.color(&theme.palette)));
        }

        if let Some(edge) = look.edge {
            painter.border(rect, theme.sizes.border, edge.color(&theme.palette));
        }

        if let Some(fill) = look.fill.filter(|_| open.m_joined) {
            let top: Rect = painter.metrics(rect, theme.sizes.border).inner();
            let line: f32 = painter.whole(theme.sizes.border);
            painter.rect(Rect::new(top.x, rect.y, top.w, line), fill.color(&theme.palette));
        }
    }
}

impl<'f> Ui<'f> {
    // the box a list stands in for rows a caller draws, a plain group where the style has none
    pub fn listBox<R>(&mut self, add: impl FnOnce(&mut Self) -> R) -> R {
        let theme: Theme = *self.theme();
        if theme.style.list.fill.is_none() {
            return self.group(add);
        }

        let room: Rect = self.available();
        let rect: Rect = self.place(room.size());
        let well: OpenWell = self.beginWell();
        let (result, _): (R, Vec2) = self.stackAt("list box", rect.inset(theme.sizes.border), Stack::vertical(), add);

        self.endWell(well, rect);
        result
    }

    // a virtual list of text rows with selection, keyboard moves, type to find and an optional row bar
    pub fn list(&mut self, list: &mut List, count: usize, label: impl Fn(usize) -> String) -> Response<'_, 'f> {
        self.listMarked(list, count, label, |_| Marks::default())
    }

    // the same with an unsaved dot and a fault dot on the rows that have them
    pub fn listMarked(
        &mut self,
        list: &mut List,
        count: usize,
        label: impl Fn(usize) -> String,
        marks: impl Fn(usize) -> Marks,
    ) -> Response<'_, 'f> {
        self.listDecorated(list, count, label, |index| Decor { m_marks: marks(index), ..Decor::default() })
    }

    // the same with a picture at the start of each row that has one, such as an item's icon
    pub fn listPictured(
        &mut self,
        list: &mut List,
        count: usize,
        label: impl Fn(usize) -> String,
        marks: impl Fn(usize) -> Marks,
        icon: impl Fn(usize) -> Option<Picture>,
    ) -> Response<'_, 'f> {
        self.listDecorated(list, count, label, |index| Decor {
            m_marks: marks(index),
            m_icon: icon(index),
            ..Decor::default()
        })
    }

    // the same with each row set in by its depth under the rows it hangs from, and dimmed rows muted
    pub fn listNested(
        &mut self,
        list: &mut List,
        count: usize,
        label: impl Fn(usize) -> String,
        depth: impl Fn(usize) -> u32,
        dim: impl Fn(usize) -> bool,
    ) -> Response<'_, 'f> {
        self.listDecorated(list, count, label, |index| Decor {
            m_depth: depth(index),
            m_dim: dim(index),
            ..Decor::default()
        })
    }

    // the list with rows dimmed or tagged with a badge and tooltip as the decor asks
    pub(crate) fn listDecorated(
        &mut self,
        list: &mut List,
        count: usize,
        label: impl Fn(usize) -> String,
        decorate: impl Fn(usize) -> Decor,
    ) -> Response<'_, 'f> {
        let id: Id = self.makeId("list");
        let theme: Theme = *self.theme();
        let before: Selection = list.m_selection.clone();

        list.m_selection.limit(count);

        let focused: bool = self.focused() == Some(id);
        if focused {
            self.listKeys(list, count, &label);
        }

        let headed: bool = std::mem::take(&mut list.m_headed);
        if list.m_bar && !headed {
            let size: Size = std::mem::take(&mut self.region().m_next);

            self.rowBar(list);

            self.size(size);
        }

        let row: f32 = self.pitch(theme.style.list.row.unwrap_or(theme.sizes.row));
        let reveal: Option<usize> = list.m_reveal.take();
        let mods: Modifiers = self.events().mods();
        let secondary: bool = self.events().button(PointerButton::Secondary).m_pressed;
        let joined: bool = std::mem::take(&mut list.m_joined);
        let well: OpenWell = self.beginWell().joined(joined);
        let view: ItemState = self.short(|ui| {
            ui.rows(
                count,
                row,
                reveal,
                |index| Id::new(label(index)),
                |ui, index| {
                    let width: f32 = ui.available().w;
                    let rect: Rect = ui.place(Vec2::new(width, row));
                    let rowId: Id = ui.makeId("row");
                    let state: ItemState = ui.interact(rowId, rect, Sense::click());
                    if state.m_clicked {
                        list.m_selection.click(index, mods, list.m_multi);

                        ui.m_gui.m_focus.set(Some(id), false);
                    }

                    if state.m_doubleClicked {
                        list.m_activated = Some(index);
                    }

                    if state.m_hovered && secondary {
                        if !list.m_selection.contains(index) {
                            list.m_selection.select(index);
                        }
                        list.m_context = Some(index);

                        ui.m_gui.m_focus.set(Some(id), false);
                    }

                    let selected: bool = list.m_selection.contains(index);
                    let cursor: bool = focused && list.m_selection.cursor() == Some(index);
                    let text: String = label(index);
                    let decor: Decor = decorate(index);
                    let tip: Option<&str> = decor.m_tag.as_ref().map(|tag| tag.m_tip.as_str());
                    ui.note(&state, Role::Row, &text, selected, tip);

                    let marked: f32 = marksWidth(&theme, decor.m_marks);
                    let left: Rect = Rect::new(state.m_rect.x, state.m_rect.y, state.m_rect.w - marked, state.m_rect.h);
                    let tagged: f32 = decor.m_tag.as_ref().map_or(0.0, |tag| tagWidth(ui, &tag.m_label));
                    let row: Rect = Rect::new(left.x, left.y, left.w - tagged, left.h);
                    let indent: f32 = decor.m_depth as f32 * theme.spacing.lg;
                    let lead: f32 = indent + if decor.m_icon.is_some() { row.h } else { 0.0 };

                    // the fill spans the whole row so marks and tags paint over it
                    paintRow(ui, &state, &text, selected, cursor, decor.m_dim, (lead, marked + tagged));
                    if decor.m_depth > 0 {
                        let below = |level: u32| continues(count, index, level, |row| decorate(row).m_depth);
                        paintBranches(ui, row, decor.m_depth, below);
                    }
                    if let Some(icon) = &decor.m_icon {
                        paintIcon(ui, Rect::new(row.x + indent, row.y, row.w - indent, row.h), icon);
                    }
                    paintMarks(ui, state.m_rect, decor.m_marks);
                    if let Some(tag) = &decor.m_tag {
                        paintTag(ui, left, &tag.m_label);
                    }

                    if let Some(tag) = &decor.m_tag {
                        ui.offerTip(&state, &tag.m_tip);
                    }
                },
            )
            .state()
        });

        self.endWell(well, view.m_rect);

        let mut state: ItemState = self.interact(id, view.m_rect, Sense::hover().focusable());
        state.m_changed = list.m_selection != before;
        if list.m_selection.cursor().is_none() {
            super::focusRing(self, &state);
        }
        self.add(state, Look::None)
    }

    // the add, copy, rename and remove items for a list's context menu
    pub fn rowActions(&mut self, list: &mut List) { self.actionItems(list, &ACTIONS); }

    fn actionItems(&mut self, list: &mut List, actions: &[ActionRow]) {
        let selected: bool = !list.m_selection.empty();
        for action in actions {
            let usable: bool = selected || !action.m_selected;
            if self.enabled(usable).menuItem(action.m_label, action.m_keys).tip(action.m_tip).clicked() {
                list.act(action.m_act);
            }
        }
    }

    // a search field and the row bar on one line above a list, the list then skips its own bar, a column with no
    // room for both keeps the search alone and the bar stays above the rows
    pub fn listSearch(&mut self, list: &mut List, search: &mut String, hint: &str, tip: &str) {
        let least: f32 = self.theme().sizes.field * layout::SEARCH;
        let room: f32 = self.available().w - least;
        let joined: bool = list.m_bar && self.barWidth(1) + self.moreWidth() <= room;
        if !joined {
            self.input(search, hint).tip(tip);

            if self.theme().style.list.joined && !list.m_bar {
                // both boxes share one edge
                let lap: f32 = self.region().gap() + self.theme().sizes.border;
                self.region().advance(-lap);

                list.m_joined = true;
            }
            return;
        }

        self.row(|ui| {
            ui.fill().input(search, hint).tip(tip);
            ui.barButtons(list, room);
        });
        list.m_headed = true;
    }

    fn rowBar(&mut self, list: &mut List) {
        let room: f32 = self.available().w;
        self.row(|ui| ui.barButtons(list, room));
    }

    // the row bar buttons, less room than all four need keeps Add and folds the rest into a menu
    fn barButtons(&mut self, list: &mut List, room: f32) {
        let selected: bool = !list.m_selection.empty();
        let shown: usize = if self.barWidth(ACTIONS.len()) <= room {
            ACTIONS.len()
        } else {
            1
        };
        for action in &ACTIONS[..shown] {
            let usable: bool = selected || !action.m_selected;
            let tip: String = format!("{} ({})", action.m_tip, action.m_keys);
            if self.enabled(usable).button(action.m_label).tip(&tip).clicked() {
                list.act(action.m_act);
            }
        }

        if shown < ACTIONS.len() {
            self.moreActions(list, &ACTIONS[shown..]);
        }
    }

    // the width of the first buttons of the row bar with the gaps between them
    fn barWidth(&mut self, count: usize) -> f32 {
        let gaps: f32 = self.theme().spacing.sm * count.saturating_sub(1) as f32;
        let buttons: f32 = ACTIONS[..count].iter().map(|action| buttonWidth(self, action.m_label, false)).sum();
        buttons + gaps
    }

    // the width of the More button and the gap before it
    fn moreWidth(&mut self) -> f32 { buttonWidth(self, MORE, false) + self.theme().spacing.sm }

    // the folded row actions behind one button
    fn moreActions(&mut self, list: &mut List, actions: &[ActionRow]) {
        self.menuButton(MORE, "Copy, rename or remove the selected rows", |ui| ui.actionItems(list, actions));
    }

    fn listKeys(&mut self, list: &mut List, count: usize, label: &impl Fn(usize) -> String) {
        let moves: [(Key, isize); 6] = [
            (Key::Up, -1),
            (Key::Down, 1),
            (Key::PageUp, -PAGE),
            (Key::PageDown, PAGE),
            (Key::Home, -(count as isize)),
            (Key::End, count as isize),
        ];
        for (key, delta) in moves {
            for extend in [false, true] {
                let mods: Modifiers = if extend {
                    Modifiers::SHIFT
                } else {
                    Modifiers::NONE
                };
                while self.m_gui.m_input.take(Shortcut::new(key, mods)) {
                    list.m_selection.step(delta, count, extend, list.m_multi);

                    list.m_reveal = list.m_selection.cursor();
                }
            }
        }

        let all: bool = self.m_gui.m_input.take(Shortcut::command(Key::Char('a')));
        if all && list.m_multi {
            list.m_selection.selectAll(count);
        }

        if self.m_gui.m_input.take(Shortcut::plain(Key::Enter)) {
            list.m_activated = list.m_selection.cursor();
        }

        let keyed: bool = list.m_bar;
        for action in ACTIONS.iter().filter(|_| keyed) {
            if self.m_gui.m_input.take(action.m_shortcut) {
                list.act(action.m_act);
            }
        }

        let typed: String = self.m_gui.m_input.takeText();
        if typed.is_empty() || count == 0 {
            return;
        }

        let now: f64 = self.time();
        if now - list.m_found > FIND_SECONDS {
            list.m_find.clear();
        }
        list.m_find.push_str(&typed);

        list.m_found = now;

        let cursor: usize = list.m_selection.cursor().unwrap_or(0);
        let fresh: bool = list.m_find.chars().count() == 1;
        let start: usize = if fresh { cursor + 1 } else { cursor };
        if let Some(found) = findRow(count, label, start % count, &list.m_find) {
            list.m_selection.select(found);

            list.m_reveal = Some(found);
        }
    }
}

// a short label a row shows at its right end with a tooltip, such as a file picker's Project badge
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileTag {
    pub m_label: String,
    pub m_tip: String,
}

// how one row looks besides its label
#[derive(Clone, Debug, Default)]
pub(crate) struct Decor {
    pub(crate) m_marks: Marks,
    // muted text for a row that can not be picked
    pub(crate) m_dim: bool,
    pub(crate) m_tag: Option<FileTag>,
    // drawn at the start of the row, the label moves right of it
    pub(crate) m_icon: Option<Picture>,
    // how many steps the label sits in from the left, for rows that hang under other rows
    pub(crate) m_depth: u32,
}

// one list row with its selection and hover fill and the label cut to fit, set in by the lead on the left and the
// trail on the right
fn textRoom(theme: &Theme, rect: Rect) -> Rect {
    let right: f32 = theme.spacing.sm;
    let left: f32 = theme.style.list.left.unwrap_or(right);
    Rect::new(rect.x + left, rect.y, (rect.w - left - right).max(0.0), rect.h)
}

pub(crate) fn paintRow(
    ui: &mut Ui<'_>,
    state: &ItemState,
    text: &str,
    selected: bool,
    cursor: bool,
    dim: bool,
    (lead, trail): (f32, f32),
) {
    let theme: Theme = *ui.theme();
    let rect: Rect = state.m_rect;
    let padded: Rect = textRoom(&theme, rect);
    let inner: Rect = Rect::new(padded.x + lead, padded.y, (padded.w - lead - trail).max(0.0), padded.h);
    let size: f32 = theme.fonts.compact;
    let face: Face = if selected { Face::Bold } else { Face::Sans };
    let shown: String = ui.fonts().ellipsize(face, size, text, inner.w).into_owned();
    let height: f32 = ui.fonts().lineHeight(face, size);
    let lights: (f32, f32) = ui.rowLights(state, selected);
    let ring: f32 = ui.light(state.m_id.with(super::lights::FOCUS), cursor);
    let accent: Color = theme.palette.get(Slot::Accent);
    let ink: Color = if dim {
        theme.palette.get(Slot::MutedText)
    } else {
        theme.palette.get(Slot::Text).lerp(accent, lights.1)
    };

    let painter: &mut Painter = ui.painter();
    super::rowBack(painter, &theme, rect, lights);

    // flat plate already marks the picked row
    let marked: bool = selected && theme.style.item.plate.is_some();
    if ring > 0.0 && !marked {
        painter.border(rect, theme.sizes.border, accent.withAlpha(accent.m_a * ring));
    }
    painter.text(Vec2::new(inner.x, rect.center().y - height * 0.5), face, size, &shown, ink);
}

// the guide lines that tie a nested row to the row it hangs from, one column per depth step
fn paintBranches(ui: &mut Ui<'_>, row: Rect, depth: u32, below: impl Fn(u32) -> bool) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let step: f32 = theme.spacing.lg;
    let padded: Rect = textRoom(&theme, row);
    let thickness: f32 = theme.sizes.border;
    let color: Color = theme.palette.get(Slot::Border);
    let middle: f32 = row.y + row.h * 0.5;
    let painter: &mut Painter = ui.painter();
    for level in 0..depth {
        // the column sits under the first letters of the parent label
        let x: f32 = padded.x + level as f32 * step + step * skin.list.branch;
        let own: bool = level + 1 == depth;
        let through: bool = below(level);
        if !own {
            if through {
                painter.vline(x, row.y, row.bottom(), thickness, color);
            }
            continue;
        }

        // both strokes reach half a stroke past the joint so their snapped bands overlap into a square corner
        let half: f32 = thickness * 0.5;
        let bottom: f32 = if through { row.bottom() } else { middle + half };
        painter.vline(x, row.y, bottom, thickness, color);

        let gap: f32 = theme.spacing.xs;
        painter.hline(x - half, padded.x + depth as f32 * step - gap, middle, thickness, color);
    }
}

// whether the column for children of a row at this level runs on past the row at index
fn continues(count: usize, index: usize, level: u32, depth: impl Fn(usize) -> u32) -> bool {
    for row in index + 1..count {
        let next: u32 = depth(row);
        if next <= level + 1 {
            return next == level + 1;
        }
    }
    false
}

fn paintIcon(ui: &mut Ui<'_>, row: Rect, icon: &Picture) {
    let Some(sprite) = ui.picture(icon) else {
        return;
    };

    let inset: f32 = ui.theme().spacing.xs;
    let square: Rect = Rect::new(row.x + inset, row.y + inset, row.h - inset * 2.0, row.h - inset * 2.0);
    let placed: Rect = super::image::fitRect(sprite.m_size, square, Fit::Pixel);
    let painter: &mut Painter = ui.painter();
    painter.pushClip(square);
    painter.sprite(sprite, placed, Color::WHITE);
    painter.popClip();
}

// the size of a tag's label and of the chip around it
fn tagSize(ui: &mut Ui<'_>, label: &str) -> (Vec2, Vec2) {
    let theme: Theme = *ui.theme();
    let text: Vec2 = ui.fonts().measure(Face::Sans, theme.fonts.small, label);
    let chip: Vec2 = Vec2::new(text.x + theme.spacing.sm * 2.0, text.y + theme.spacing.xs * 2.0);
    (text, chip)
}

// the width a tag takes at the right end of a row
fn tagWidth(ui: &mut Ui<'_>, label: &str) -> f32 {
    let (_, chip): (Vec2, Vec2) = tagSize(ui, label);
    chip.x + ui.theme().spacing.sm * 2.0
}

// a chip at the right end of a row
fn paintTag(ui: &mut Ui<'_>, rect: Rect, label: &str) {
    let theme: Theme = *ui.theme();
    let size: f32 = theme.fonts.small;
    let (text, chip): (Vec2, Vec2) = tagSize(ui, label);
    let pad: f32 = theme.spacing.sm;
    let at: Vec2 = Vec2::new(rect.right() - pad - chip.x, rect.center().y - chip.y * 0.5);
    let area: Rect = Rect::fromPosSize(at, chip);
    let painter: &mut Painter = ui.painter();
    painter.rect(area, theme.palette.get(Slot::Container));
    painter.border(area, theme.sizes.border, theme.palette.get(Slot::Border));
    painter.text(area.center() - text * 0.5, Face::Sans, size, label, theme.palette.get(Slot::Text));
}

// the width the dots take at the right end of a row
fn marksWidth(theme: &Theme, marks: Marks) -> f32 {
    let count: usize = usize::from(marks.m_fault) + usize::from(marks.m_dirty);
    count as f32 * theme.spacing.md
}

// the unsaved and fault dots at the right end of a row, the fault outermost
fn paintMarks(ui: &mut Ui<'_>, rect: Rect, marks: Marks) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let radius: f32 = theme.spacing.xs * skin.list.dot;
    let step: f32 = theme.spacing.md;
    let y: f32 = rect.center().y;
    let shown: [(bool, Slot); 2] = [(marks.m_fault, Slot::Danger), (marks.m_dirty, Slot::Warning)];
    let mut x: f32 = rect.right() - step;
    let painter: &mut Painter = ui.painter();
    for (on, slot) in shown {
        if !on {
            continue;
        }

        painter.disc(Vec2::new(x, y), radius, theme.palette.get(slot));

        x -= step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 4] = ["Apple", "banana", "Avocado", "Cherry"];

    fn name(row: usize) -> String { NAMES[row].to_string() }

    #[test]
    fn typeToFindWrapsFromTheStartAndIgnoresCase() {
        assert_eq!(findRow(NAMES.len(), name, 0, "a"), Some(0));
        assert_eq!(findRow(NAMES.len(), name, 1, "a"), Some(2));
        assert_eq!(findRow(NAMES.len(), name, 3, "a"), Some(0));
        assert_eq!(findRow(NAMES.len(), name, 0, "BAN"), Some(1));
        assert_eq!(findRow(NAMES.len(), name, 0, "z"), None);
    }

    #[test]
    fn actionsUseTheSelection() {
        let mut list: List = List::new().withMulti();
        list.act(Act::Remove);

        assert!(list.actions().is_empty());

        list.m_selection.click(1, Modifiers::NONE, true);
        list.m_selection.click(3, Modifiers::SHIFT, true);

        list.act(Act::Copy);
        list.act(Act::Rename);
        list.act(Act::Add);

        let wanted: Vec<RowAction> = vec![RowAction::Copy(vec![1, 2, 3]), RowAction::Rename(3), RowAction::Add];
        assert_eq!(list.actions(), wanted);
    }
}
