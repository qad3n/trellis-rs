use super::Look;
use super::glyph::{self, Facing};
use super::list::OpenWell;
use super::selection::Selection;
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::host::{Cursor, Modifiers, PointerButton};
use crate::input::{Key, Shortcut};
use crate::layout::Size;
use crate::paint::{Mark, Painter};
use crate::response::{ItemState, Response, Sense};
use crate::text::Face;
use crate::theme::style::TableStyle;
use crate::theme::{Slot, Style, Theme};
use std::cmp::Ordering;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// one table column, its width changes when the user drags the header edge
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub m_title: String,
    pub m_tip: String,
    pub m_width: f32,
    pub m_sortable: bool,
    // a double click opens an editor
    pub m_editable: bool,
}

impl Column {
    pub fn new(title: &str, tip: &str, width: f32) -> Self {
        Self { m_title: title.to_string(), m_tip: tip.to_string(), m_width: width, m_sortable: true, m_editable: true }
    }

    // a column that only shows its values
    pub fn withoutEditor(mut self) -> Self {
        self.m_editable = false;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    pub m_column: usize,
    pub m_ascending: bool,
}

impl Sort {
    // a click on a header sorts a new column ascending and flips the current one
    pub fn next(current: Option<Self>, column: usize) -> Self {
        match current {
            Some(sort) if sort.m_column == column => Self { m_column: column, m_ascending: !sort.m_ascending },
            _ => Self { m_column: column, m_ascending: true },
        }
    }
}

// what a cell call draws, editing is set after a double click until the call returns true,
// fresh marks the first frame of an edit so the cell can focus its editor
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub m_row: usize,
    pub m_column: usize,
    pub m_editing: bool,
    pub m_fresh: bool,
}

// text of the cell being edited, written back once it is done
#[derive(Clone, Debug, Default)]
struct Draft(String);

// column widths when a header edge was grabbed and where
#[derive(Clone, Debug, Default)]
struct Grip {
    m_widths: Vec<f32>,
    m_from: f32,
}

// columns, sort, selection and the cell being edited of one table, owned by its screen
#[derive(Clone, Debug, Default)]
pub struct Table {
    pub m_columns: Vec<Column>,
    pub m_sort: Option<Sort>,
    pub m_selection: Selection,
    pub m_multi: bool,
    m_editing: Option<(usize, usize)>,
    m_fresh: bool,
}

impl Table {
    pub fn new(columns: Vec<Column>) -> Self { Self { m_columns: columns, ..Self::default() } }

    pub fn editing(&self) -> Option<(usize, usize)> { self.m_editing }

    // row indices in display order for the current sort, compare gets the column and two rows
    pub fn order(&self, count: usize, compare: impl FnMut(usize, usize, usize) -> Ordering) -> Vec<usize> {
        order(count, self.m_sort, compare)
    }
}

// a stable sort of row indices by one column, ties keep their data order
fn order(count: usize, sort: Option<Sort>, mut compare: impl FnMut(usize, usize, usize) -> Ordering) -> Vec<usize> {
    let mut rows: Vec<usize> = (0..count).collect();
    if let Some(sort) = sort {
        rows.sort_by(|left, right| {
            let ordering: Ordering = compare(sort.m_column, *left, *right);
            if sort.m_ascending {
                ordering
            } else {
                ordering.reverse()
            }
        });
    }
    rows
}

// widths that fit the room, the last columns give way first and none goes under the least
fn fitted(widths: &mut [f32], room: f32, least: f32) {
    let mut over: f32 = widths.iter().sum::<f32>() - room;
    for width in widths.iter_mut().rev() {
        let given: f32 = over.clamp(0.0, (*width - least).max(0.0));
        *width -= given;
        over -= given;
    }
}

// widths once one column is dragged to a width, the columns after it make room
fn dragged(widths: &[f32], index: usize, want: f32, room: f32, least: f32) -> Vec<f32> {
    let before: f32 = widths[..index].iter().sum();
    let after: usize = widths.len() - index - 1;
    let most: f32 = room - before - least * after as f32;
    let width: f32 = want.min(most).max(least);
    let mut next: Vec<f32> = widths.to_vec();
    next[index] = width;

    fitted(&mut next[index + 1..], room - before - width, least);
    next
}

// the column under an x, the last one past the right edge
fn columnAt(widths: &[f32], left: f32, x: f32) -> usize {
    let mut edge: f32 = left;
    for (index, width) in widths.iter().enumerate() {
        edge += width;
        if x < edge {
            return index;
        }
    }
    widths.len().saturating_sub(1)
}

impl<'f> Ui<'f> {
    // a virtual table with a sticky header, resizable and sortable columns and a hook for each cell
    pub fn table(
        &mut self,
        table: &mut Table,
        rows: usize,
        mut cell: impl FnMut(&mut Ui<'f>, Cell) -> bool,
    ) -> Response<'_, 'f> {
        let id: Id = self.makeId("table");
        let theme: Theme = *self.theme();
        let before: (Selection, Option<Sort>) = (table.m_selection.clone(), table.m_sort);

        table.m_selection.limit(rows);

        let width: f32 = self.available().w;
        let size: Size = std::mem::take(&mut self.region().m_next);
        let header: Rect = self.place(Vec2::new(width, theme.sizes.row));
        let well: OpenWell = self.beginWell();
        let widths: Vec<f32> = self.headings(table, header);

        self.abut();

        self.size(size);

        let mut reveal: Option<usize> = None;
        if self.focused() == Some(id) {
            let steps: f64 = self.keySteps(Key::Down, Key::Up);
            if steps != 0.0 {
                table.m_selection.step(steps as isize, rows, false, table.m_multi);

                reveal = table.m_selection.cursor();
            }
        }

        let escape: bool = table.m_editing.is_some() && self.m_gui.m_input.take(Shortcut::plain(Key::Escape));
        if escape {
            table.m_editing = None;
        }

        let height: f32 = self.pitch(theme.sizes.row);
        let mods: Modifiers = self.events().mods();
        let pointer: Option<Vec2> = self.events().pointer();
        let columns: &[Column] = &table.m_columns;
        let selection: &mut Selection = &mut table.m_selection;
        let editing: &mut Option<(usize, usize)> = &mut table.m_editing;
        let fresh: bool = std::mem::take(&mut table.m_fresh);
        let mut started: bool = false;
        let multi: bool = table.m_multi;
        let view: ItemState = self
            .rows(rows, height, reveal, Id::new, |ui, index| {
                let width: f32 = ui.available().w;
                let rect: Rect = ui.place(Vec2::new(width, height));
                let mark: Mark = ui.painter().reserve();
                let mut x: f32 = rect.x;
                for (column, wide) in widths.iter().enumerate() {
                    let area: Rect = Rect::new(x, rect.y, *wide, height);
                    let open: bool = *editing == Some((index, column));
                    let info: Cell = Cell { m_row: index, m_column: column, m_editing: open, m_fresh: open && fresh };

                    ui.painter().pushClip(area);
                    let done: bool = ui.id(column, |ui| {
                        let room: Rect = super::padded(&theme, area);
                        ui.inside("cell", room, |ui| {
                            ui.region().m_lead = height;
                            ui.region().m_single = true;
                            cell(ui, info)
                        })
                        .0
                    });
                    ui.painter().popClip();

                    if open && done {
                        *editing = None;
                    }
                    x += wide;
                }

                let rowId: Id = ui.makeId("row");
                let state: ItemState = ui.interact(rowId, rect, Sense::click());
                if state.m_clicked {
                    selection.click(index, mods, multi);
                }

                // an open editor loses the keyboard and ends
                if state.m_pressed && ui.events().button(PointerButton::Primary).m_pressed {
                    ui.m_gui.m_focus.set(Some(id), false);
                }

                if let Some(pointer) = pointer.filter(|_| state.m_doubleClicked) {
                    let column: usize = columnAt(&widths, rect.x, pointer.x);
                    if columns[column].m_editable {
                        *editing = Some((index, column));
                        started = true;
                    }
                }

                let lights: (f32, f32) = ui.rowLights(&state, selection.contains(index));
                let theme: Theme = *ui.theme();
                let look: TableStyle = theme.style.table;
                ui.painter().fillMark(mark, |painter| {
                    if let Some(tint) = look.row {
                        painter.rect(rect, tint.color(&theme.palette));
                    }

                    super::rowBack(painter, &theme, rect, lights);

                    if let Some(tint) = look.line {
                        painter.underline(rect, theme.sizes.border, tint.color(&theme.palette));
                    }
                });
            })
            .state();

        table.m_fresh = started;

        let whole: Rect = Rect::new(header.x, header.y, header.w, header.h + view.m_rect.h);

        self.endWell(well, whole);

        let mut state: ItemState = self.interact(id, whole, Sense::hover().focusable());
        state.m_changed = (table.m_selection.clone(), table.m_sort) != before;

        super::focusRing(self, &state);
        self.add(state, Look::None)
    }

    // a field for the text of a cell being edited, enter or a click away keeps it and escape drops it, true once
    // the edit is over
    pub fn cellText(&mut self, cell: Cell, text: &mut String) -> bool {
        let id: Id = self.makeId("editor");
        if cell.m_fresh {
            self.state::<Draft>(id).0 = text.clone();
        }

        let mut draft: String = std::mem::take(&mut self.state::<Draft>(id).0);
        let field: Response<'_, 'f> = self.fill().input(&mut draft, "");
        let (field, focused, submitted): (Id, bool, bool) = (field.id(), field.focused(), field.submitted());
        if cell.m_fresh {
            self.setFocus(Some(field));
        }

        let done: bool = submitted || (!cell.m_fresh && !focused);
        if done {
            *text = draft;
        } else {
            self.state::<Draft>(id).0 = draft;
        }
        done
    }

    // the header, returns the widths the columns show at
    fn headings(&mut self, table: &mut Table, rect: Rect) -> Vec<f32> {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let grip: f32 = theme.sizes.grip;
        let size: f32 = skin.table.text.size(&theme.fonts);
        let face: Face = skin.table.text.face();
        let rule: f32 = skin.table.rule.unwrap_or(theme.sizes.border);
        let painter: &mut Painter = self.painter();
        let head: Color = theme.tinted(skin.table.head, Slot::TitleBar);
        let foot: Color = skin.table.head_foot.map_or(head, |tint| tint.color(&theme.palette));
        painter.blended(rect, 0.0, 0.0, [head, foot], Color::CLEAR);
        painter.underline(rect, rule, theme.tinted(skin.table.rule_color, Slot::Border));

        let least: f32 = theme.sizes.column;
        let grab: Id = self.makeId("widths");
        let mut widths: Vec<f32> = table.m_columns.iter().map(|column| column.m_width).collect();
        fitted(&mut widths, rect.w, least);

        let mut x: f32 = rect.x;
        for index in 0..table.m_columns.len() {
            let width: f32 = widths[index];
            let cell: Rect = Rect::new(x, rect.y, width, rect.h);
            let edge: Rect = Rect::new(cell.right() - grip * 0.5, rect.y, grip, rect.h);
            let gripId: Id = self.makeId(("grip", index));
            let resize: ItemState = self.interact(gripId, edge, Sense::drag());
            if resize.m_hovered || resize.m_dragged {
                self.setCursor(Cursor::ResizeColumn);
            }

            let at: f32 = self.events().pointer().map_or(0.0, |point| point.x);
            if resize.m_pressed && self.events().button(PointerButton::Primary).m_pressed {
                *self.state::<Grip>(grab) = Grip { m_widths: widths.clone(), m_from: at };
            }

            if resize.m_dragged {
                let grip: Grip = self.state::<Grip>(grab).clone();
                let next: Vec<f32> =
                    dragged(&grip.m_widths, index, grip.m_widths[index] + at - grip.m_from, rect.w, least);
                for (column, width) in table.m_columns.iter_mut().zip(next) {
                    column.m_width = width;
                }

                self.repaint();
            }

            let headId: Id = self.makeId(("head", index));
            let head: ItemState = self.interact(headId, cell, Sense::click());
            let column: &Column = &table.m_columns[index];
            if head.m_clicked && column.m_sortable {
                table.m_sort = Some(Sort::next(table.m_sort, index));
            }

            let sorted: Option<bool> = table.m_sort.filter(|sort| sort.m_column == index).map(|sort| sort.m_ascending);
            let title: String = column.m_title.clone();
            let tip: String = column.m_tip.clone();
            let inner: Rect = super::padded(&theme, cell);
            let shown: String = self.fonts().ellipsize(face, size, &title, inner.w - theme.sizes.icon).into_owned();
            let height: f32 = self.fonts().lineHeight(face, size);
            let ink: Color = theme.tinted(skin.table.ink, Slot::Text);
            let lit: f32 = super::hovered(self, &head);
            let hover: Color = theme.palette.get(Slot::WidgetHover);
            let painter: &mut Painter = self.painter();
            painter.rect(cell, hover.withAlpha(hover.m_a * lit));
            painter.text(Vec2::new(inner.x, cell.center().y - height * 0.5), face, size, &shown, ink);
            if let Some(ascending) = sorted {
                let arrow: Rect = glyph::slot(cell, inner.right() - theme.sizes.icon, theme.sizes.icon);
                let facing: Facing = if ascending { Facing::Up } else { Facing::Down };
                glyph::chevron(
                    painter,
                    arrow.center(),
                    theme.sizes.icon,
                    facing,
                    theme.sizes.border * skin.glyph.stroke,
                    ink,
                    &skin,
                );
            }
            painter.vline(
                cell.right(),
                cell.y,
                cell.bottom() - skin.table.rule.unwrap_or(0.0),
                theme.sizes.border,
                theme.palette.get(Slot::Border),
            );

            self.add(head, Look::None).note(Role::Header, &title, sorted.is_some()).tip(&tip);

            x += width;
        }
        widths
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALUES: [u32; 5] = [3, 1, 2, 1, 5];

    fn byValue(_: usize, left: usize, right: usize) -> Ordering { VALUES[left].cmp(&VALUES[right]) }

    #[test]
    fn sortIsStableAndFlips() {
        assert_eq!(order(VALUES.len(), None, byValue), vec![0, 1, 2, 3, 4]);

        let up: Option<Sort> = Some(Sort::next(None, 0));
        assert_eq!(order(VALUES.len(), up, byValue), vec![1, 3, 2, 0, 4]);

        let down: Option<Sort> = Some(Sort::next(up, 0));
        assert_eq!(order(VALUES.len(), down, byValue), vec![4, 0, 2, 1, 3]);
        assert_eq!(Sort::next(down, 1), Sort { m_column: 1, m_ascending: true });
    }

    #[test]
    fn pointerPicksTheColumnUnderIt() {
        let columns: Vec<Column> = vec![Column::new("a", "", 10.0), Column::new("b", "", 20.0)];
        let widths: Vec<f32> = columns.iter().map(|column| column.m_width).collect();
        assert_eq!(columnAt(&widths, 5.0, 6.0), 0);
        assert_eq!(columnAt(&widths, 5.0, 16.0), 1);
        assert_eq!(columnAt(&widths, 5.0, 90.0), 1);
    }

    #[test]
    fn aWideColumnTakesRoomFromTheOnesAfterIt() {
        assert_eq!(dragged(&[50.0, 30.0, 20.0], 0, 60.0, 100.0, 10.0), [60.0, 30.0, 10.0]);
        assert_eq!(dragged(&[50.0, 30.0, 20.0], 0, 500.0, 100.0, 10.0), [80.0, 10.0, 10.0]);
        assert_eq!(dragged(&[50.0, 30.0, 20.0], 1, 1.0, 100.0, 10.0), [50.0, 10.0, 20.0]);
    }

    #[test]
    fn columnsFitANarrowTable() {
        let mut widths: [f32; 3] = [50.0, 30.0, 20.0];
        fitted(&mut widths, 70.0, 15.0);

        assert_eq!(widths, [40.0, 15.0, 15.0]);
    }
}
