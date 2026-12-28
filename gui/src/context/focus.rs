use super::Id;

// keyboard focus and the tab order widgets registered in this frame
#[derive(Debug, Default)]
pub(crate) struct Focus {
    pub(crate) m_id: Option<Id>,
    pub(crate) m_visible: bool,
    pub(crate) m_order: Vec<Id>,
    m_seen: bool,
}

impl Focus {
    pub(crate) fn register(&mut self, id: Id) {
        self.m_order.push(id);
        if self.m_id == Some(id) {
            self.m_seen = true;
        }
    }

    pub(crate) fn set(&mut self, id: Option<Id>, visible: bool) {
        self.m_id = id;
        self.m_visible = visible && id.is_some();
        self.m_seen = id.is_some();
    }

    // closes the frame and drops focus from a widget that was not drawn
    pub(crate) fn finish(&mut self) {
        if !self.m_seen {
            self.m_id = None;
            self.m_visible = false;
        }
        self.m_seen = false;

        self.m_order.clear();
    }
}

// the next id in tab order from the current one, wrapping at both ends
pub(crate) fn step(order: &[Id], current: Option<Id>, backwards: bool) -> Option<Id> {
    let count: usize = order.len();
    if count == 0 {
        return None;
    }

    let index: Option<usize> = current.and_then(|id| order.iter().position(|known| *known == id));
    let next: usize = match (index, backwards) {
        (None, false) => 0,
        (None, true) => count - 1,
        (Some(index), false) => (index + 1) % count,
        (Some(index), true) => (index + count - 1) % count,
    };
    Some(order[next])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabWrapsBothWays() {
        let order: [Id; 3] = [Id::new(0u8), Id::new(1u8), Id::new(2u8)];
        assert_eq!(step(&order, None, false), Some(order[0]));
        assert_eq!(step(&order, None, true), Some(order[2]));
        assert_eq!(step(&order, Some(order[2]), false), Some(order[0]));
        assert_eq!(step(&order, Some(order[0]), true), Some(order[2]));
        assert_eq!(step(&[], None, false), None);
    }

    #[test]
    fn focusOnAWidgetThatVanishedIsDropped() {
        let mut focus: Focus = Focus { m_id: Some(Id::new("gone")), ..Focus::default() };
        focus.register(Id::new("other"));
        focus.finish();

        assert_eq!((focus.m_id, focus.m_visible), (None, false));
    }
}
