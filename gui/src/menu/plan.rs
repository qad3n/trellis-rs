use crate::context::Id;
use crate::theme::Style;
use layout::{grid, packing};
use std::rc::Rc;
use trellis_core::FxHashMap;
use trellis_core::math::pack::{Packing, columnCount, pack, partition};

pub(crate) mod layout {
    pub mod grid {
        pub const COLUMNS: usize = 4;
    }

    pub mod packing {
        pub const EPSILON: f32 = 0.001;
        pub const QUANTUM: f32 = 24.0;
        pub const SLACK: f32 = 0.15;
        pub const HYSTERESIS: f32 = 0.5;
        pub const HOPS: usize = 2;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Measure {
    pub(crate) m_live: f32,
    pub(crate) m_settled: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Plan {
    pub(crate) m_columns: usize,
    pub(crate) m_order: Vec<usize>,
    pub(crate) m_assigned: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    Keep,
    Snap,
    Shuffle { hops: bool },
}

#[derive(Clone, Debug)]
pub(crate) struct Planned {
    pub(crate) m_plan: Rc<Plan>,
    // some block without height yet
    pub(crate) m_measuring: bool,
    pub(crate) m_change: Change,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Request<'a> {
    pub(crate) m_blocks: &'a [Id],
    pub(crate) m_width: f32,
    pub(crate) m_frame: u64,
    pub(crate) m_resizing: bool,
    // resize ended this frame
    pub(crate) m_settle: bool,
    // block under pointer
    pub(crate) m_anchor: Option<usize>,
}

#[derive(Clone, Debug)]
struct Cached {
    m_plan: Rc<Plan>,
    m_signature: Id,
    m_measuring: bool,
    m_held: Option<usize>,
}

#[derive(Clone, Debug)]
struct Drawn {
    m_plan: Rc<Plan>,
    m_frame: u64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Planner {
    m_measures: FxHashMap<Id, Measure>,
    m_caps: FxHashMap<Id, usize>,
    m_plans: FxHashMap<(Id, usize), Cached>,
    m_pins: FxHashMap<(Id, usize), Cached>,
    m_drawn: FxHashMap<Id, Drawn>,
}

impl Plan {
    fn build(heights: &[f32], cap: usize, skin: &Style) -> Self {
        let packing: Packing = pack(heights, cap, skin.blocks.below());
        Self { m_columns: packing.m_columns, m_order: (0..heights.len()).collect(), m_assigned: packing.m_assigned }
    }

    // columns past count use shortest
    fn pin(heights: &[f32], declared: &[usize], columns: usize, skin: &Style) -> Self {
        let mut stacks: Vec<Stack> = vec![Stack::default(); columns];
        let mut assigned: Vec<usize> = Vec::with_capacity(declared.len());
        for (height, wanted) in heights.iter().zip(declared) {
            let column: usize = if *wanted < columns {
                *wanted
            } else {
                shortest(&stacks)
            };
            stacks[column].add(*height, skin);

            assigned.push(column);
        }
        Self { m_columns: columns, m_order: (0..heights.len()).collect(), m_assigned: assigned }
    }

    fn stacks(&self, heights: &[f32], skin: &Style) -> Vec<Stack> {
        let mut stacks: Vec<Stack> = vec![Stack::default(); self.m_columns];
        for (height, column) in heights.iter().zip(&self.m_assigned) {
            stacks[*column].add(*height, skin);
        }
        stacks
    }

    pub(crate) fn tail(&self, column: usize) -> Option<usize> {
        self.m_order.iter().rev().find(|block| self.m_assigned[**block] == column).copied()
    }

    fn top(&self, block: usize, heights: &[f32], skin: &Style) -> f32 {
        let column: usize = self.m_assigned[block];
        self.m_order
            .iter()
            .take_while(|other| **other != block)
            .filter(|other| self.m_assigned[**other] == column)
            .map(|other| heights[*other] + skin.blocks.below())
            .sum()
    }

    // true once tallest column tolerated
    fn hop(&mut self, heights: &[f32], fixed: [Option<usize>; 2], tolerated: f32, skin: &Style) -> bool {
        let mut stacks: Vec<Stack> = self.stacks(heights, skin);
        for _ in 0..packing::HOPS {
            let (high, low): (usize, usize) = (tallest(&stacks), shortest(&stacks));
            if stacks[high].m_height <= tolerated || stacks[high].m_count < 2 {
                break;
            }

            let Some(tail) = self.tail(high).filter(|tail| !fixed.contains(&Some(*tail))) else {
                break;
            };

            let mut landed: Stack = stacks[low];
            landed.add(heights[tail], skin);
            if landed.m_height > stacks[high].m_height - packing::QUANTUM {
                break;
            }

            self.m_order.retain(|block| *block != tail);
            self.m_order.push(tail);

            self.m_assigned[tail] = low;

            stacks[high].m_height -= heights[tail] + skin.blocks.below();
            stacks[high].m_count -= 1;
            stacks[low] = landed;
        }
        stacks[tallest(&stacks)].m_height <= tolerated
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Stack {
    m_height: f32,
    m_count: usize,
}

impl Stack {
    fn add(&mut self, height: f32, skin: &Style) {
        self.m_height += if self.m_count > 0 {
            height + skin.blocks.below()
        } else {
            height
        };
        self.m_count += 1;
    }
}

impl Planner {
    // true when block measured differently before
    pub(crate) fn note(&mut self, block: Id, measure: Measure) -> bool {
        self.m_measures.insert(block, measure) != Some(measure)
    }

    pub(crate) fn measured(&self, block: Id) -> bool { self.m_measures.contains_key(&block) }

    pub(crate) fn live(&self, block: Id, skin: &Style) -> f32 {
        self.m_measures.get(&block).map_or(skin.blocks.unknown, |measure| measure.m_live)
    }

    // height block box draw at
    pub(crate) fn chrome(&self, block: Id, skin: &Style) -> f32 {
        self.m_measures.get(&block).map_or(skin.blocks.unknown, |measure| measure.m_live.max(measure.m_settled))
    }

    fn settled(&self, block: Id, skin: &Style) -> f32 {
        self.m_measures.get(&block).map_or(skin.blocks.unknown, |measure| steps(measure.m_settled) * packing::QUANTUM)
    }

    fn heights(&self, blocks: &[Id], skin: &Style) -> Vec<f32> {
        blocks.iter().map(|block| self.settled(*block, skin)).collect()
    }

    fn unmeasured(&self, blocks: &[Id]) -> bool { blocks.iter().any(|block| !self.measured(*block)) }

    fn signature(&self, blocks: &[Id]) -> Id {
        blocks.iter().fold(Id::ROOT, |signature, block| {
            signature.with(self.m_measures.get(block).map(|measure| steps(measure.m_settled) as i32))
        })
    }

    // columns flowing page pack into
    pub(crate) fn plan(&mut self, request: &Request<'_>, skin: &Style) -> Planned {
        let blocks: &[Id] = request.m_blocks;
        let page: Id = Id::new(blocks);
        let entering: bool = self.entering(page, request.m_frame);
        let cap: usize = self.cap(page, request, skin);
        let signature: Id = self.signature(blocks);
        let measuring: bool = self.unmeasured(blocks);
        let key: (Id, usize) = (page, cap);
        let calm: bool = !request.m_settle && !entering;
        let cached: Option<Cached> = self.m_plans.get(&key).cloned();
        if let Some(cached) = &cached {
            let released: bool = cached.m_held.is_some() && request.m_anchor.is_none();
            let same: bool = calm && cached.m_signature == signature && !released;
            if request.m_resizing || same {
                return self.show(page, Rc::clone(&cached.m_plan), request.m_frame, cached.m_measuring, false);
            }
        }

        let heights: Vec<f32> = self.heights(blocks, skin);
        let repairable: Option<&Cached> = cached.as_ref().filter(|cached| calm && !cached.m_measuring && !measuring);
        let (plan, held): (Rc<Plan>, Option<usize>) = match repairable {
            Some(cached) => repair(cached, &heights, cap, request.m_anchor, skin),
            None => (Rc::new(Plan::build(&heights, cap, skin)), None),
        };
        let fresh: Cached =
            Cached { m_plan: Rc::clone(&plan), m_signature: signature, m_measuring: measuring, m_held: held };
        self.m_plans.insert(key, fresh);

        let ended: bool = cached.is_some_and(|cached| cached.m_measuring) && !measuring;
        self.show(page, plan, request.m_frame, measuring, ended || entering)
    }

    pub(crate) fn pinned(&mut self, request: &Request<'_>, declared: &[usize], lanes: usize, skin: &Style) -> Planned {
        let blocks: &[Id] = request.m_blocks;
        let fitting: usize = columnCount(request.m_width, skin.blocks.block, skin.blocks.gap, grid::COLUMNS);
        let columns: usize = lanes.min(fitting).max(1);
        let page: Id = Id::new((blocks, declared));
        let measuring: bool = self.unmeasured(blocks);
        let entering: bool = self.entering(page, request.m_frame);
        let signature: Id = self.signature(blocks);
        let key: (Id, usize) = (page, columns);
        let cached: Option<Cached> = self.m_pins.get(&key).cloned();
        let same: Option<&Cached> = cached.as_ref().filter(|cached| cached.m_signature == signature);
        let plan: Rc<Plan> = match same {
            Some(cached) => Rc::clone(&cached.m_plan),
            None => Rc::new(Plan::pin(&self.heights(blocks, skin), declared, columns, skin)),
        };
        let ended: bool = cached.is_some_and(|cached| cached.m_measuring) && !measuring;
        let fresh: Cached =
            Cached { m_plan: Rc::clone(&plan), m_signature: signature, m_measuring: measuring, m_held: None };
        self.m_pins.insert(key, fresh);

        if lanes > columns {
            return self.show(page, plan, request.m_frame, measuring, ended || entering);
        }

        let change: Change = if measuring {
            Change::Snap
        } else {
            Change::Keep
        };
        Planned { m_plan: plan, m_measuring: measuring, m_change: change }
    }

    // no plan of page drew last frame
    fn entering(&self, page: Id, frame: u64) -> bool {
        self.m_drawn.get(&page).is_none_or(|drawn| drawn.m_frame + 1 < frame)
    }

    fn show(&mut self, page: Id, plan: Rc<Plan>, frame: u64, measuring: bool, snap: bool) -> Planned {
        let drawn: Drawn = Drawn { m_plan: Rc::clone(&plan), m_frame: frame };
        let before: Option<Drawn> = self.m_drawn.insert(page, drawn);
        let known: bool = before.as_ref().is_some_and(|before| before.m_plan.m_columns == plan.m_columns);
        let changed: bool = before.is_none_or(|before| before.m_plan != plan);
        let change: Change = match (measuring || snap, changed) {
            (true, _) => Change::Snap,
            (false, true) => Change::Shuffle { hops: known },
            (false, false) => Change::Keep,
        };
        Planned { m_plan: plan, m_measuring: measuring, m_change: change }
    }

    fn cap(&mut self, page: Id, request: &Request<'_>, skin: &Style) -> usize {
        let width: f32 = request.m_width;
        let raw: usize = columnCount(width, skin.blocks.block, skin.blocks.gap, grid::COLUMNS);
        let Some(sticky) = self.m_caps.get(&page).copied().filter(|_| !request.m_settle) else {
            self.m_caps.insert(page, raw);
            return raw;
        };

        if request.m_resizing || raw == sticky {
            return sticky;
        }

        let cleared: bool = if raw > sticky {
            width >= threshold(sticky + 1, skin) + packing::HYSTERESIS * (skin.blocks.block + skin.blocks.gap)
        } else {
            width <= threshold(sticky, skin) - packing::HYSTERESIS * (skin.blocks.block + skin.blocks.gap)
        };
        if !cleared {
            return sticky;
        }

        self.m_caps.insert(page, raw);
        raw
    }
}

pub(crate) fn columnWidth(width: f32, columns: usize, skin: &Style) -> f32 {
    let gaps: f32 = skin.blocks.gap * (columns as f32 - 1.0);
    ((width - gaps) / columns as f32).min(skin.blocks.widest)
}

fn threshold(cap: usize, skin: &Style) -> f32 { cap as f32 * (skin.blocks.block + skin.blocks.gap) - skin.blocks.gap }

fn steps(height: f32) -> f32 { (height / packing::QUANTUM).round_ties_even() }

fn tallest(stacks: &[Stack]) -> usize {
    (1..stacks.len()).fold(0, |best, column| {
        if stacks[column].m_height > stacks[best].m_height {
            column
        } else {
            best
        }
    })
}

fn shortest(stacks: &[Stack]) -> usize {
    (1..stacks.len()).fold(0, |best, column| {
        if stacks[column].m_height < stacks[best].m_height {
            column
        } else {
            best
        }
    })
}

fn repair(
    cached: &Cached,
    heights: &[f32],
    cap: usize,
    anchor: Option<usize>,
    skin: &Style,
) -> (Rc<Plan>, Option<usize>) {
    let held: Option<usize> = anchor.and(cached.m_held);
    let kept: &Rc<Plan> = &cached.m_plan;
    let best: f32 = partition(heights, kept.m_columns, skin.blocks.below()).m_height;
    let tolerated: f32 = best * (1.0 + packing::SLACK);
    let stacks: Vec<Stack> = kept.stacks(heights, skin);
    if stacks[tallest(&stacks)].m_height <= tolerated {
        return (Rc::clone(kept), held);
    }

    let mut hopped: Plan = (**kept).clone();
    if hopped.hop(heights, [anchor, held], tolerated, skin) {
        return (Rc::new(hopped), held);
    }

    let full: Plan = Plan::build(heights, cap, skin);
    for block in [held, anchor].into_iter().flatten() {
        if !stays(block, heights, &hopped, &full, skin) {
            return (Rc::new(hopped), Some(block));
        }
    }
    (Rc::new(full), None)
}

// both plans put block at one place
fn stays(block: usize, heights: &[f32], one: &Plan, other: &Plan, skin: &Style) -> bool {
    one.m_columns == other.m_columns
        && one.m_assigned[block] == other.m_assigned[block]
        && (one.top(block, heights, skin) - other.top(block, heights, skin)).abs() < packing::EPSILON
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: f32 = 704.0;

    fn blocks(count: usize) -> Vec<Id> { (0..count).map(Id::new).collect() }

    fn request(blocks: &[Id], width: f32, frame: u64) -> Request<'_> {
        Request { m_blocks: blocks, m_width: width, m_frame: frame, m_resizing: false, m_settle: false, m_anchor: None }
    }

    fn measure(planner: &mut Planner, blocks: &[Id], heights: &[f32]) {
        for (block, height) in blocks.iter().zip(heights) {
            planner.note(*block, Measure { m_live: *height, m_settled: *height });
        }
    }

    #[test]
    fn capsSwitchOnlyPastHalfABlock() {
        let mut planner: Planner = Planner::default();
        let mut cap = |width: f32| planner.cap(Id::ROOT, &request(&[], width, 0), &Style::default());
        assert_eq!(cap(700.0), 2);
        // three fit from 1044 and switch 176 later
        assert_eq!((cap(1219.0), cap(1220.0)), (2, 3));
        assert_eq!((cap(869.0), cap(868.0)), (3, 2));
    }

    #[test]
    fn capsFreezeWhileResizingAndSettleAfter() {
        let mut planner: Planner = Planner::default();
        assert_eq!(planner.cap(Id::ROOT, &request(&[], 700.0, 0), &Style::default()), 2);

        let resizing: Request<'_> = Request { m_resizing: true, ..request(&[], 1400.0, 0) };
        assert_eq!(planner.cap(Id::ROOT, &resizing, &Style::default()), 2);

        let settled: Request<'_> = Request { m_settle: true, ..request(&[], 1050.0, 0) };
        assert_eq!(planner.cap(Id::ROOT, &settled, &Style::default()), 3);
    }

    #[test]
    fn columnsNeverPassTheWidest() {
        assert_eq!(columnWidth(WIDE, 2, &Style::default()), 346.0);
        assert_eq!(columnWidth(WIDE, 1, &Style::default()), 520.0);
    }

    #[test]
    fn theFirstFrameMeasuresAndTheNextSnaps() {
        let mut planner: Planner = Planner::default();
        let blocks: Vec<Id> = blocks(3);
        let first: Planned = planner.plan(&request(&blocks, WIDE, 1), &Style::default());
        assert!(first.m_measuring);

        assert_eq!(first.m_change, Change::Snap);

        measure(&mut planner, &blocks, &[240.0, 120.0, 120.0]);

        let second: Planned = planner.plan(&request(&blocks, WIDE, 2), &Style::default());
        assert_eq!((second.m_measuring, second.m_change), (false, Change::Snap));
        assert_eq!(second.m_plan.m_assigned, [0, 1, 1]);
        assert_eq!(planner.plan(&request(&blocks, WIDE, 3), &Style::default()).m_change, Change::Keep);
    }

    #[test]
    fn smallGrowthKeepsThePlan() {
        let mut planner: Planner = Planner::default();
        let blocks: Vec<Id> = blocks(3);
        measure(&mut planner, &blocks, &[240.0, 120.0, 120.0]);

        let first: Planned = planner.plan(&request(&blocks, WIDE, 1), &Style::default());

        measure(&mut planner, &blocks, &[240.0, 120.0, 140.0]);

        let second: Planned = planner.plan(&request(&blocks, WIDE, 2), &Style::default());
        assert_eq!((second.m_plan, second.m_change), (first.m_plan, Change::Keep));
    }

    #[test]
    fn aTailHopsToTheShortColumnAndDrawsLast() {
        let mut planner: Planner = Planner::default();
        let blocks: Vec<Id> = blocks(4);
        measure(&mut planner, &blocks, &[240.0, 240.0, 240.0, 240.0]);

        assert_eq!(planner.plan(&request(&blocks, WIDE, 1), &Style::default()).m_plan.m_assigned, [0, 0, 1, 1]);

        measure(&mut planner, &blocks, &[720.0, 240.0, 240.0, 240.0]);

        let hopped: Planned = planner.plan(&request(&blocks, WIDE, 2), &Style::default());
        assert_eq!(hopped.m_plan.m_assigned, [0, 1, 1, 1]);
        assert_eq!(hopped.m_plan.m_order, [0, 2, 3, 1]);
        assert_eq!(hopped.m_change, Change::Shuffle { hops: true });
    }

    #[test]
    fn theHoveredBlockHoldsItsPlaceUntilThePointerLeaves() {
        let mut planner: Planner = Planner::default();
        let blocks: Vec<Id> = blocks(4);
        measure(&mut planner, &blocks, &[240.0, 240.0, 240.0, 240.0]);

        planner.plan(&request(&blocks, WIDE, 1), &Style::default());

        measure(&mut planner, &blocks, &[720.0, 240.0, 240.0, 240.0]);

        let hovered: Request<'_> = Request { m_anchor: Some(1), ..request(&blocks, WIDE, 2) };
        let held: Planned = planner.plan(&hovered, &Style::default());
        assert_eq!((held.m_plan.m_assigned[1], held.m_change), (0, Change::Keep));

        let released: Planned = planner.plan(&request(&blocks, WIDE, 3), &Style::default());
        assert_eq!(released.m_plan.m_assigned[1], 1);
    }

    #[test]
    fn declaredColumnsPastTheWidthGoToTheShortest() {
        let mut planner: Planner = Planner::default();
        let blocks: Vec<Id> = blocks(4);
        measure(&mut planner, &blocks, &[240.0, 72.0, 96.0, 48.0]);

        let declared: [usize; 4] = [0, 1, 2, 2];
        let plan: Planned = planner.pinned(&request(&blocks, WIDE, 1), &declared, 3, &Style::default());
        assert_eq!(plan.m_plan.m_assigned, [0, 1, 1, 1]);

        let wide: Planned = planner.pinned(&request(&blocks, 1100.0, 2), &declared, 3, &Style::default());
        assert_eq!(wide.m_plan.m_assigned, declared);
        assert_eq!(wide.m_change, Change::Keep);
    }

    #[test]
    fn aPageThatWasHiddenEntersWithoutAShuffle() {
        let mut planner: Planner = Planner::default();
        let blocks: Vec<Id> = blocks(2);
        measure(&mut planner, &blocks, &[240.0, 240.0]);

        planner.plan(&request(&blocks, WIDE, 1), &Style::default());

        measure(&mut planner, &blocks, &[24.0, 24.0]);

        assert_eq!(planner.plan(&request(&blocks, WIDE, 9), &Style::default()).m_change, Change::Snap);
    }
}
