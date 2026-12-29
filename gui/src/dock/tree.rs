use super::geometry::{cutRect, fitRatio, held};
use serde::{Deserialize, Serialize};
use trellis_core::Vec2;
use trellis_core::math::Rect;

// where a view lives before anyone moves it
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Home {
    #[serde(rename = "left")]
    Left,
    #[serde(rename = "right")]
    Right,
    #[serde(rename = "bottom")]
    Bottom,
    #[default]
    #[serde(rename = "centre")]
    Centre,
}

impl Home {
    // the root edge a home docks against, the centre has none
    pub fn side(self) -> Option<Side> {
        match self {
            Self::Left => Some(Side::Left),
            Self::Right => Some(Side::Right),
            Self::Bottom => Some(Side::Bottom),
            Self::Centre => None,
        }
    }
}

// an edge of a stack or of the whole dock
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    fn cut(self) -> Cut {
        match self {
            Self::Left | Self::Right => Cut::Columns,
            Self::Top | Self::Bottom => Cut::Rows,
        }
    }

    // true when the new part goes before the old one
    fn leading(self) -> bool { matches!(self, Self::Left | Self::Top) }
}

// columns put children side by side, rows stack them
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cut {
    #[serde(rename = "columns")]
    Columns,
    #[serde(rename = "rows")]
    Rows,
}

impl Cut {
    fn side(self, leading: bool) -> Side {
        match (self, leading) {
            (Self::Columns, true) => Side::Left,
            (Self::Columns, false) => Side::Right,
            (Self::Rows, true) => Side::Top,
            (Self::Rows, false) => Side::Bottom,
        }
    }

    pub fn extent(self, size: Vec2) -> f32 {
        match self {
            Self::Columns => size.x,
            Self::Rows => size.y,
        }
    }
}

// one tab stack, the central one stays when empty and holds the document views
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stack {
    pub id: u32,
    pub tabs: Vec<String>,
    #[serde(default)]
    pub active: usize,
    #[serde(default)]
    pub home: Option<Home>,
    #[serde(default)]
    pub central: bool,
}

impl Stack {
    pub fn new(id: u32, home: Option<Home>) -> Self { Self { id, tabs: Vec::new(), active: 0, home, central: false } }

    pub fn holds(&self, view: &str) -> bool { self.tabs.iter().any(|tab| tab == view) }

    pub fn current(&self) -> Option<&str> { self.tabs.get(self.active).map(String::as_str) }

    // a stack with nothing in it that may go away
    pub fn vacant(&self) -> bool { self.tabs.is_empty() && !self.central }

    // the central stack with nothing open, it keeps its place in the tree but takes no room
    pub fn bare(&self) -> bool { self.tabs.is_empty() && self.central }

    pub fn add(&mut self, view: &str) {
        if !self.holds(view) {
            self.tabs.push(view.to_string());
        }
        self.show(view);
    }

    // puts a view back at the place it had
    pub fn insert(&mut self, view: &str, at: usize) {
        self.add(view);

        self.shift(view, at);
    }

    pub fn show(&mut self, view: &str) {
        if let Some(index) = self.tabs.iter().position(|tab| tab == view) {
            self.active = index;
        }
    }

    // moves a tab to a place in the strip and brings it in front
    pub fn shift(&mut self, view: &str, to: usize) {
        let Some(from) = self.tabs.iter().position(|tab| tab == view) else {
            return;
        };

        let tab: String = self.tabs.remove(from);
        let to: usize = to.min(self.tabs.len());
        self.tabs.insert(to, tab);

        self.active = to;
    }

    // moves the active tab by one either way and wraps around
    pub fn cycle(&mut self, back: bool) {
        let count: usize = self.tabs.len();
        if count == 0 {
            return;
        }

        self.active = if back {
            (self.active + count - 1) % count
        } else {
            (self.active + 1) % count
        };
    }

    pub fn remove(&mut self, view: &str) -> bool {
        let Some(index) = self.tabs.iter().position(|tab| tab == view) else {
            return false;
        };

        self.tabs.remove(index);
        if index < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
        true
    }
}

// a split handle laid out this frame, index counts splits in depth first order
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub m_index: usize,
    pub m_cut: Cut,
    pub m_area: Rect,
    pub m_at: f32,
    // the least room of both sides
    pub m_least: [f32; 2],
}

// where a view was when it left the dock
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub m_view: String,
    pub m_stack: u32,
    pub m_index: usize,
    // set when the stack left with its last view
    pub m_nook: Option<Nook>,
}

// where a stack sat among the others
#[derive(Clone, Debug, PartialEq)]
pub struct Nook {
    m_beside: Vec<u32>,
    m_side: Side,
    m_size: f32,
    pub m_home: Option<Home>,
}

// where a dragged tab lands
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drop {
    Join(u32),
    Split(u32, Side),
    Edge(Side),
    Outside,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Node {
    #[serde(rename = "split")]
    Split { cut: Cut, ratio: f32, first: Box<Node>, second: Box<Node> },
    #[serde(rename = "stack")]
    Stack(Stack),
}

impl Default for Node {
    fn default() -> Self { Self::Stack(Stack::default()) }
}

impl Node {
    fn vacant(&self) -> bool { matches!(self, Self::Stack(stack) if stack.vacant()) }

    fn bare(&self) -> bool { matches!(self, Self::Stack(stack) if stack.bare()) }

    pub fn stack(&self, id: u32) -> Option<&Stack> {
        match self {
            Self::Stack(stack) => (stack.id == id).then_some(stack),
            Self::Split { first, second, .. } => first.stack(id).or_else(|| second.stack(id)),
        }
    }

    pub fn stackMut(&mut self, id: u32) -> Option<&mut Stack> {
        match self {
            Self::Stack(stack) => (stack.id == id).then_some(stack),
            Self::Split { first, second, .. } => match first.stackMut(id) {
                Some(found) => Some(found),
                None => second.stackMut(id),
            },
        }
    }

    // the first stack in depth first order that passes the test
    pub fn find(&self, test: &impl Fn(&Stack) -> bool) -> Option<&Stack> {
        match self {
            Self::Stack(stack) => test(stack).then_some(stack),
            Self::Split { first, second, .. } => first.find(test).or_else(|| second.find(test)),
        }
    }

    pub fn visit(&self, each: &mut impl FnMut(&Stack)) {
        match self {
            Self::Stack(stack) => each(stack),
            Self::Split { first, second, .. } => {
                first.visit(each);

                second.visit(each);
            }
        }
    }

    pub fn holder(&self, view: &str) -> Option<u32> { self.find(&|stack| stack.holds(view)).map(|stack| stack.id) }

    pub fn central(&self) -> Option<u32> { self.find(&|stack| stack.central).map(|stack| stack.id) }

    fn ids(&self) -> Vec<u32> {
        let mut ids: Vec<u32> = Vec::new();
        self.visit(&mut |stack| ids.push(stack.id));
        ids
    }

    // stacks that are out and sat among these neighbours count as neighbours too
    pub fn recall(nook: &mut Nook, away: &[Spot]) {
        for spot in away {
            let within = |near: &Nook| near.m_beside.iter().all(|id| nook.m_beside.contains(id));
            if spot.m_nook.as_ref().is_some_and(within) {
                nook.m_beside.push(spot.m_stack);
            }
        }
    }

    // where a view sits now
    pub fn spot(&self, view: &str, area: Rect) -> Option<Spot> {
        let stack: &Stack = self.find(&|stack| stack.holds(view))?;
        let index: usize = stack.tabs.iter().position(|tab| tab == view)?;
        let lone: bool = stack.tabs.len() == 1 && !stack.central;
        let nook: Option<Nook> = if lone {
            self.nook(stack.id, area)
        } else {
            None
        };
        Some(Spot { m_view: view.to_string(), m_stack: stack.id, m_index: index, m_nook: nook })
    }

    fn nook(&self, id: u32, area: Rect) -> Option<Nook> {
        let Self::Split { cut, ratio, first, second } = self else {
            return None;
        };

        let (before, after, _): (Rect, Rect, f32) = cutRect(area, *cut, *ratio);
        let is = |node: &Node| matches!(node, Self::Stack(stack) if stack.id == id);
        let (rect, other): (Rect, &Node) = if is(first) {
            (before, second)
        } else if is(second) {
            (after, first)
        } else {
            return first.nook(id, before).or_else(|| second.nook(id, after));
        };
        let home: Option<Home> = self.stack(id).and_then(|stack| stack.home);
        let side: Side = cut.side(is(first));
        Some(Nook { m_beside: other.ids(), m_side: side, m_size: cut.extent(rect.size()), m_home: home })
    }

    // puts a stack back beside the ones it sat next to, gives it back when they are gone
    pub fn nest(&mut self, nook: &Nook, stack: Stack, area: Rect) -> Result<(), Stack> {
        let ids: Vec<u32> = self.ids();
        let near: Vec<u32> = nook.m_beside.iter().copied().filter(|id| ids.contains(id)).collect();
        if near.is_empty() {
            return Err(stack);
        }

        self.nestBy(&near, nook, stack, area);
        Ok(())
    }

    // goes down to the smallest part that holds every neighbour
    fn nestBy(&mut self, near: &[u32], nook: &Nook, stack: Stack, area: Rect) {
        if let Self::Split { cut, ratio, first, second } = self {
            let (before, after, _): (Rect, Rect, f32) = cutRect(area, *cut, *ratio);
            for (child, rect) in [(first, before), (second, after)] {
                let ids: Vec<u32> = child.ids();
                if near.iter().all(|id| ids.contains(id)) {
                    return child.nestBy(near, nook, stack, rect);
                }
            }
        }

        let extent: f32 = nook.m_side.cut().extent(area.size());
        self.wrap(nook.m_side, stack, nook.m_size / extent.max(1.0), area);
    }

    // takes the view out of its stack, a stack left empty folds away and its sibling takes the room
    pub fn remove(&mut self, view: &str, area: Rect) -> bool {
        let survivor: Option<(Node, Rect)> = match self {
            Self::Stack(stack) => return stack.remove(view),
            Self::Split { cut, ratio, first, second } => {
                let (before, after, _): (Rect, Rect, f32) = cutRect(area, *cut, *ratio);
                if first.remove(view, before) {
                    first.vacant().then(|| (std::mem::take(&mut **second), after))
                } else if second.remove(view, after) {
                    second.vacant().then(|| (std::mem::take(&mut **first), before))
                } else {
                    return false;
                }
            }
        };

        if let Some((mut node, rect)) = survivor {
            node.anchor(rect, area);

            *self = node;
        }
        true
    }

    // puts a new stack beside the target, share is the part of the target's room it takes
    pub fn split(&mut self, target: u32, side: Side, stack: Stack, share: f32) -> Result<(), Stack> {
        match self {
            Self::Stack(existing) if existing.id == target => {
                self.wrap(side, stack, share, Rect::default());
                Ok(())
            }

            Self::Stack(_) => Err(stack),
            Self::Split { first, second, .. } => match first.split(target, side, stack, share) {
                Ok(()) => Ok(()),
                Err(stack) => second.split(target, side, stack, share),
            },
        }
    }

    // puts a new stack along one edge of this whole node, panels in it keep their size in the area
    pub fn wrap(&mut self, side: Side, stack: Stack, share: f32, area: Rect) {
        let mut old: Node = std::mem::take(self);
        let new: Box<Node> = Box::new(Self::Stack(stack));
        let share: f32 = fitRatio(share);
        let rest: Rect = if side.leading() {
            cutRect(area, side.cut(), share).1
        } else {
            cutRect(area, side.cut(), 1.0 - share).0
        };
        old.anchor(area, rest);

        *self = if side.leading() {
            Self::Split { cut: side.cut(), ratio: share, first: new, second: Box::new(old) }
        } else {
            Self::Split { cut: side.cut(), ratio: 1.0 - share, first: Box::new(old), second: new }
        };
    }

    // every ratio in depth first order
    pub fn ratios(&self) -> Vec<f32> {
        match self {
            Self::Stack(_) => Vec::new(),
            Self::Split { ratio, first, second, .. } => [vec![*ratio], first.ratios(), second.ratios()].concat(),
        }
    }

    // the least room this part needs along an axis
    fn least(&self, axis: Cut, least: f32) -> f32 {
        match self {
            Self::Stack(stack) if stack.bare() => 0.0,
            Self::Stack(_) => least,
            Self::Split { cut, first, second, .. } => {
                let (before, after): (f32, f32) = (first.least(axis, least), second.least(axis, least));
                if *cut == axis {
                    before + after
                } else {
                    before.max(after)
                }
            }
        }
    }

    pub fn setRatio(&mut self, index: usize, ratio: f32) -> bool {
        let mut count: usize = 0;
        self.ratioAt(index, fitRatio(ratio), &mut count)
    }

    fn ratioAt(&mut self, index: usize, value: f32, count: &mut usize) -> bool {
        let Self::Split { ratio, first, second, .. } = self else {
            return false;
        };

        if *count == index {
            *ratio = value;
            return true;
        }

        *count += 1;
        first.ratioAt(index, value, count) || second.ratioAt(index, value, count)
    }

    // keeps every panel beside the centre at its size when the dock area changes, the centre takes the difference
    pub fn anchor(&mut self, old: Rect, new: Rect) {
        let Self::Split { cut, ratio, first, second } = self else {
            return;
        };

        let (before, after): (f32, f32) = (cut.extent(old.size()), cut.extent(new.size()));
        if before <= 0.0 || after <= 0.0 {
            return;
        }

        let oldRatio: f32 = *ratio;
        match (first.central().is_some(), second.central().is_some()) {
            (false, true) => *ratio = fitRatio(oldRatio * before / after),
            (true, false) => *ratio = fitRatio(1.0 - (1.0 - oldRatio) * before / after),
            _ => {}
        }

        let (oldFirst, oldSecond, _): (Rect, Rect, f32) = cutRect(old, *cut, oldRatio);
        let (newFirst, newSecond, _): (Rect, Rect, f32) = cutRect(new, *cut, *ratio);
        first.anchor(oldFirst, newFirst);

        second.anchor(oldSecond, newSecond);
    }

    // the rect of every stack and split handle inside the area, least is the smallest side a split leaves
    pub fn layout(&self, area: Rect, least: f32, stacks: &mut Vec<(u32, Rect)>, spans: &mut Vec<Span>) {
        let mut count: usize = 0;
        self.place(area, least, &mut count, stacks, spans);
    }

    fn place(&self, area: Rect, least: f32, count: &mut usize, stacks: &mut Vec<(u32, Rect)>, spans: &mut Vec<Span>) {
        match self {
            Self::Stack(stack) => stacks.push((stack.id, area)),
            Self::Split { cut, ratio, first, second } => {
                let index: usize = *count;

                *count += 1;
                // an empty centre folds away so the panels beside it fill the dock and its ratio waits for a page
                if first.bare() {
                    return second.place(area, least, count, stacks, spans);
                }

                if second.bare() {
                    return first.place(area, least, count, stacks, spans);
                }

                let sides: [f32; 2] = [first.least(*cut, least), second.least(*cut, least)];
                let ratio: f32 = held(*ratio, cut.extent(area.size()), sides);
                let (before, after, at): (Rect, Rect, f32) = cutRect(area, *cut, ratio);
                spans.push(Span { m_index: index, m_cut: *cut, m_area: area, m_at: at, m_least: sides });

                first.place(before, least, count, stacks, spans);

                second.place(after, least, count, stacks, spans);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const AREA: Rect = Rect::new(0.0, 0.0, 400.0, 100.0);

    fn stack(id: u32, tabs: &[&str]) -> Stack {
        Stack { id, tabs: tabs.iter().map(|tab| tab.to_string()).collect(), active: 0, home: None, central: false }
    }

    fn sample() -> Node {
        let mut centre: Stack = stack(1, &["scene"]);
        centre.central = true;

        let mut root: Node = Node::Stack(centre);
        root.wrap(Side::Left, stack(2, &["files", "search"]), 0.25, AREA);
        root
    }

    #[test]
    fn splittingPutsTheNewStackOnThatSide() {
        let mut root: Node = sample();
        assert!(root.split(1, Side::Bottom, stack(3, &["console"]), 0.3).is_ok());
        let Node::Split { second, .. } = &root else {
            panic!("root should be a split");
        };
        let Node::Split { cut, ratio, first, second } = &**second else {
            panic!("centre should be split");
        };
        assert_eq!(*cut, Cut::Rows);

        assert!((ratio - 0.7).abs() < 1e-6);

        assert_eq!(first.central(), Some(1));
        assert_eq!(second.holder("console"), Some(3));

        assert!(root.split(9, Side::Top, stack(4, &["x"]), 0.5).is_err());
    }

    #[test]
    fn removingTheLastTabFoldsTheStack() {
        let mut root: Node = sample();
        assert!(root.remove("files", AREA));

        assert_eq!(root.holder("search"), Some(2));

        assert!(root.remove("search", AREA));

        assert_eq!(root, Node::Stack(Stack { central: true, ..stack(1, &["scene"]) }));

        assert!(!root.remove("search", AREA));
    }

    #[test]
    fn theCentralStackStaysWhenEmpty() {
        let mut root: Node = sample();
        assert!(root.remove("scene", AREA));

        assert_eq!(root.central(), Some(1));

        assert!(root.stack(1).is_some_and(|centre| centre.tabs.is_empty()));
    }

    #[test]
    fn removingBeforeTheActiveTabKeepsItSelected() {
        let mut tabs: Stack = stack(1, &["a", "b", "c"]);
        tabs.show("c");

        assert!(tabs.remove("a"));

        assert_eq!(tabs.current(), Some("c"));

        assert!(tabs.remove("c"));

        assert_eq!(tabs.current(), Some("b"));

        tabs.cycle(true);

        assert_eq!(tabs.current(), Some("b"));
    }

    #[test]
    fn layoutCutsByRatioAndHoldsTheLeastSize() {
        let root: Node = sample();
        let (mut stacks, mut spans): (Vec<(u32, Rect)>, Vec<Span>) = (Vec::new(), Vec::new());
        root.layout(Rect::new(0.0, 0.0, 400.0, 100.0), 120.0, &mut stacks, &mut spans);

        assert_eq!(stacks, vec![(2, Rect::new(0.0, 0.0, 120.0, 100.0)), (1, Rect::new(120.0, 0.0, 280.0, 100.0))]);
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].m_at, 120.0);
        assert_eq!(held(0.9, 200.0, [120.0; 2]), 0.5);
    }

    #[test]
    fn anEmptyCentreFoldsAwayAndThePanelsFillTheDock() {
        let mut root: Node = sample();
        assert!(root.remove("scene", AREA));

        let area: Rect = Rect::new(0.0, 0.0, 400.0, 100.0);
        let (mut stacks, mut spans): (Vec<(u32, Rect)>, Vec<Span>) = (Vec::new(), Vec::new());
        root.layout(area, 0.0, &mut stacks, &mut spans);

        assert_eq!(stacks, vec![(2, area)]);

        assert!(spans.is_empty());

        assert_eq!(root.central(), Some(1));
    }

    #[test]
    fn aWiderDockKeepsSidePanelsAndGrowsTheCentre() {
        let mut root: Node = sample();
        root.anchor(Rect::new(0.0, 0.0, 400.0, 100.0), Rect::new(0.0, 0.0, 800.0, 100.0));

        let (mut stacks, mut spans): (Vec<(u32, Rect)>, Vec<Span>) = (Vec::new(), Vec::new());
        root.layout(Rect::new(0.0, 0.0, 800.0, 100.0), 0.0, &mut stacks, &mut spans);

        assert_eq!(stacks[0], (2, Rect::new(0.0, 0.0, 100.0, 100.0)));
        assert_eq!(stacks[1], (1, Rect::new(100.0, 0.0, 700.0, 100.0)));
    }

    #[test]
    fn shiftMovesATabAlongItsStripAndShowsIt() {
        let mut tabs: Stack = stack(1, &["map", "props", "tiles"]);
        tabs.shift("map", 2);

        assert_eq!((tabs.tabs.join(" "), tabs.active), ("props tiles map".to_string(), 2));

        tabs.shift("gone", 0);

        assert_eq!(tabs.tabs.join(" "), "props tiles map");
    }

    #[test]
    fn ratiosChangeByDepthFirstIndex() {
        let mut root: Node = sample();
        assert!(root.split(1, Side::Right, stack(3, &["props"]), 0.5).is_ok());
        assert!(root.setRatio(1, 0.4));
        assert!(!root.setRatio(2, 0.4));
        let Node::Split { second, .. } = &root else {
            panic!("root should be a split");
        };
        assert!(matches!(**second, Node::Split { ratio, .. } if (ratio - 0.4).abs() < 1e-6));
    }

    fn widths(root: &Node, area: Rect, least: f32) -> Vec<(u32, f32)> {
        let (mut stacks, mut spans): (Vec<(u32, Rect)>, Vec<Span>) = (Vec::new(), Vec::new());
        root.layout(area, least, &mut stacks, &mut spans);
        stacks.into_iter().map(|(id, rect)| (id, rect.w)).collect()
    }

    #[test]
    fn aPanelThatComesBackKeepsItsPlaceAndTheOthersTheirs() {
        let mut root: Node = sample();
        root.wrap(Side::Right, stack(3, &["props"]), 0.2, AREA);

        assert!(root.split(1, Side::Bottom, stack(4, &["console"]), 0.3).is_ok());

        let before: Node = root.clone();
        let spot: Spot = root.spot("console", AREA).unwrap();

        assert!(root.remove("console", AREA));
        assert!(root.nest(&spot.m_nook.unwrap(), stack(4, &["console"]), AREA).is_ok());

        assert_eq!(root.ids(), before.ids());
        assert_eq!(widths(&root, AREA, 0.0), widths(&before, AREA, 0.0));

        assert_eq!(widths(&root, AREA, 0.0), [(2, 100.0), (1, 220.0), (4, 220.0), (3, 80.0)]);

        assert!(root.remove("files", AREA) && root.remove("search", AREA));

        assert_eq!(widths(&root, AREA, 0.0), [(1, 320.0), (4, 320.0), (3, 80.0)]);
    }

    #[test]
    fn aSplitLeavesEveryNestedPanelItsLeastSize() {
        let mut root: Node = sample();
        assert!(root.split(1, Side::Right, stack(3, &["props"]), 0.5).is_ok());
        assert!(root.setRatio(0, 0.95));

        assert_eq!(widths(&root, AREA, 100.0), [(2, 200.0), (1, 100.0), (3, 100.0)]);
    }
}
