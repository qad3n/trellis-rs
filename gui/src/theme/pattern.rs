use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

mod layout {
    pub const SIDE: usize = 16;
    // two bits per cell
    pub const BITS: usize = 2;
    pub const MASK: u32 = 0b11;
}

pub const SHADES: usize = 1 << layout::BITS;

// a small grid of colour indices written as rows of digits
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Pattern {
    m_rows: [u32; layout::SIDE],
    m_width: u8,
    m_height: u8,
}

impl Pattern {
    pub fn width(&self) -> usize { usize::from(self.m_width) }

    pub fn height(&self) -> usize { usize::from(self.m_height) }

    pub fn empty(&self) -> bool { self.m_height == 0 }

    // wraps past either end
    pub fn cell(&self, x: usize, y: usize) -> usize {
        if self.empty() {
            return 0;
        }

        let shift: usize = x % self.width() * layout::BITS;
        ((self.m_rows[y % self.height()] >> shift) & layout::MASK) as usize
    }

    // colours the grid needs
    pub fn shades(&self) -> usize {
        let cells = (0..self.height()).flat_map(|y| (0..self.width()).map(move |x| (x, y)));
        cells.map(|(x, y)| self.cell(x, y) + 1).max().unwrap_or(0)
    }

    pub fn parse(rows: &[&str]) -> Option<Self> {
        let width: usize = rows.first().map_or(0, |row| row.len());
        let fits: bool = rows.len() <= layout::SIDE && width <= layout::SIDE;
        let even: bool = rows.iter().all(|row| !row.is_empty() && row.len() == width);
        if !fits || !even {
            return None;
        }

        let mut pattern: Self = Self { m_width: width as u8, m_height: rows.len() as u8, ..Self::default() };
        for (packed, row) in pattern.m_rows.iter_mut().zip(rows) {
            for (x, digit) in row.chars().enumerate() {
                *packed |= digit.to_digit(SHADES as u32)? << (x * layout::BITS);
            }
        }
        Some(pattern)
    }

    fn rows(&self) -> impl Iterator<Item = String> {
        (0..self.height()).map(|y| (0..self.width()).map(|x| self.cell(x, y).to_string()).collect())
    }
}

impl Serialize for Pattern {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> { serializer.collect_seq(self.rows()) }
}

impl<'de> Deserialize<'de> for Pattern {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let rows: Vec<String> = Vec::deserialize(deserializer)?;
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        Self::parse(&rows).ok_or_else(|| {
            let (side, last): (usize, usize) = (layout::SIDE, SHADES - 1);
            D::Error::custom(format!("pattern rows must be equal runs of digits 0 to {last} up to {side} by {side}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cellsWrapAroundTheGrid() {
        let pattern: Pattern = Pattern::parse(&["012", "300"]).unwrap();
        assert_eq!((pattern.width(), pattern.height(), pattern.shades()), (3, 2, 4));
        assert_eq!([pattern.cell(1, 0), pattern.cell(4, 2), pattern.cell(0, 1)], [1, 1, 3]);
        assert_eq!(pattern.rows().collect::<Vec<String>>(), ["012", "300"]);
    }

    #[test]
    fn unevenOrStrangeRowsAreRefused() {
        assert!(Pattern::parse(&["01", "0"]).is_none());
        assert!(Pattern::parse(&["04"]).is_none());
        assert!(Pattern::parse(&[""]).is_none());
        assert!(Pattern::parse(&["0"; 17]).is_none());

        assert_eq!(Pattern::parse(&[]), Some(Pattern::default()));
    }
}
