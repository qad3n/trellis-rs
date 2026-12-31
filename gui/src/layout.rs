use crate::context::Id;
use crate::paint::grid::roundHalfUp;
use crate::theme::Space;
use trellis_core::Vec2;
use trellis_core::math::Rect;

// width a sideways scrolling region offers so content sets its own width
pub(crate) const WIDE: f32 = 100000.0;
// the least width a fill item with content keeps in a row before the row wraps
const FILL_LEAST: f32 = 64.0;
// half a pixel keeps rounding from breaking a row that fits exactly
const SLACK: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    pub fn main(self, size: Vec2) -> f32 {
        match self {
            Self::Horizontal => size.x,
            Self::Vertical => size.y,
        }
    }

    pub fn cross(self, size: Vec2) -> f32 {
        match self {
            Self::Horizontal => size.y,
            Self::Vertical => size.x,
        }
    }

    pub fn vec(self, main: f32, cross: f32) -> Vec2 {
        match self {
            Self::Horizontal => Vec2::new(main, cross),
            Self::Vertical => Vec2::new(cross, main),
        }
    }
}

// where an item sits across the stack, stretch fills the whole cross extent
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
    Stretch,
}

// how much of the stack's main axis an item takes, parts share what fixed items leave
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Size {
    #[default]
    Auto,
    Fixed(f32),
    Fill,
    Part(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stack {
    pub m_axis: Axis,
    pub m_gap: Space,
    pub m_padding: Space,
    pub m_align: Align,
}

impl Stack {
    pub const fn vertical() -> Self {
        Self { m_axis: Axis::Vertical, m_gap: Space::Snug, m_padding: Space::None, m_align: Align::Stretch }
    }

    pub const fn horizontal() -> Self {
        Self { m_axis: Axis::Horizontal, m_gap: Space::Sm, m_padding: Space::None, m_align: Align::Center }
    }

    pub const fn withGap(mut self, gap: Space) -> Self {
        self.m_gap = gap;
        self
    }

    pub const fn withPadding(mut self, padding: Space) -> Self {
        self.m_padding = padding;
        self
    }

    pub const fn withAlign(mut self, align: Align) -> Self {
        self.m_align = align;
        self
    }
}

// what a region measured last frame so fill items and rows can size before their content runs
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Memory {
    pub(crate) m_fixed: f32,
    pub(crate) m_parts: f32,
    pub(crate) m_cross: f32,
    pub(crate) m_label: f32,
    // what a row's items asked for on one line, unclamped, so the row knows to wrap before it runs past its end
    pub(crate) m_want: f32,
    pub(crate) m_line: f32,
}

// the lines of a row that breaks onto more lines once its items stop fitting on one
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wrap {
    m_line: f32,
    m_top: f32,
    m_widest: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Grid {
    m_columns: usize,
    m_width: f32,
    m_column: usize,
    m_top: f32,
    m_height: f32,
}

// one open stack or grid that hands out rects in order
#[derive(Clone, Debug)]
pub(crate) struct Region {
    pub(crate) m_id: Id,
    pub(crate) m_rect: Rect,
    pub(crate) m_next: Size,
    pub(crate) m_label: f32,
    pub(crate) m_form: bool,
    // the least height the first line of text takes, so a plain value in a form field centres on its label
    pub(crate) m_lead: f32,
    // text stays on one line and is cut
    pub(crate) m_single: bool,
    // room check boxes hang into
    pub(crate) m_hang: f32,
    // controls leave room at row end
    pub(crate) m_trim: bool,
    m_indent: f32,
    m_axis: Axis,
    m_gap: f32,
    // device pixels per unit
    m_scale: f32,
    m_align: Align,
    m_cross: f32,
    // the height a row keeps however short its items are
    m_least: f32,
    m_cursor: f32,
    m_count: u32,
    m_used: f32,
    m_fixed: f32,
    m_parts: f32,
    m_memory: Memory,
    m_grid: Option<Grid>,
    m_wrap: Option<Wrap>,
    // a vertical stack inside sideways scrolling has no width to fill so it grows to its widest item
    m_sideways: bool,
    m_want: f32,
    m_line: f32,
    m_items: u32,
}

// rect grown by hang and side reach
pub(crate) fn around(rect: Rect, hang: f32, reach: f32) -> Rect {
    Rect::new(rect.x - hang - reach, rect.y, rect.w + hang + reach * 2.0, rect.h)
}

impl Region {
    // the widest across any item asked for
    pub(crate) fn asked(&self) -> f32 { self.m_line }

    // the height the next text line stretches to, only the first item of a field takes it
    pub(crate) fn lead(&self) -> f32 { if self.m_count == 0 { self.m_lead } else { 0.0 } }

    // cross is the known extent across the stack, a vertical stack always knows its width
    pub(crate) fn new(
        id: Id,
        rect: Rect,
        axis: Axis,
        gap: f32,
        align: Align,
        cross: Option<f32>,
        memory: Memory,
    ) -> Self {
        // anything opened inside the sideways room keeps most of it after insets and cursors
        let sideways: bool = cross.is_none() && axis == Axis::Vertical && rect.w >= WIDE / 2.0;
        let cross: f32 = match (cross, axis) {
            (Some(cross), _) => cross,
            (None, Axis::Vertical) if !sideways => rect.w,
            (None, _) => memory.m_cross,
        };
        // a row that asked for more than its width last frame moves what does not fit onto new lines
        let overflows: bool = axis == Axis::Horizontal && memory.m_want > rect.w + SLACK;
        let mut region: Self = Self {
            m_id: id,
            m_rect: rect,
            m_next: Size::Auto,
            m_label: 0.0,
            m_form: false,
            m_lead: 0.0,
            m_single: false,
            m_hang: 0.0,
            m_trim: false,
            m_indent: 0.0,
            m_axis: axis,
            m_gap: gap,
            m_scale: 0.0,
            m_align: align,
            m_cross: cross,
            m_least: 0.0,
            m_cursor: 0.0,
            m_count: 0,
            m_used: 0.0,
            m_fixed: 0.0,
            m_parts: 0.0,
            m_memory: memory,
            m_grid: None,
            m_wrap: None,
            m_sideways: sideways,
            m_want: 0.0,
            m_line: 0.0,
            m_items: 0,
        };
        // a known cross extent holds every line of a wrapped row so each line is only as tall as its tallest item
        if overflows {
            region.m_cross = memory.m_line;
            region.m_wrap = Some(Wrap { m_line: memory.m_line, m_top: 0.0, m_widest: 0.0 });
        }
        region
    }

    pub(crate) fn grid(id: Id, rect: Rect, columns: usize, gap: f32, memory: Memory) -> Self {
        let columns: usize = columns.max(1);
        let width: f32 = split(rect.w, &vec![Size::Fill; columns], gap).first().copied().unwrap_or(rect.w);
        let mut region: Self = Self::new(id, rect, Axis::Vertical, gap, Align::Stretch, None, memory);
        region.m_grid = Some(Grid { m_columns: columns, m_width: width, m_column: 0, m_top: 0.0, m_height: 0.0 });
        region
    }

    // a row whose lines are one line tall each, fill items shrink to nothing once they no longer fit
    pub(crate) fn wrap(id: Id, rect: Rect, gap: f32, line: f32, memory: Memory) -> Self {
        let mut region: Self = Self::new(id, rect, Axis::Horizontal, gap, Align::Center, Some(line), memory);
        region.m_wrap = Some(Wrap { m_line: line, m_top: 0.0, m_widest: 0.0 });
        region.withLeast(line)
    }

    // a row that centres its items on a line at least this tall reports that height
    pub(crate) fn withLeast(mut self, least: f32) -> Self {
        self.m_least = least;

        if let Some(wrap) = &mut self.m_wrap {
            wrap.m_line = wrap.m_line.max(least);
            self.m_cross = wrap.m_line;
        }
        self
    }

    // move rows in and keep room left
    pub(crate) fn indent(&mut self, by: f32) {
        let by: f32 = by.min(self.m_rect.w);
        self.m_rect = self.m_rect.splitLeft(by).1;
        self.m_hang = by;
        self.m_indent = by;

        if self.m_axis == Axis::Vertical && !self.m_sideways {
            self.m_cross = self.m_rect.w;
        }
    }

    // pass room left of rows on
    pub(crate) fn hung(mut self, hang: f32) -> Self {
        self.m_hang = hang;

        if let Some(grid) = &mut self.m_grid {
            let sizes: Vec<Size> = vec![Size::Fill; grid.m_columns];
            grid.m_width = split(self.m_rect.w, &sizes, self.m_gap + hang).first().copied().unwrap_or(self.m_rect.w);
        }
        self
    }

    // item of full width keeps room at row end
    pub(crate) fn trims(&self, item: Rect) -> bool {
        self.m_trim && self.m_grid.is_none() && (item.w - self.m_rect.w).abs() < SLACK
    }

    pub(crate) fn cross(&self) -> f32 { self.m_cross }

    // returns the extent before
    pub(crate) fn setCross(&mut self, cross: f32) -> f32 { std::mem::replace(&mut self.m_cross, cross) }

    // take back room left of rows
    pub(crate) fn outdent(&mut self, reach: f32) {
        self.m_rect = around(self.m_rect, self.m_hang, reach);
        self.m_hang = 0.0;
    }

    // room left of first item on line
    pub(crate) fn hang(&self, item: Rect) -> f32 {
        if self.m_grid.is_some() || (item.x - self.m_rect.x).abs() < SLACK {
            self.m_hang
        } else {
            0.0
        }
    }

    // rows start and end on whole device pixels
    pub(crate) fn fitted(mut self, scale: f32) -> Self {
        self.m_scale = scale;
        self.m_gap = self.whole(self.m_gap);
        self
    }

    // equal rows get equal pixels
    fn whole(&self, length: f32) -> f32 {
        if self.m_scale > 0.0 && self.m_axis == Axis::Vertical {
            roundHalfUp(length * self.m_scale) / self.m_scale
        } else {
            length
        }
    }

    pub(crate) fn axis(&self) -> Axis { self.m_axis }

    // a row whose items asked for more than its width and so broke onto more lines
    pub(crate) fn overflowed(&self) -> bool {
        self.m_axis == Axis::Horizontal && self.m_memory.m_want > self.m_rect.w + SLACK
    }

    pub(crate) fn align(&self) -> Align { self.m_align }

    pub(crate) fn gap(&self) -> f32 { self.m_gap }

    pub(crate) fn memory(&self) -> Memory { self.m_memory }

    // the whole line width of a wrapping row, an item narrower than it moves down instead of squeezing
    pub(crate) fn line(&self) -> Option<f32> { self.m_wrap.map(|_| self.available()) }

    // breaks a wrapping row before a child scope opens when the child's last width no longer fits the line
    pub(crate) fn reserve(&mut self, main: f32) {
        if self.m_wrap.is_some() {
            self.breakLine(main.min(self.available()));
        }
    }

    // the extent across the stack, or the item's own when a row has not measured yet
    fn crossExtent(&self, desired: f32) -> f32 {
        if self.m_sideways {
            return self.m_cross.max(desired);
        }

        if self.m_cross > 0.0 {
            self.m_cross
        } else {
            desired
        }
    }

    fn start(&self) -> f32 {
        self.whole(if self.m_count > 0 {
            self.m_cursor + self.m_gap
        } else {
            self.m_cursor
        })
    }

    fn available(&self) -> f32 { self.m_axis.main(self.m_rect.size()) }

    fn mainSize(&self, size: Size, desired: f32) -> f32 {
        let part: f32 = match size {
            Size::Auto => return desired,
            Size::Fixed(value) => return value,
            Size::Fill => 1.0,
            Size::Part(part) => part,
        };
        if self.m_memory.m_parts > 0.0 {
            share(self.available(), self.m_memory.m_fixed, self.m_memory.m_parts, part)
        } else {
            (self.available() - self.start()).max(0.0)
        }
    }

    fn top(&self) -> f32 { self.m_wrap.map_or(0.0, |wrap| wrap.m_top) }

    fn rect(&self, main: f32, cross: f32, mainSize: f32, crossSize: f32) -> Rect {
        let origin: Vec2 = self.m_rect.pos() + self.m_axis.vec(main, cross + self.top());
        Rect::fromPosSize(origin, self.m_axis.vec(mainSize, crossSize))
    }

    // where a child scope opens, an auto child gets everything left on the main axis
    pub(crate) fn peek(&self, size: Size) -> Rect {
        if let Some(grid) = &self.m_grid {
            let x: f32 = grid.m_column as f32 * (grid.m_width + self.m_gap + self.m_hang);
            let top: f32 = grid.m_top;
            return Rect::new(self.m_rect.x + x, self.m_rect.y + top, grid.m_width, (self.m_rect.h - top).max(0.0));
        }

        let start: f32 = self.start();
        let remaining: f32 = (self.available() - start).max(0.0);
        let main: f32 = self.mainSize(size, remaining);
        let cross: f32 = self.crossExtent(self.m_axis.cross(self.m_rect.size()));
        self.rect(start, 0.0, main, cross)
    }

    pub(crate) fn place(&mut self, size: Size, desired: Vec2, align: Align) -> Rect {
        if self.m_grid.is_some() {
            return self.placeCell(desired);
        }

        let asked: f32 = self.m_axis.main(desired);
        self.want(size, asked);

        let main: f32 = self.fitMain(size, asked);
        let main: f32 = self.whole(main);
        let start: f32 = self.start();
        let wanted: f32 = self.m_axis.cross(desired);
        self.m_line = self.m_line.max(wanted);

        let extent: f32 = self.crossExtent(wanted);
        let cross: f32 = if align == Align::Stretch {
            extent
        } else {
            wanted.min(extent)
        };
        let offset: f32 = aligned(align, extent, cross);

        match size {
            Size::Fill => self.m_parts += 1.0,
            Size::Part(part) => self.m_parts += part,
            // fixed items count what they asked for so a fill shares the same room the frame after one was cut short
            Size::Auto | Size::Fixed(_) => self.m_fixed += self.mainSize(size, asked),
        }
        if self.m_count > 0 {
            self.m_fixed += self.m_gap;
        }

        // a row grows to its tallest item from next frame on while a column keeps its width
        let used: f32 = match self.m_axis {
            Axis::Horizontal => wanted.max(cross).max(self.m_least),
            Axis::Vertical => cross,
        };
        self.m_cursor = start + main;
        self.m_count += 1;
        self.m_used = self.m_used.max(self.top() + used);

        if let Some(wrap) = &mut self.m_wrap {
            wrap.m_widest = wrap.m_widest.max(self.m_cursor);
        }
        self.rect(start, offset, main, cross)
    }

    // adds what an item asked for to the one line total, a fill with content asks for its least width
    fn want(&mut self, size: Size, asked: f32) {
        let main: f32 = match size {
            Size::Auto => asked,
            Size::Fixed(value) => value,
            Size::Fill | Size::Part(_) if asked > 0.0 => FILL_LEAST.min(asked),
            Size::Fill | Size::Part(_) => 0.0,
        };
        if self.m_items > 0 {
            self.m_want += self.m_gap;
        }
        self.m_want += main;
        self.m_items += 1;
    }

    // the main size an item gets so it never runs past the end of its row
    fn fitMain(&mut self, size: Size, asked: f32) -> f32 {
        let available: f32 = self.available();
        let fill: bool = matches!(size, Size::Fill | Size::Part(_));
        let main: f32 = self.mainSize(size, asked);
        if self.m_wrap.is_none() {
            let clamped: bool = self.m_axis == Axis::Horizontal && !fill;
            return if clamped {
                main.min((available - self.start()).max(0.0))
            } else {
                main
            };
        }

        let wrapped: bool = self.m_memory.m_want > available + SLACK;
        if !(fill && wrapped) {
            let main: f32 = main.min(available);
            self.breakLine(main);
            return main;
        }

        // a spacer means nothing once a row wraps and a fill with content takes the rest of its line
        if asked <= 0.0 {
            return 0.0;
        }

        self.breakLine(FILL_LEAST.min(asked).min(available));
        (available - self.start()).max(0.0)
    }

    // starts the next line of a wrapping row when an item would run past its end
    fn breakLine(&mut self, main: f32) {
        let past: bool = self.m_cursor > 0.0 && self.start() + main > self.available() + SLACK;
        let Some(wrap) = self.m_wrap.as_mut().filter(|_| past) else {
            return;
        };

        wrap.m_top = self.m_used + self.m_gap;
        self.m_cursor = 0.0;
        self.m_count = 0;
        // the gap the item would have had on one line still counts so a fill next frame leaves room for it
        self.m_fixed += self.m_gap;
    }

    fn placeCell(&mut self, desired: Vec2) -> Rect {
        let height: f32 = self.whole(desired.y);
        let Some(grid) = &mut self.m_grid else {
            return Rect::new(self.m_rect.x, self.m_rect.y, desired.x, height);
        };

        let x: f32 = grid.m_column as f32 * (grid.m_width + self.m_gap + self.m_hang);
        let rect: Rect = Rect::new(self.m_rect.x + x, self.m_rect.y + grid.m_top, grid.m_width, height);

        grid.m_height = grid.m_height.max(height);
        grid.m_column += 1;
        if grid.m_column == grid.m_columns {
            grid.m_top += grid.m_height + self.m_gap;
            grid.m_column = 0;
            grid.m_height = 0.0;
        }
        rect
    }

    // empty room on the main axis with no gap of its own
    pub(crate) fn advance(&mut self, amount: f32) {
        self.m_cursor += amount;
        self.m_fixed += amount;
        self.m_want += amount;
    }

    // takes back gap before next item
    pub(crate) fn abut(&mut self) {
        if self.m_count > 0 {
            self.advance(-self.m_gap);
        }
    }

    // takes back a share of the gap before the next item, returns how much
    pub(crate) fn squeeze(&mut self, share: f32) -> f32 {
        if self.m_count == 0 || self.m_grid.is_some() || self.m_wrap.is_some() {
            return 0.0;
        }

        let taken: f32 = self.m_gap * share;
        self.advance(-taken);
        taken
    }

    // empty stacks take no room ahead of a heading
    pub(crate) fn begun(&self) -> bool { self.m_count > 0 && self.m_axis == Axis::Vertical && self.m_grid.is_none() }

    // size of everything placed so far, main then cross folded into x and y
    pub(crate) fn content(&self) -> Vec2 {
        let Some(grid) = &self.m_grid else {
            let main: f32 = self.m_wrap.map_or(self.m_cursor, |wrap| wrap.m_widest);
            return self.m_axis.vec(main, self.m_used) + Vec2::new(self.m_indent, 0.0);
        };

        let height: f32 = if grid.m_column == 0 && grid.m_top > 0.0 {
            grid.m_top - self.m_gap
        } else {
            grid.m_top + grid.m_height
        };
        Vec2::new(self.m_rect.w + self.m_indent, height)
    }

    // a row already holding a fill item this frame, its share gives way to what follows from the next frame on
    pub(crate) fn yields(&self) -> bool { self.m_axis == Axis::Horizontal && self.m_parts > 0.0 }

    pub(crate) fn measured(&self) -> Memory {
        Memory {
            m_fixed: self.m_fixed,
            m_parts: self.m_parts,
            m_cross: self.m_used,
            m_label: self.m_label,
            m_want: self.m_want,
            m_line: self.m_line,
        }
    }
}

// one share of what fixed items leave on the main axis
pub fn share(available: f32, fixed: f32, parts: f32, part: f32) -> f32 {
    if parts <= 0.0 {
        return 0.0;
    }

    (available - fixed).max(0.0) * part / parts
}

pub fn aligned(align: Align, extent: f32, size: f32) -> f32 {
    match align {
        Align::Start | Align::Stretch => 0.0,
        Align::Center => ((extent - size) * 0.5).max(0.0),
        Align::End => (extent - size).max(0.0),
    }
}

// widths of side by side columns where auto counts as one fill part
pub fn split(available: f32, sizes: &[Size], gap: f32) -> Vec<f32> {
    // fill items keep at least this share of the room so fixed side columns never squeeze them to a sliver
    const FILL_SHARE: f32 = 0.5;

    let room: f32 = (available - gap * sizes.len().saturating_sub(1) as f32).max(0.0);
    let fixed: f32 = sizes
        .iter()
        .map(|size| {
            if let Size::Fixed(value) = size {
                *value
            } else {
                0.0
            }
        })
        .sum();
    let parts: f32 = sizes.iter().map(|size| part(*size)).sum();
    let limit: f32 = if parts > 0.0 {
        room * (1.0 - FILL_SHARE)
    } else {
        room
    };
    let scale: f32 = if fixed > limit { limit / fixed } else { 1.0 };
    sizes
        .iter()
        .map(|size| match size {
            Size::Fixed(value) => *value * scale,
            other => share(room, fixed * scale, parts, part(*other)),
        })
        .collect()
}

fn part(size: Size) -> f32 {
    match size {
        Size::Fixed(_) => 0.0,
        Size::Auto | Size::Fill => 1.0,
        Size::Part(part) => part,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAP: f32 = 8.0;
    const WIDTH: f32 = 100.0;
    const HEIGHT: f32 = 200.0;

    fn column(memory: Memory) -> Region {
        Region::new(Id::ROOT, Rect::new(0.0, 0.0, WIDTH, HEIGHT), Axis::Vertical, GAP, Align::Stretch, None, memory)
    }

    fn row(memory: Memory) -> Region {
        let rect: Rect = Rect::new(10.0, 0.0, WIDTH, 50.0);
        Region::new(Id::ROOT, rect, Axis::Horizontal, GAP, Align::Center, None, memory)
    }

    #[test]
    fn aColumnStacksItemsWithGapsAndStretches() {
        let mut region: Region = column(Memory::default());
        let first: Rect = region.place(Size::Auto, Vec2::new(30.0, 20.0), Align::Stretch);
        let second: Rect = region.place(Size::Auto, Vec2::new(30.0, 10.0), Align::Center);

        assert_eq!(first, Rect::new(0.0, 0.0, WIDTH, 20.0));
        assert_eq!(second, Rect::new(35.0, 28.0, 30.0, 10.0));
        assert_eq!(region.content(), Vec2::new(WIDTH, 38.0));
    }

    #[test]
    fn rowsOfAColumnLandOnWholeDevicePixels() {
        for scale in [1.1, 1.25, 1.5] {
            let mut region: Region = column(Memory::default()).fitted(scale);
            let rows: Vec<Rect> =
                (0..9).map(|_| region.place(Size::Auto, Vec2::new(30.0, 13.3), Align::Stretch)).collect();
            for row in &rows {
                let top: f32 = row.y * scale;
                assert!((top - top.round()).abs() < 0.001, "{scale} {top}");

                assert_eq!(row.h, rows[0].h);
            }
        }
    }

    #[test]
    fn aColumnInSidewaysRoomTakesItsWidestItem() {
        let rect: Rect = Rect::new(0.0, 0.0, WIDE, HEIGHT);
        let mut first: Region =
            Region::new(Id::ROOT, rect, Axis::Vertical, GAP, Align::Stretch, None, Memory::default());
        first.place(Size::Auto, Vec2::new(30.0, 10.0), Align::Stretch);
        first.place(Size::Auto, Vec2::new(50.0, 10.0), Align::Stretch);

        assert_eq!(first.content().x, 50.0);

        let mut second: Region =
            Region::new(Id::ROOT, rect, Axis::Vertical, GAP, Align::Stretch, None, first.measured());
        assert_eq!(second.place(Size::Auto, Vec2::new(30.0, 10.0), Align::Stretch).w, 50.0);
    }

    #[test]
    fn fillUsesWhatFixedItemsLeftLastFrame() {
        let mut first: Region = row(Memory::default());
        first.place(Size::Fixed(30.0), Vec2::new(0.0, 20.0), Align::Center);
        first.place(Size::Fill, Vec2::new(0.0, 20.0), Align::Center);
        first.place(Size::Auto, Vec2::new(22.0, 20.0), Align::Center);

        let memory: Memory = first.measured();
        assert_eq!((memory.m_fixed, memory.m_parts, memory.m_cross), (68.0, 1.0, 20.0));

        let mut second: Region = row(memory);
        second.place(Size::Fixed(30.0), Vec2::new(0.0, 20.0), Align::Center);

        let fill: Rect = second.place(Size::Fill, Vec2::new(0.0, 20.0), Align::Center);
        let last: Rect = second.place(Size::Auto, Vec2::new(22.0, 20.0), Align::Center);

        assert_eq!(fill, Rect::new(48.0, 0.0, 32.0, 20.0));
        assert_eq!(last.right(), 10.0 + WIDTH);
    }

    #[test]
    fn rowsCentreOnceTheirHeightIsKnown() {
        let memory: Memory = Memory { m_cross: 30.0, ..Memory::default() };
        let mut region: Region = row(memory);
        let item: Rect = region.place(Size::Auto, Vec2::new(10.0, 10.0), Align::Center);
        assert_eq!(item.y, 10.0);

        let mut fresh: Region = row(Memory::default());
        assert_eq!(fresh.place(Size::Auto, Vec2::new(10.0, 10.0), Align::Center).y, 0.0);
    }

    #[test]
    fn aKnownRowGrowsToItsTallestItem() {
        let rect: Rect = Rect::new(0.0, 0.0, WIDTH, 50.0);
        let mut first: Region =
            Region::new(Id::ROOT, rect, Axis::Horizontal, GAP, Align::Start, Some(20.0), Memory::default());
        assert_eq!(first.place(Size::Auto, Vec2::new(10.0, 45.0), Align::Start).h, 20.0);
        assert_eq!(first.measured().m_cross, 45.0);
    }

    #[test]
    fn aKnownRowIsAtLeastItsLineTall() {
        let rect: Rect = Rect::new(0.0, 0.0, WIDTH, 50.0);
        let line: f32 = 32.0;
        let mut region: Region =
            Region::new(Id::ROOT, rect, Axis::Horizontal, GAP, Align::Center, Some(line), Memory::default())
                .withLeast(line);
        let item: Rect = region.place(Size::Auto, Vec2::new(10.0, 28.0), Align::Center);
        assert_eq!(item.y, 2.0);
        assert_eq!(region.content().y, line);
    }

    #[test]
    fn aWrapBreaksItemsThatRunPastTheEnd() {
        let line: f32 = 20.0;
        let mut wrap: Region = Region::wrap(Id::ROOT, Rect::new(0.0, 0.0, WIDTH, line), GAP, line, Memory::default());
        let first: Rect = wrap.place(Size::Auto, Vec2::new(60.0, line), Align::Center);
        let second: Rect = wrap.place(Size::Auto, Vec2::new(60.0, line), Align::Center);

        assert_eq!(first, Rect::new(0.0, 0.0, 60.0, line));
        assert_eq!(second, Rect::new(0.0, line + GAP, 60.0, line));
        assert_eq!(wrap.content(), Vec2::new(60.0, line * 2.0 + GAP));
    }

    #[test]
    fn aRowNeverPlacesAnItemPastItsEnd() {
        let mut region: Region = row(Memory::default());
        region.place(Size::Auto, Vec2::new(70.0, 20.0), Align::Center);

        let cut: Rect = region.place(Size::Auto, Vec2::new(70.0, 20.0), Align::Center);
        assert_eq!(cut.right(), 10.0 + WIDTH);
    }

    #[test]
    fn anOverflowingRowWrapsItsItemsTheNextFrame() {
        let mut first: Region = row(Memory::default());
        for _ in 0..3 {
            first.place(Size::Auto, Vec2::new(40.0, 20.0), Align::Center);
        }
        let memory: Memory = first.measured();
        assert_eq!(memory.m_want, 40.0 * 3.0 + GAP * 2.0);

        let mut second: Region = row(memory);
        let placed: Vec<Rect> =
            (0..3).map(|_| second.place(Size::Auto, Vec2::new(40.0, 20.0), Align::Center)).collect();
        assert_eq!(placed[1].w, 40.0);
        assert_eq!(placed[2], Rect::new(10.0, 20.0 + GAP, 40.0, 20.0));
        assert_eq!(second.measured().m_want, memory.m_want);
    }

    #[test]
    fn aWrappedKnownRowKeepsItsLineHeight() {
        let memory: Memory = Memory { m_want: WIDTH * 2.0, m_line: 20.0, m_cross: 90.0, ..Memory::default() };
        let rect: Rect = Rect::new(0.0, 0.0, WIDTH, 90.0);
        let mut region: Region =
            Region::new(Id::ROOT, rect, Axis::Horizontal, GAP, Align::Center, Some(90.0), memory).withLeast(24.0);
        region.place(Size::Auto, Vec2::new(80.0, 20.0), Align::Center);

        let second: Rect = region.place(Size::Auto, Vec2::new(80.0, 20.0), Align::Center);
        assert_eq!(second.y, 24.0 + GAP + 2.0);
        assert_eq!(region.content().y, 24.0 * 2.0 + GAP);
    }

    #[test]
    fn aWrappedFillKeepsItsLeastWidth() {
        let memory: Memory = Memory { m_want: WIDTH * 2.0, m_line: 20.0, ..Memory::default() };
        let mut region: Region = row(memory);
        region.place(Size::Auto, Vec2::new(80.0, 20.0), Align::Center);

        let field: Rect = region.place(Size::Fill, Vec2::new(120.0, 20.0), Align::Center);
        let spacer: Rect = region.place(Size::Fill, Vec2::ZERO, Align::Center);

        assert_eq!((field.x, field.w), (10.0, WIDTH));
        assert_eq!(spacer.w, 0.0);
    }

    #[test]
    fn partsSplitByWeight() {
        assert_eq!(split(WIDTH, &[Size::Part(1.0), Size::Part(3.0)], 0.0), vec![25.0, 75.0]);
        assert_eq!(split(WIDTH, &[Size::Fixed(20.0), Size::Fill, Size::Auto], 10.0), vec![20.0, 30.0, 30.0]);
        assert_eq!(split(WIDTH, &[Size::Fixed(60.0), Size::Fill, Size::Fixed(60.0)], 0.0), vec![25.0, 50.0, 25.0]);
        assert_eq!(share(10.0, 40.0, 1.0, 1.0), 0.0);
    }

    #[test]
    fn alignPlacesInsideTheExtent() {
        assert_eq!(aligned(Align::Center, 10.0, 4.0), 3.0);
        assert_eq!(aligned(Align::End, 10.0, 4.0), 6.0);
        assert_eq!(aligned(Align::End, 2.0, 4.0), 0.0);
    }

    #[test]
    fn gridWrapsAfterTheLastColumn() {
        let mut grid: Region = Region::grid(Id::ROOT, Rect::new(0.0, 0.0, 92.0, HEIGHT), 3, 4.0, Memory::default());
        let cells: Vec<Rect> =
            (0..4).map(|index| grid.place(Size::Auto, Vec2::new(5.0, 10.0 + index as f32), Align::Stretch)).collect();
        assert_eq!(cells[1], Rect::new(32.0, 0.0, 28.0, 11.0));
        assert_eq!(cells[3], Rect::new(0.0, 16.0, 28.0, 13.0));
        assert_eq!(grid.content(), Vec2::new(92.0, 29.0));
    }
}
