use std::hash::{Hash, Hasher};

// fnv 1a so ids stay the same across runs
mod fnv {
    pub const OFFSET: u64 = 0xCBF29CE484222325;
    pub const PRIME: u64 = 0x100000001B3;
}

struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 { self.0 }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(fnv::PRIME);
        }
    }
}

// a widget or scope key hashed from its parent id and its own key
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(u64);

impl Id {
    pub const ROOT: Self = Self(fnv::OFFSET);

    pub fn new(key: impl Hash) -> Self { Self::ROOT.with(key) }

    pub fn with(self, key: impl Hash) -> Self {
        let mut hasher: Fnv = Fnv(fnv::OFFSET);
        hasher.write_u64(self.0);

        key.hash(&mut hasher);
        Self(hasher.finish())
    }

    pub fn value(self) -> u64 { self.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASHED_A: u64 = 0xAF63DC4C8601EC8C;

    #[test]
    fn idsDependOnParentAndKey() {
        let parent: Id = Id::new("panel");
        assert_eq!(parent.with("save"), Id::new("panel").with("save"));

        assert_ne!(parent.with("save"), Id::new("other").with("save"));
        assert_ne!(parent.with("save"), parent.with("load"));
        assert_ne!(parent.with(1u32), parent);
    }

    #[test]
    fn hashingIsStable() {
        let mut hasher: Fnv = Fnv(fnv::OFFSET);
        hasher.write(b"a");

        assert_eq!(hasher.finish(), HASHED_A);
    }
}
