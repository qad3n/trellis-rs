use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::ops::Deref;

// a short list a theme holds by value
#[derive(Clone, Copy, Debug)]
pub struct Few<T, const N: usize> {
    m_items: [T; N],
    m_count: usize,
}

impl<T: Copy + Default, const N: usize> Few<T, N> {
    // none past the capacity
    pub fn new(items: &[T]) -> Option<Self> {
        let mut few: Self = Self::default();
        few.m_items.get_mut(..items.len())?.copy_from_slice(items);

        few.m_count = items.len();
        Some(few)
    }
}

impl<T: Copy + Default, const N: usize> Default for Few<T, N> {
    fn default() -> Self { Self { m_items: [T::default(); N], m_count: 0 } }
}

impl<T, const N: usize> Deref for Few<T, N> {
    type Target = [T];

    fn deref(&self) -> &[T] { &self.m_items[..self.m_count] }
}

impl<T: PartialEq, const N: usize> PartialEq for Few<T, N> {
    fn eq(&self, other: &Self) -> bool { **self == **other }
}

impl<T: Serialize, const N: usize> Serialize for Few<T, N> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> { serializer.collect_seq(self.iter()) }
}

impl<'de, T: Copy + Default + Deserialize<'de>, const N: usize> Deserialize<'de> for Few<T, N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let items: Vec<T> = Vec::deserialize(deserializer)?;
        Self::new(&items).ok_or_else(|| D::Error::custom(format!("{} entries, the most is {N}", items.len())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aListPastItsCapacityIsRefused() {
        assert_eq!(Few::<u8, 2>::new(&[4, 5]).as_deref(), Some([4, 5].as_slice()));

        assert!(Few::<u8, 2>::new(&[4, 5, 6]).is_none());
    }
}
