use super::{Look, glyph};
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::host::{Cursor, PointerButton};
use crate::input::{Key, Shortcut};
use crate::layout::Stack;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::Face;
use crate::theme::{Slot, Space, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// share of a node row at its top and bottom that drops before or after instead of inside
const EDGE_SHARE: f32 = 0.25;

// where a dragged node lands against the one under the pointer
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Before,
    Inside,
    After,
}

// a finished drag, keys are the ones the owner gave its nodes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reorder {
    pub m_from: u64,
    pub m_to: u64,
    pub m_place: Place,
}

// expand state of one node
#[derive(Clone, Copy, Debug, Default)]
struct Expanded(bool);

// a row the keyboard can walk to
#[derive(Clone, Copy, Debug)]
struct Shown {
    m_key: u64,
    m_depth: u32,
    m_leaf: bool,
    m_open: bool,
}

// selection and drag state of one tree, owned by its screen
#[derive(Clone, Debug, Default)]
pub struct Tree {
    pub m_selected: Option<u64>,
    pub m_reorder: bool,
    m_drag: Option<u64>,
    m_target: Option<(u64, Place)>,
    m_drops: Vec<Reorder>,
    m_depth: u32,
    // the running rows sit under the dragged node
    m_under: bool,
    // rows of this frame in order, for the keyboard
    m_rows: Vec<Shown>,
    m_flip: Option<u64>,
    m_reveal: Option<u64>,
    m_id: Option<Id>,
    // a drop landed so the next frame's rows hop to their new places
    m_moved: bool,
}

impl Tree {
    pub fn new() -> Self { Self::default() }

    // nodes can be dragged onto, before or after each other
    pub fn withReorder(mut self) -> Self {
        self.m_reorder = true;
        self
    }

    fn place(&self, key: u64) -> Option<usize> { self.m_rows.iter().position(|row| row.m_key == key) }

    fn walk(&mut self, index: usize) {
        self.m_selected = self.m_rows.get(index).map(|row| row.m_key).or(self.m_selected);
        self.m_reveal = self.m_selected;
    }

    // drags finished since the last call
    pub fn drops(&mut self) -> Vec<Reorder> { std::mem::take(&mut self.m_drops) }
}

// the drop place for a pointer height in a row, leaves only take before and after
fn placeAt(top: f32, height: f32, y: f32, leaf: bool) -> Place {
    let share: f32 = ((y - top) / height.max(f32::EPSILON)).clamp(0.0, 1.0);
    if leaf {
        return if share < 0.5 {
            Place::Before
        } else {
            Place::After
        };
    }

    if share < EDGE_SHARE {
        Place::Before
    } else if share > 1.0 - EDGE_SHARE {
        Place::After
    } else {
        Place::Inside
    }
}

impl<'f> Ui<'f> {
    // a tree of nodes and leaves built by the closure, with selection and optional drag reorder
    pub fn tree(&mut self, tree: &mut Tree, add: impl FnOnce(&mut Self, &mut Tree)) -> Response<'_, 'f> {
        let id: Id = self.makeId("tree");
        let before: Option<u64> = tree.m_selected;

        if self.focused() == Some(id) {
            self.treeKeys(tree);
        }

        tree.m_target = None;
        tree.m_depth = 0;
        tree.m_id = Some(id);

        tree.m_rows.clear();

        let stack: Stack = Stack::vertical().withGap(Space::None);
        let ((), rect): ((), Rect) = self.scope(stack, None, |ui| {
            ui.flow("rows", |ui| {
                if std::mem::take(&mut tree.m_moved) {
                    ui.shuffled();
                }
                add(ui, tree);
            });
        });

        if tree.m_drag.is_some() && self.eventsMut().take(Shortcut::plain(Key::Escape)) {
            tree.m_drag = None;
        }

        let released: bool = self.events().button(PointerButton::Primary).m_released;
        if let Some(from) = tree.m_drag {
            self.setCursor(Cursor::Grabbing);

            if released {
                let drop: Option<Reorder> = tree.m_target.filter(|(to, _)| *to != from).map(|(to, place)| Reorder {
                    m_from: from,
                    m_to: to,
                    m_place: place,
                });
                tree.m_moved = drop.is_some();

                tree.m_drops.extend(drop);

                tree.m_drag = None;
            }
        }

        let mut state: ItemState = self.interact(id, rect, Sense::hover().focusable());
        state.m_changed = tree.m_selected != before;
        if tree.m_selected.is_none_or(|key| tree.place(key).is_none()) {
            super::focusRing(self, &state);
        }
        self.add(state, Look::None)
    }

    // up and down walk the rows, right and left open, close and step between levels
    fn treeKeys(&mut self, tree: &mut Tree) {
        let last: usize = tree.m_rows.len().saturating_sub(1);
        let steps: f64 = self.keySteps(Key::Down, Key::Up);
        let turn: f64 = self.keySteps(Key::Right, Key::Left);
        let at: Option<usize> = tree.m_selected.and_then(|key| tree.place(key));
        let Some(index) = at else {
            if steps != 0.0 || turn != 0.0 {
                tree.walk(0);
            }
            return;
        };

        if steps != 0.0 {
            tree.walk((index as f64 + steps).clamp(0.0, last as f64) as usize);
            return;
        }

        let row: Shown = tree.m_rows[index];
        let entered: bool = self.eventsMut().take(Shortcut::plain(Key::Enter));
        let flips: bool = entered || (turn > 0.0 && !row.m_open) || (turn < 0.0 && row.m_open);
        if !row.m_leaf && flips {
            tree.m_flip = Some(row.m_key);
            return;
        }

        if turn > 0.0 && !row.m_leaf {
            tree.walk((index + 1).min(last));
        }

        let above: Option<usize> = tree.m_rows[..index].iter().rposition(|other| other.m_depth < row.m_depth);
        if let Some(parent) = above.filter(|_| turn < 0.0) {
            tree.walk(parent);
        }
    }

    // a node with an arrow that shows its children while open
    pub fn treeNode(
        &mut self,
        tree: &mut Tree,
        key: u64,
        label: &str,
        add: impl FnOnce(&mut Self, &mut Tree),
    ) -> Response<'_, 'f> {
        let (state, open): (ItemState, bool) = self.present(key, |ui| ui.treeRow(tree, key, label, false));

        let under: bool = tree.m_under;

        tree.m_under |= tree.m_drag == Some(key);
        tree.m_depth += 1;

        let stack: Stack = Stack::vertical().withGap(Space::None);
        self.id(key, |ui| ui.revealStack(open, stack, |ui| ui.flow("rows", |ui| add(ui, tree))));

        tree.m_depth -= 1;
        tree.m_under = under;
        self.add(state, Look::None)
    }

    // an end node with no children
    pub fn treeLeaf(&mut self, tree: &mut Tree, key: u64, label: &str) -> Response<'_, 'f> {
        let (state, _): (ItemState, bool) = self.present(key, |ui| ui.treeRow(tree, key, label, true));
        self.add(state, Look::None)
    }

    fn treeRow(&mut self, tree: &mut Tree, key: u64, label: &str, leaf: bool) -> (ItemState, bool) {
        let id: Id = self.makeId(("node", key));
        let theme: Theme = *self.theme();
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, theme.sizes.row));
        let indent: f32 = tree.m_depth as f32 * theme.spacing.lg;
        let icon: f32 = theme.sizes.icon;
        let arrow: Rect = glyph::slot(rect, rect.x + indent + theme.spacing.xs, icon);
        let mut open: bool = self.kept::<Expanded>(id).0;
        if !leaf {
            let arrowId: Id = id.with("arrow");
            open ^= self.interact(arrowId, arrow, Sense::click()).m_clicked;
        }

        let sense: Sense = if tree.m_reorder {
            Sense::drag()
        } else {
            Sense::click()
        };
        let state: ItemState = self.interact(id, rect, sense);
        if state.m_clicked {
            tree.m_selected = Some(key);

            self.m_gui.m_focus.set(tree.m_id, false);
        }

        if tree.m_reveal.take_if(|asked| *asked == key).is_some() {
            self.m_gui.m_reveal = Some(rect);
        }

        let flipped: bool = tree.m_flip.take_if(|asked| *asked == key).is_some();
        open ^= (state.m_doubleClicked || flipped) && !leaf;

        tree.m_rows.push(Shown { m_key: key, m_depth: tree.m_depth, m_leaf: leaf, m_open: open });

        self.kept::<Expanded>(id).0 = open;

        if state.m_dragStarted && tree.m_reorder {
            tree.m_drag = Some(key);
        }

        let pointer: Option<Vec2> = self.events().pointer();
        let over: Option<Vec2> = pointer.filter(|point| rect.contains(*point));
        let target: Option<Place> = match (tree.m_drag, over) {
            (Some(from), Some(point)) if from != key && !tree.m_under => Some(placeAt(rect.y, rect.h, point.y, leaf)),
            _ => None,
        };
        if let Some(place) = target {
            tree.m_target = Some((key, place));
        }

        if let Some(at) = pointer.filter(|_| tree.m_drag == Some(key)) {
            self.readout(at, &[label.to_string()]);
        }

        let selected: bool = tree.m_selected == Some(key);
        self.note(&state, Role::TreeNode, label, selected, None);

        let turn: Option<f32> = (!leaf).then(|| self.glide(id.with("arrow"), open, theme.sizes.icon));
        self.paintNode(&state, arrow, label, selected, turn, target);

        let ringed: bool = selected && self.focused() == tree.m_id;
        super::focusRing(self, &ItemState { m_focused: ringed, ..state });
        (state, open)
    }

    fn paintNode(
        &mut self,
        state: &ItemState,
        arrow: Rect,
        label: &str,
        selected: bool,
        turn: Option<f32>,
        target: Option<Place>,
    ) {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let rect: Rect = state.m_rect;
        let size: f32 = theme.fonts.compact;
        let face: Face = if selected { Face::Bold } else { Face::Sans };
        let height: f32 = self.fonts().lineHeight(face, size);
        let left: f32 = arrow.right() + theme.spacing.xs;
        let shown: String = self.fonts().ellipsize(face, size, label, rect.right() - left).into_owned();
        let lights: (f32, f32) = self.rowLights(state, selected);
        let accent: Color = theme.palette.get(Slot::Accent);
        let ink: Color = theme.palette.get(Slot::Text).lerp(accent, lights.1);
        let bar: f32 = theme.sizes.bar;

        let painter: &mut Painter = self.painter();
        super::rowBack(painter, &theme, rect, lights);

        if let Some(turn) = turn {
            glyph::turned(painter, arrow.center(), arrow.w, turn, theme.sizes.border * skin.glyph.stroke, ink, &skin);
        }
        painter.text(Vec2::new(left, rect.center().y - height * 0.5), face, size, &shown, ink);

        match target {
            Some(Place::Before) => painter.hline(left, rect.right(), rect.y, bar, accent),
            Some(Place::After) => painter.hline(left, rect.right(), rect.bottom(), bar, accent),
            Some(Place::Inside) => painter.border(rect, 0.0, bar, accent),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropPlaceFollowsThePointerHeight() {
        assert_eq!(placeAt(0.0, 20.0, 2.0, false), Place::Before);
        assert_eq!(placeAt(0.0, 20.0, 10.0, false), Place::Inside);
        assert_eq!(placeAt(0.0, 20.0, 18.0, false), Place::After);
        assert_eq!(placeAt(0.0, 20.0, 9.0, true), Place::Before);
        assert_eq!(placeAt(0.0, 20.0, 11.0, true), Place::After);
    }
}
