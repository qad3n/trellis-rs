// when a feature with a key is on
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyMode {
    #[default]
    Always,
    Hold,
    Toggle,
    Release,
}

struct ModeRow {
    m_mode: KeyMode,
    m_label: &'static str,
    m_tip: &'static str,
}

// host stores place in this list, append only
const ROWS: [ModeRow; 4] = [
    ModeRow {
        m_mode: KeyMode::Always,
        m_label: "Always on",
        m_tip: "Always on, the key does nothing. Click to bind a key, right click to choose when it is on.",
    },
    ModeRow {
        m_mode: KeyMode::Hold,
        m_label: "On hotkey",
        m_tip: "On while the key is held. Click to bind a key, right click to choose when it is on.",
    },
    ModeRow {
        m_mode: KeyMode::Toggle,
        m_label: "Toggle",
        m_tip: "The key turns it on and off. Click to bind a key, right click to choose when it is on.",
    },
    ModeRow {
        m_mode: KeyMode::Release,
        m_label: "Off hotkey",
        m_tip: "Off while the key is held. Click to bind a key, right click to choose when it is on.",
    },
];

impl KeyMode {
    pub fn all() -> impl Iterator<Item = Self> { ROWS.iter().map(|row| row.m_mode) }

    pub fn at(index: usize) -> Option<Self> { ROWS.get(index).map(|row| row.m_mode) }

    pub fn index(self) -> usize { self as usize }

    pub fn label(self) -> &'static str { self.row().m_label }

    pub(crate) fn tip(self) -> &'static str { self.row().m_tip }

    fn row(self) -> &'static ModeRow { &ROWS[self.index()] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modesKeepTheirPlace() {
        for (index, mode) in KeyMode::all().enumerate() {
            assert_eq!((mode.index(), KeyMode::at(index)), (index, Some(mode)));
        }
        assert_eq!(KeyMode::at(ROWS.len()), None);
    }
}
