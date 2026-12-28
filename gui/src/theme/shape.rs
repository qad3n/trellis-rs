use serde::{Deserialize, Serialize};
use trellis_core::math::Rect;

// how a check box shows that it is on
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckMark {
    #[default]
    Fill,
    Tick,
    // knob that slides across a wide slot
    Switch,
}

// where the accent bar of an open tab sits
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabMark {
    #[default]
    Under,
    Over,
    Hidden,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeaderShape {
    // wash with an accent rule below
    #[default]
    Band,
    // text with a thin line below
    Rule,
    // capitals with a line after them
    Tactical,
    Plain,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThumbShape {
    #[default]
    Round,
    Square,
}

impl TabMark {
    pub(crate) fn bar(self, cell: Rect, thickness: f32) -> Option<Rect> {
        let top: f32 = match self {
            Self::Under => cell.bottom() - thickness,
            Self::Over => cell.y,
            Self::Hidden => return None,
        };
        Some(Rect::new(cell.x, top, cell.w, thickness))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theTabBarSitsOnTheChosenEdge() {
        let cell: Rect = Rect::new(10.0, 20.0, 80.0, 30.0);
        assert_eq!(TabMark::Under.bar(cell, 2.0), Some(Rect::new(10.0, 48.0, 80.0, 2.0)));
        assert_eq!(TabMark::Over.bar(cell, 2.0), Some(Rect::new(10.0, 20.0, 80.0, 2.0)));
        assert_eq!(TabMark::Hidden.bar(cell, 2.0), None);
    }
}
