use super::Id;
use std::any::{Any, TypeId};
use trellis_core::FxHashMap;

struct Entry {
    m_value: Box<dyn Any>,
    m_touched: u64,
}

// widget state kept between frames, keyed by id and type, dropped once a widget stops showing
#[derive(Default)]
pub struct Storage {
    m_entries: FxHashMap<(Id, TypeId), Entry>,
    m_frame: u64,
}

impl Storage {
    pub fn new() -> Self { Self::default() }

    #[expect(clippy::len_without_is_empty, reason = "the house style names it empty")]
    pub fn len(&self) -> usize { self.m_entries.len() }

    pub fn empty(&self) -> bool { self.m_entries.is_empty() }

    // the frames swept so far
    pub fn frame(&self) -> u64 { self.m_frame }

    pub fn get<T: Default + 'static>(&mut self, id: Id) -> &mut T { self.getOr(id, T::default) }

    // the entry under the id, made by the closure the first time
    pub fn getOr<T: 'static>(&mut self, id: Id, make: impl FnOnce() -> T) -> &mut T {
        let frame: u64 = self.m_frame;
        let entry: &mut Entry = self
            .m_entries
            .entry((id, TypeId::of::<T>()))
            .or_insert_with(|| Entry { m_value: Box::new(make()), m_touched: frame });
        entry.m_touched = frame;
        match entry.m_value.downcast_mut::<T>() {
            Some(value) => value,
            None => unreachable!("storage entries are keyed by their own type"),
        }
    }

    pub fn peek<T: 'static>(&self, id: Id) -> Option<&T> {
        self.m_entries.get(&(id, TypeId::of::<T>())).and_then(|entry| entry.m_value.downcast_ref::<T>())
    }

    pub fn remove<T: 'static>(&mut self, id: Id) { self.m_entries.remove(&(id, TypeId::of::<T>())); }

    // ends a frame and drops what was not read for the given number of frames
    pub fn sweep(&mut self, keep: u64) {
        let frame: u64 = self.m_frame;
        self.m_entries.retain(|_, entry| frame - entry.m_touched < keep);

        self.m_frame += 1;
    }

    // ends a frame of a store that outlives hidden widgets, past the limit the entries read longest ago go
    pub fn trim(&mut self, limit: usize) {
        self.m_frame += 1;

        if self.m_entries.len() <= limit {
            return;
        }

        let mut touched: Vec<u64> = self.m_entries.values().map(|entry| entry.m_touched).collect();
        touched.sort_unstable();

        let cut: u64 = touched[touched.len() - limit];
        self.m_entries.retain(|_, entry| entry.m_touched >= cut);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typesUnderOneIdStayApart() {
        let mut storage: Storage = Storage::new();
        *storage.get::<u32>(Id::ROOT) = 7;
        *storage.get::<bool>(Id::ROOT) = true;

        assert_eq!(*storage.get::<u32>(Id::ROOT), 7);
        assert_eq!(storage.peek::<bool>(Id::ROOT), Some(&true));
        assert_eq!(storage.len(), 2);
    }

    #[test]
    fn untouchedEntriesDropAfterTheirFrames() {
        let mut storage: Storage = Storage::new();
        let (kept, dropped): (Id, Id) = (Id::new("kept"), Id::new("dropped"));
        *storage.get::<u32>(kept) = 1;
        *storage.get::<u32>(dropped) = 1;
        for _ in 0..3 {
            storage.get::<u32>(kept);
            storage.sweep(2);
        }
        assert_eq!(storage.peek::<u32>(kept), Some(&1));
        assert_eq!(storage.peek::<u32>(dropped), None);
    }

    #[test]
    fn trimDropsTheEntriesReadLongestAgo() {
        let mut storage: Storage = Storage::new();
        for key in 0u32..4 {
            *storage.get::<u32>(Id::new(key)) = key;

            storage.trim(8);
        }

        storage.trim(2);

        assert_eq!(storage.len(), 2);
        assert_eq!(storage.peek::<u32>(Id::new(0u32)), None);
        assert_eq!(storage.peek::<u32>(Id::new(3u32)), Some(&3));
    }
}
