use super::{Look, glyph};
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::host::{Cursor, PointerButton};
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

// selection and drag state of one tree, owned by its screen
#[derive(Clone, Debug, Default)]
pub struct Tree {
    pub m_selected: Option<u64>,
    pub m_reorder: bool,
    m_drag: Option<u64>,
    m_target: Option<(u64, Place)>,
    m_drops: Vec<Reorder>,
    m_depth: u32,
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

        tree.m_target = None;
        tree.m_depth = 0;

        let stack: Stack = Stack::vertical().withGap(Space::None);
        let ((), rect): ((), Rect) = self.scope(stack, None, |ui| {
            ui.flow("rows", |ui| {
                if std::mem::take(&mut tree.m_moved) {
                    ui.shuffled();
                }
                add(ui, tree);
            });
        });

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

        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::None)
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

        tree.m_depth += 1;

        let stack: Stack = Stack::vertical().withGap(Space::None);
        self.id(key, |ui| ui.revealStack(open, stack, |ui| ui.flow("rows", |ui| add(ui, tree))));

        tree.m_depth -= 1;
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
        }

        open ^= state.m_doubleClicked && !leaf;
        self.kept::<Expanded>(id).0 = open;

        if state.m_dragStarted && tree.m_reorder {
            tree.m_drag = Some(key);
        }

        let pointer: Option<Vec2> = self.events().pointer();
        let over: Option<Vec2> = pointer.filter(|point| rect.contains(*point));
        let target: Option<Place> = match (tree.m_drag, over) {
            (Some(from), Some(point)) if from != key => Some(placeAt(rect.y, rect.h, point.y, leaf)),
            _ => None,
        };
        if let Some(place) = target {
            tree.m_target = Some((key, place));
        }

        let selected: bool = tree.m_selected == Some(key);
        self.note(&state, Role::TreeNode, label, selected, None);

        let turn: Option<f32> = (!leaf).then(|| self.glide(id.with("arrow"), open, theme.sizes.icon));
        self.paintNode(&state, arrow, label, selected, turn, target);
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
        let height: f32 = self.fonts().lineHeight(Face::Sans, size);
        let left: f32 = arrow.right() + theme.spacing.xs;
        let shown: String = self.fonts().ellipsize(Face::Sans, size, label, rect.right() - left).into_owned();
        let ink: Color = theme.palette.get(Slot::Text);
        let accent: Color = theme.palette.get(Slot::Accent);
        let bar: f32 = theme.sizes.bar;
        let fills: [Color; 2] = self.rowFills(state, selected);

        let painter: &mut Painter = self.painter();
        for fill in fills {
            painter.rect(rect, fill);
        }
        if let Some(turn) = turn {
            glyph::turned(painter, arrow.center(), arrow.w, turn, theme.sizes.border * skin.glyph.stroke, ink, &skin);
        }
        painter.text(Vec2::new(left, rect.center().y - height * 0.5), Face::Sans, size, &shown, ink);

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
