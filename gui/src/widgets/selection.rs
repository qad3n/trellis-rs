use crate::host::Modifiers;
use std::collections::BTreeSet;

// selected rows of a list or table with the anchor shift extends from and the keyboard cursor
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    m_rows: BTreeSet<usize>,
    m_anchor: Option<usize>,
    m_cursor: Option<usize>,
}

impl Selection {
    pub fn new() -> Self { Self::default() }

    pub fn rows(&self) -> impl Iterator<Item = usize> + '_ { self.m_rows.iter().copied() }

    #[expect(clippy::len_without_is_empty, reason = "the house style names it empty")]
    pub fn len(&self) -> usize { self.m_rows.len() }

    pub fn empty(&self) -> bool { self.m_rows.is_empty() }

    pub fn contains(&self, row: usize) -> bool { self.m_rows.contains(&row) }

    // the row the keyboard sits on, or the one clicked last
    pub fn cursor(&self) -> Option<usize> { self.m_cursor }

    pub fn first(&self) -> Option<usize> { self.m_rows.first().copied() }

    pub fn clear(&mut self) {
        self.m_rows.clear();

        self.m_anchor = None;
        self.m_cursor = None;
    }

    pub fn select(&mut self, row: usize) {
        self.m_rows.clear();
        self.m_rows.insert(row);

        self.m_anchor = Some(row);
        self.m_cursor = Some(row);
    }

    pub fn selectAll(&mut self, count: usize) {
        self.m_rows = (0..count).collect();
        self.m_cursor = self.m_cursor.or(count.checked_sub(1));
    }

    // a click with shift extending from the anchor and the command key toggling one row
    pub fn click(&mut self, row: usize, mods: Modifiers, multi: bool) {
        let anchor: Option<usize> = self.m_anchor;
        match (multi, mods.m_shift, mods.command(), anchor) {
            (true, true, keep, Some(anchor)) => {
                if !keep {
                    self.m_rows.clear();
                }
                self.m_rows.extend(anchor.min(row)..=anchor.max(row));

                self.m_cursor = Some(row);
            }

            (true, false, true, _) => {
                if !self.m_rows.remove(&row) {
                    self.m_rows.insert(row);
                }
                self.m_anchor = Some(row);
                self.m_cursor = Some(row);
            }

            _ => self.select(row),
        }
    }

    // moves the cursor by delta rows, shift extends from the anchor in a multi select list
    pub fn step(&mut self, delta: isize, count: usize, extend: bool, multi: bool) {
        if count == 0 {
            return;
        }

        let last: isize = count as isize - 1;
        let from: isize = self.m_cursor.map_or(if delta < 0 { last + 1 } else { -1 }, |cursor| cursor as isize);
        let row: usize = (from + delta).clamp(0, last) as usize;
        let anchor: Option<usize> = self.m_anchor.filter(|_| extend && multi);
        let Some(anchor) = anchor else {
            self.select(row);
            return;
        };

        self.m_rows = (anchor.min(row)..=anchor.max(row)).collect();
        self.m_cursor = Some(row);
    }

    // drops rows past the end after the list shrank
    pub fn limit(&mut self, count: usize) {
        self.m_rows.retain(|row| *row < count);

        self.m_anchor = self.m_anchor.filter(|row| *row < count);
        self.m_cursor = self.m_cursor.filter(|row| *row < count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picked(selection: &Selection) -> Vec<usize> { selection.rows().collect() }

    #[test]
    fn shiftClickSelectsTheRangeFromTheAnchor() {
        let mut selection: Selection = Selection::new();
        selection.click(2, Modifiers::NONE, true);
        selection.click(5, Modifiers::SHIFT, true);

        assert_eq!(picked(&selection), vec![2, 3, 4, 5]);

        selection.click(0, Modifiers::SHIFT, true);

        assert_eq!(picked(&selection), vec![0, 1, 2]);
    }

    #[test]
    fn commandClickTogglesAndMovesTheAnchor() {
        let mut selection: Selection = Selection::new();
        selection.click(1, Modifiers::NONE, true);
        selection.click(3, Modifiers::COMMAND, true);

        assert_eq!(picked(&selection), vec![1, 3]);

        selection.click(1, Modifiers::COMMAND, true);

        assert_eq!(picked(&selection), vec![3]);

        selection.click(5, Modifiers::SHIFT.with(Modifiers::COMMAND), true);

        assert_eq!(picked(&selection), vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn singleSelectListsIgnoreModifiers() {
        let mut selection: Selection = Selection::new();
        selection.click(1, Modifiers::NONE, false);
        selection.click(4, Modifiers::SHIFT, false);

        assert_eq!(picked(&selection), vec![4]);
    }

    #[test]
    fn stepsClampAndShiftExtends() {
        let mut selection: Selection = Selection::new();
        selection.step(1, 5, false, true);

        assert_eq!(picked(&selection), vec![0]);

        selection.step(-1, 5, false, true);

        assert_eq!(picked(&selection), vec![0]);

        selection.step(2, 5, true, true);

        assert_eq!(picked(&selection), vec![0, 1, 2]);

        selection.step(10, 5, false, true);

        assert_eq!((picked(&selection), selection.cursor()), (vec![4], Some(4)));

        let mut fresh: Selection = Selection::new();
        fresh.step(-1, 5, false, true);

        assert_eq!(fresh.cursor(), Some(4));
    }

    #[test]
    fn limitDropsRowsPastTheEnd() {
        let mut selection: Selection = Selection::new();
        selection.selectAll(6);
        selection.limit(3);

        assert_eq!(picked(&selection), vec![0, 1, 2]);
        assert_eq!(selection.cursor(), None);
    }
}
