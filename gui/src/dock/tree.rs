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

    // takes the view out of its stack, a stack left empty folds away and its sibling takes the room
    pub fn remove(&mut self, view: &str) -> bool {
        let survivor: Option<Node> = match self {
            Self::Stack(stack) => return stack.remove(view),
            Self::Split { first, second, .. } => {
                if first.remove(view) {
                    first.vacant().then(|| std::mem::take(&mut **second))
                } else if second.remove(view) {
                    second.vacant().then(|| std::mem::take(&mut **first))
                } else {
                    return false;
                }
            }
        };

        if let Some(node) = survivor {
            *self = node;
        }
        true
    }

    // puts a new stack beside the target, share is the part of the target's room it takes
    pub fn split(&mut self, target: u32, side: Side, stack: Stack, share: f32) -> Result<(), Stack> {
        match self {
            Self::Stack(existing) if existing.id == target => {
                self.wrap(side, stack, share);
                Ok(())
            }

            Self::Stack(_) => Err(stack),
            Self::Split { first, second, .. } => match first.split(target, side, stack, share) {
                Ok(()) => Ok(()),
                Err(stack) => second.split(target, side, stack, share),
            },
        }
    }

    // puts a new stack along one edge of this whole node
    pub fn wrap(&mut self, side: Side, stack: Stack, share: f32) {
        let old: Node = std::mem::take(self);
        let new: Box<Node> = Box::new(Self::Stack(stack));
        let share: f32 = fitRatio(share);
        *self = if side.leading() {
            Self::Split { cut: side.cut(), ratio: share, first: new, second: Box::new(old) }
        } else {
            Self::Split { cut: side.cut(), ratio: 1.0 - share, first: Box::new(old), second: new }
        };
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

                let ratio: f32 = held(*ratio, cut.extent(area.size()), least);
                let (before, after, at): (Rect, Rect, f32) = cutRect(area, *cut, ratio);
                spans.push(Span { m_index: index, m_cut: *cut, m_area: area, m_at: at });

                first.place(before, least, count, stacks, spans);

                second.place(after, least, count, stacks, spans);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(id: u32, tabs: &[&str]) -> Stack {
        Stack { id, tabs: tabs.iter().map(|tab| tab.to_string()).collect(), active: 0, home: None, central: false }
    }

    fn sample() -> Node {
        let mut centre: Stack = stack(1, &["scene"]);
        centre.central = true;

        let mut root: Node = Node::Stack(centre);
        root.wrap(Side::Left, stack(2, &["files", "search"]), 0.25);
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
        assert!(root.remove("files"));

        assert_eq!(root.holder("search"), Some(2));

        assert!(root.remove("search"));

        assert_eq!(root, Node::Stack(Stack { central: true, ..stack(1, &["scene"]) }));

        assert!(!root.remove("search"));
    }

    #[test]
    fn theCentralStackStaysWhenEmpty() {
        let mut root: Node = sample();
        assert!(root.remove("scene"));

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
        assert_eq!(held(0.9, 200.0, 120.0), 0.5);
    }

    #[test]
    fn anEmptyCentreFoldsAwayAndThePanelsFillTheDock() {
        let mut root: Node = sample();
        assert!(root.remove("scene"));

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
}
