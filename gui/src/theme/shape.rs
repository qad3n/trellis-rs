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
    // flat title bar
    #[default]
    Band,
    // text with a thin line below
    Rule,
    // capitals with a line after them
    Tactical,
    // text with a line after it, as in a titled box
    Line,
    Plain,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThumbShape {
    #[default]
    Round,
    Square,
    // fill runs to value with no thumb
    None,
}

// where a slider shows its value
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValuePlace {
    #[default]
    Beside,
    // centred on end of fill
    End,
}

// where the label of a control row goes
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LabelPlace {
    #[default]
    Beside,
    Above,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListMark {
    #[default]
    Chevron,
    Triangle,
}

// how menu tabs show open one
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RailMark {
    #[default]
    Whole,
    // strip opens so tab joins page
    Join,
}

// label of a rail tab with an icon
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RailLabel {
    #[default]
    Beside,
    // shown as tip
    Hidden,
}

// how a list of many choices shows chosen rows
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Chosen {
    #[default]
    Tick,
    // bold accent text
    Ink,
}

// how a key bind shows its key
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyShape {
    #[default]
    Box,
    // plain text such as [F5] at row end
    Brackets,
}

// how small arrows draw
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrowShape {
    #[default]
    Open,
    Solid,
}

// what marks the picked spot of a colour picker
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PickMark {
    #[default]
    Cross,
    Box,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RailText {
    #[default]
    Start,
    Center,
}

// where the title of a box goes
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitlePlace {
    // header row over content
    #[default]
    Above,
    // on top border line
    Border,
    // bar across box top
    Bar,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Corners {
    #[default]
    All,
    Top,
}

// dark edge behind text
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relief {
    #[default]
    None,
    // one line down and right
    Shadow,
    // one line to every side
    Outline,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Columns {
    #[default]
    Ragged,
    // last block of a column reaches view foot
    Filled,
}

impl Relief {
    pub(crate) fn offsets(self) -> &'static [[f32; 2]] {
        match self {
            Self::None => &[],
            Self::Shadow => &[[1.0, 1.0]],
            Self::Outline => &[[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]],
        }
    }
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
