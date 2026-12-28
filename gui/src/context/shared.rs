use crate::motion::Prefs;
use crate::pictures::Pictures;
use crate::text::FontSet;
use crate::theme::Theme;
use std::cell::RefCell;
use std::rc::Rc;

// what every window of one app shares, given to each new window's gui
#[derive(Clone)]
pub struct Shared {
    pub(crate) m_fonts: Rc<RefCell<FontSet>>,
    pub(crate) m_common: Rc<RefCell<Common>>,
}

impl Shared {
    pub fn new(fonts: Rc<RefCell<FontSet>>) -> Self { Self { m_fonts: fonts, m_common: Rc::default() } }
}

// the project pictures, motion preferences, interface zoom and the latest theme any window set
pub(crate) struct Common {
    pub(crate) m_pictures: Pictures,
    pub(crate) m_prefs: Prefs,
    pub(crate) m_zoom: f32,
    m_theme: Option<Theme>,
    m_stamp: u64,
}

impl Default for Common {
    fn default() -> Self {
        Self { m_pictures: Pictures::default(), m_prefs: Prefs::default(), m_zoom: 1.0, m_theme: None, m_stamp: 0 }
    }
}

impl Common {
    // keeps the theme for every window and returns the stamp the setter now holds
    pub(crate) fn publish(&mut self, theme: Theme) -> u64 {
        self.m_stamp += 1;
        self.m_theme = Some(theme);
        self.m_stamp
    }

    // the shared theme and its stamp when a window holds an older one
    pub(crate) fn newer(&self, stamp: u64) -> Option<(u64, Theme)> {
        if self.m_stamp == stamp {
            return None;
        }

        self.m_theme.map(|theme| (self.m_stamp, theme))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aPublishedThemeReachesOlderStampsOnce() {
        let mut common: Common = Common::default();
        assert!(common.newer(0).is_none());

        let stamp: u64 = common.publish(Theme::default());
        assert!(common.newer(stamp).is_none());

        assert_eq!(common.newer(0).map(|(seen, _)| seen), Some(stamp));
    }
}
