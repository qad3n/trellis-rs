use super::Id;
use crate::paint::Plane;
use trellis_core::FxHashSet;

// how a surface that holds the keyboard starts
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hold {
    // first text field takes focus
    Form,
    // up and down step through rows
    Rows,
    // nothing has focus until a press or tab gives it
    Page,
}

// a surface that keeps the keyboard inside while it is open
#[derive(Clone, Copy, Debug)]
struct Trap {
    m_id: Id,
    m_plane: Plane,
    m_hold: Hold,
}

// where focus goes back once a trap closes
#[derive(Clone, Copy, Debug)]
struct Back {
    m_trap: Id,
    m_id: Option<Id>,
    m_visible: bool,
}

// keyboard focus and the tab order widgets registered in this frame
#[derive(Debug, Default)]
pub(crate) struct Focus {
    pub(crate) m_id: Option<Id>,
    pub(crate) m_visible: bool,
    m_order: Vec<(Id, Plane)>,
    m_traps: Vec<Trap>,
    // plane of the highest trap of last frame
    m_above: Option<Plane>,
    m_backs: Vec<Back>,
    // focus at end of last frame
    m_last: (Option<Id>, bool),
    // a widget the keyboard reached that must scroll into view
    m_reveal: Option<Id>,
    // place in the order of the last focused widget
    m_place: Option<usize>,
    m_seen: bool,
}

impl Focus {
    pub(crate) fn register(&mut self, id: Id, plane: Plane) {
        if self.m_id == Some(id) {
            self.m_seen = true;
            self.m_place = Some(self.m_order.len());
        }

        self.m_order.push((id, plane));
    }

    pub(crate) fn set(&mut self, id: Option<Id>, visible: bool) {
        self.m_id = id;
        self.m_visible = visible && id.is_some();
        self.m_seen = id.is_some();
        self.m_place = None;
        self.m_reveal = id.filter(|_| visible);
    }

    // keeps the keyboard on this surface and above while it is called each frame
    pub(crate) fn trap(&mut self, id: Id, plane: Plane, hold: Hold) {
        self.m_traps.push(Trap { m_id: id, m_plane: plane, m_hold: hold });
    }

    // true inside an open dialog or popup
    pub(crate) fn trapped(&self) -> bool { !self.m_backs.is_empty() }

    // true when a dialog or popup lies above a plane, one that shuts this frame still counts
    pub(crate) fn covers(&self, plane: Plane) -> bool {
        self.top().map(|trap| trap.m_plane).max(self.m_above).is_some_and(|above| above > plane)
    }

    // true once for a widget the keyboard just reached
    pub(crate) fn takeReveal(&mut self, id: Id) -> bool { self.m_reveal.take_if(|asked| *asked == id).is_some() }

    fn top(&self) -> Option<Trap> { self.m_traps.iter().copied().max_by_key(|trap| trap.m_plane) }

    pub(crate) fn rows(&self) -> bool { self.top().is_some_and(|trap| trap.m_hold == Hold::Rows) }

    fn holds(&self, id: Id, floor: Plane) -> bool {
        self.m_order.iter().any(|(known, plane)| *known == id && *plane >= floor)
    }

    // moves focus into surfaces that opened this frame and back out of closed ones, true when it moved
    pub(crate) fn settle(&mut self, texts: &FxHashSet<Id>) -> bool {
        let before: Option<Id> = self.m_id;
        while let Some(back) = self.m_backs.pop_if(|back| !self.m_traps.iter().any(|trap| trap.m_id == back.m_trap)) {
            let elsewhere: bool = self.m_id.is_some_and(|id| self.holds(id, Plane::default()));
            if !elsewhere {
                self.set(back.m_id, back.m_visible);
            }
        }

        self.m_traps.sort_by_key(|trap| trap.m_plane);

        for index in 0..self.m_traps.len() {
            let trap: Trap = self.m_traps[index];
            if self.m_backs.iter().any(|back| back.m_trap == trap.m_id) {
                continue;
            }

            let inside: bool = self.m_id.is_some_and(|id| self.holds(id, trap.m_plane));
            let (id, visible): (Option<Id>, bool) = if inside {
                self.m_last
            } else {
                (self.m_id, self.m_visible)
            };
            self.m_backs.push(Back { m_trap: trap.m_id, m_id: id, m_visible: visible });

            if !inside {
                self.set(self.first(trap, visible, texts), true);
            }
        }
        self.m_id != before
    }

    // the widget a surface starts on, rows only when the keyboard opened it
    fn first(&self, trap: Trap, keyed: bool, texts: &FxHashSet<Id>) -> Option<Id> {
        let mut inside = self.m_order.iter().filter(|(_, plane)| *plane >= trap.m_plane).map(|(id, _)| *id);
        match trap.m_hold {
            Hold::Form => inside.find(|id| texts.contains(id)),
            Hold::Rows => inside.next().filter(|_| keyed),
            Hold::Page => None,
        }
    }

    // moves to the next widget in tab order on the surface that holds the keyboard
    pub(crate) fn advance(&mut self, backwards: bool) {
        let floor: Plane = self.top().map_or(Plane::default(), |trap| trap.m_plane);
        let order: Vec<Id> = self.m_order.iter().filter(|(_, plane)| *plane >= floor).map(|(id, _)| *id).collect();
        let next: Option<Id> = step(&order, self.m_id, self.m_place, backwards);
        self.set(next, true);
    }

    // closes the frame and drops focus from a widget that was not drawn
    pub(crate) fn finish(&mut self) {
        if !self.m_seen {
            self.m_id = None;
            self.m_visible = false;
        }
        self.m_seen = false;
        self.m_last = (self.m_id, self.m_visible);
        self.m_above = self.top().map(|trap| trap.m_plane);

        self.m_order.clear();

        self.m_traps.clear();
    }
}

// the next id in tab order from the current one, wrapping at both ends, a widget that is gone leaves its place
fn step(order: &[Id], current: Option<Id>, place: Option<usize>, backwards: bool) -> Option<Id> {
    let count: usize = order.len();
    if count == 0 {
        return None;
    }

    let index: Option<usize> = current.and_then(|id| order.iter().position(|known| *known == id));
    let next: usize = match (index, place, backwards) {
        (None, Some(place), false) => place % count,
        (None, Some(place), true) => (place.min(count) + count - 1) % count,
        (None, None, false) => 0,
        (None, None, true) => count - 1,
        (Some(index), _, false) => (index + 1) % count,
        (Some(index), _, true) => (index + count - 1) % count,
    };
    Some(order[next])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::Layer;

    const PAGE: Plane = Plane { m_layer: Layer::Background, m_depth: 0 };
    const OVER: Plane = Plane { m_layer: Layer::Modals, m_depth: 0 };

    fn ids() -> [Id; 3] { [Id::new("first"), Id::new("second"), Id::new("third")] }

    fn frame(focus: &mut Focus, dialog: bool, texts: &FxHashSet<Id>) {
        let [first, second, third]: [Id; 3] = ids();
        focus.register(first, PAGE);
        if dialog {
            focus.trap(Id::new("dialog"), OVER, Hold::Form);
            focus.register(second, OVER);
            focus.register(third, OVER);
        }
        focus.settle(texts);
    }

    #[test]
    fn stepWrapsBothWays() {
        let order: [Id; 3] = ids();
        assert_eq!(step(&order, Some(order[2]), None, false), Some(order[0]));
        assert_eq!(step(&order, Some(order[0]), None, true), Some(order[2]));
        assert_eq!(step(&order, None, None, false), Some(order[0]));
        assert_eq!(step(&[], None, None, false), None);
    }

    #[test]
    fn stepGoesOnFromAWidgetThatIsGone() {
        let order: [Id; 3] = ids();
        assert_eq!(step(&order, None, Some(1), false), Some(order[1]));
        assert_eq!(step(&order, None, Some(1), true), Some(order[0]));
        assert_eq!(step(&order, None, Some(3), false), Some(order[0]));
    }

    #[test]
    fn focusDropsWhenItsWidgetIsGone() {
        let mut focus: Focus = Focus::default();
        focus.set(Some(ids()[0]), true);
        focus.finish();

        assert_eq!(focus.m_id, Some(ids()[0]));

        focus.finish();

        assert_eq!(focus.m_id, None);
    }

    #[test]
    fn aDialogKeepsFocusAndGivesItBack() {
        let [first, second, third]: [Id; 3] = ids();
        let none: FxHashSet<Id> = FxHashSet::default();
        let mut focus: Focus = Focus::default();
        focus.set(Some(first), true);

        frame(&mut focus, true, &none);

        assert_eq!(focus.m_id, None);

        focus.advance(true);

        assert_eq!(focus.m_id, Some(third));

        focus.advance(false);

        assert_eq!(focus.m_id, Some(second));

        focus.finish();

        frame(&mut focus, false, &none);

        assert_eq!(focus.m_id, Some(first));
    }

    #[test]
    fn aDialogCoversThePageUntilTheFrameAfterItShuts() {
        let none: FxHashSet<Id> = FxHashSet::default();
        let mut focus: Focus = Focus::default();

        assert!(!focus.covers(PAGE));

        frame(&mut focus, true, &none);
        focus.finish();

        assert!(focus.covers(PAGE) && !focus.covers(OVER));

        frame(&mut focus, false, &none);

        assert!(focus.covers(PAGE));

        focus.finish();

        assert!(!focus.covers(PAGE));
    }

    #[test]
    fn aDialogStartsOnItsTextField() {
        let third: Id = ids()[2];
        let mut focus: Focus = Focus::default();
        frame(&mut focus, true, &FxHashSet::from_iter([third]));

        assert_eq!(focus.m_id, Some(third));
    }
}
