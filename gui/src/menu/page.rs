use super::plan::{Change, Measure, Plan, Planned, Planner, Request, columnWidth};
use super::switch::{Entry, Move, Wave};
use crate::context::{Id, Ui};
use crate::layout::Stack;
use crate::motion::{Clock, Part};
use crate::paint::Painter;
use crate::theme::shape::Columns;
use crate::theme::{Style, Theme};
use crate::widgets::casing;
use std::hash::Hash;
use std::rc::Rc;
use std::time::Duration;
use trellis_core::math::Rect;
use trellis_core::{FxHashMap, Vec2};

mod layout {
    // seconds left block keep place
    pub const HOLD: f64 = 0.35;
    // distance outside view blocks still draw
    pub const CULL: f32 = 96.0;
}

#[derive(Clone, Copy, Debug)]
struct Block {
    m_move: Option<Move>,
    m_entry: Entry,
}

impl Block {
    fn new(clock: &Clock) -> Self { Self { m_move: None, m_entry: Entry::new(clock) } }
}

// block last under pointer
#[derive(Clone, Copy, Debug)]
struct Anchor {
    m_block: Id,
    m_seen: f64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Pages {
    m_planner: Planner,
    m_blocks: FxHashMap<Id, Block>,
    // grids each page drew last frame
    m_grids: FxHashMap<Id, usize>,
    m_anchor: Option<Anchor>,
}

impl Pages {
    pub(crate) fn settle(&mut self) {
        for block in self.m_blocks.values_mut() {
            block.m_move = None;
        }
    }

    pub(crate) fn release(&mut self, now: f64) -> Option<Duration> {
        let left: f64 = self.m_anchor.filter(|anchor| anchor.m_seen < now)?.m_seen + layout::HOLD - now;
        if left < 0.0 {
            self.m_anchor = None;
            return None;
        }
        Some(Duration::from_secs_f64(left))
    }

    fn anchor(&self, blocks: &[Id], frozen: bool, now: f64) -> Option<usize> {
        let anchor: Anchor = self.m_anchor.filter(|anchor| frozen || now - anchor.m_seen <= layout::HOLD)?;
        blocks.iter().position(|block| *block == anchor.m_block)
    }

    fn change(&mut self, blocks: &[Id], change: Change) {
        for id in blocks {
            let Some(block) = self.m_blocks.get_mut(id) else {
                continue;
            };

            match change {
                Change::Keep => {}
                Change::Snap => block.m_move = None,

                Change::Shuffle { hops } => {
                    if let Some(moving) = &mut block.m_move {
                        moving.arm(hops);
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Stage {
    // popup hold page still
    pub(crate) m_frozen: bool,
    pub(crate) m_resizing: bool,
    pub(crate) m_settle: bool,
}

#[derive(Debug)]
pub struct MenuView<'a> {
    pub(crate) m_pages: &'a mut Pages,
    pub(crate) m_tab: usize,
    pub(crate) m_sub: usize,
    pub(crate) m_rect: Rect,
    // view foot while page rests at top
    pub(crate) m_foot: f32,
    pub(crate) m_stage: Stage,
    pub(crate) m_wave: Option<Wave>,
    // grids drawn so far
    pub(crate) m_grid: usize,
    // false for page fading out
    pub(crate) m_live: bool,
}

struct Slotted {
    m_id: Id,
    m_target: Rect,
    m_room: Rect,
    m_measuring: bool,
    // height that reaches view foot
    m_least: f32,
}

impl MenuView<'_> {
    pub fn tab(&self) -> usize { self.m_tab }

    pub fn sub(&self) -> usize { self.m_sub }

    // last grid alone reaches view foot
    pub(crate) fn close(&mut self) -> bool {
        let page: Id = Id::new(("page grids", self.m_tab, self.m_sub));
        self.m_pages.m_grids.insert(page, self.m_grid).unwrap_or(1) != self.m_grid
    }

    // room between grids for a style that sets one
    fn part(&self, ui: &mut Ui<'_>) {
        let (gap, usual): (Option<f32>, f32) = (ui.theme().style.blocks.row_gap, ui.theme().spacing.snug);
        if let Some(gap) = gap.filter(|_| self.m_grid > 0) {
            ui.region().advance(gap - usual);
        }
    }

    // part of tab in sight
    pub fn rect(&self) -> Rect { self.m_rect }

    // pack blocks into columns that fit
    pub fn page<TKey: Copy + Hash>(&mut self, ui: &mut Ui<'_>, blocks: &[TKey], add: impl FnMut(&mut Ui<'_>, TKey)) {
        self.planned(ui, blocks, |planner, request, skin| planner.plan(request, skin), add);
    }

    // last columns fold when narrow
    pub fn columns<TKey: Copy + Hash>(
        &mut self,
        ui: &mut Ui<'_>,
        columns: &[&[TKey]],
        add: impl FnMut(&mut Ui<'_>, TKey),
    ) {
        let blocks: Vec<TKey> = columns.concat();
        let declared: Vec<usize> =
            columns.iter().enumerate().flat_map(|(column, blocks)| std::iter::repeat_n(column, blocks.len())).collect();
        self.planned(
            ui,
            &blocks,
            |planner, request, skin| planner.pinned(request, &declared, columns.len(), skin),
            add,
        );
    }

    fn planned<TKey: Copy + Hash>(
        &mut self,
        ui: &mut Ui<'_>,
        blocks: &[TKey],
        plan: impl FnOnce(&mut Planner, &Request<'_>, &Style) -> Planned,
        mut add: impl FnMut(&mut Ui<'_>, TKey),
    ) {
        let skin: Style = ui.theme().style;
        let ids: Vec<Id> = blocks.iter().map(|key| ui.makeId(("block", key))).collect();

        self.part(ui);

        let room: Rect = ui.available();
        let request: Request<'_> = self.m_stage.request(ui, self.m_pages, &ids, room.w);
        let planned: Planned = plan(&mut self.m_pages.m_planner, &request, &skin);
        self.grid(ui, room, &ids, &planned, |ui, index| add(ui, blocks[index]));
    }

    fn grid(
        &mut self,
        ui: &mut Ui<'_>,
        room: Rect,
        ids: &[Id],
        planned: &Planned,
        mut add: impl FnMut(&mut Ui<'_>, usize),
    ) {
        let skin: Style = ui.theme().style;

        self.m_pages.change(ids, planned.m_change);

        let plan: Rc<Plan> = Rc::clone(&planned.m_plan);
        let width: f32 = columnWidth(room.w, plan.m_columns, &skin);
        let mut tops: Vec<f32> = vec![0.0; plan.m_columns];
        let page: Id = Id::new(("page grids", self.m_tab, self.m_sub));
        let known: usize = self.m_pages.m_grids.get(&page).copied().unwrap_or(0);

        self.m_grid += 1;

        let filled: bool = skin.blocks.columns == Columns::Filled && self.m_grid >= known;
        let foot: f32 = if filled { self.m_foot } else { room.y };
        let mut draw = |ui: &mut Ui<'_>| {
            for index in &plan.m_order {
                let column: usize = plan.m_assigned[*index];
                let x: f32 = room.x + column as f32 * (width + skin.blocks.gap);
                let height: f32 = self.m_pages.m_planner.live(ids[*index], &skin);
                let target: Rect = Rect::new(x, room.y + tops[column], width.min(room.w), height);
                let last: bool = plan.tail(column) == Some(*index);
                let slotted: Slotted = Slotted {
                    m_id: ids[*index],
                    m_target: target,
                    m_room: room,
                    m_measuring: planned.m_measuring,
                    m_least: if last { foot - target.y } else { 0.0 },
                };
                tops[column] += self.block(ui, &slotted, |ui| add(ui, *index)) + skin.blocks.below();
            }
        };
        if planned.m_measuring {
            measured(ui, room, draw);
        } else {
            draw(ui);
        }

        let height: f32 = tops.into_iter().fold(0.0, f32::max) - skin.blocks.below();
        ui.place(Vec2::new(room.w, height.max(0.0)));
    }

    // return height block take now
    fn block(&mut self, ui: &mut Ui<'_>, slotted: &Slotted, add: impl FnOnce(&mut Ui<'_>)) -> f32 {
        let skin: Style = ui.theme().style;
        let (id, target): (Id, Rect) = (slotted.m_id, slotted.m_target);
        let (place, glow): (Vec2, f32) = self.glide(ui, id, target);
        let left: f32 = place.x.min(slotted.m_room.right() - target.w).max(slotted.m_room.x);
        let height: f32 = target.h.max(self.m_pages.m_planner.chrome(id, &skin)).max(slotted.m_least);
        let rect: Rect = Rect::new(left, place.y, target.w, height);
        if !slotted.m_measuring && self.culled(rect) {
            return target.h.max(slotted.m_least);
        }

        let (light, offset): (f32, Vec2) = if slotted.m_measuring {
            (1.0, Vec2::ZERO)
        } else {
            self.enter(ui, id, rect)
        };
        self.hover(ui, id, rect);

        ui.painter().pushOrigin(offset);

        let measure: Measure = ui.faded(light, |ui| {
            let (_, frame): (Rect, Rect) = rect.splitTop(casing::lift(ui.theme()));
            drawBox(ui, frame, glow);
            content(ui, id, frame, add)
        });

        ui.painter().popOrigin();

        self.note(ui, id, measure);
        measure.m_live.max(slotted.m_least)
    }

    fn glide(&mut self, ui: &mut Ui<'_>, id: Id, target: Rect) -> (Vec2, f32) {
        let clock: Clock = ui.clock().of(Part::Shuffle);
        let block: &mut Block = self.m_pages.m_blocks.entry(id).or_insert_with(|| Block::new(&clock));
        let moving: &mut Move = block.m_move.get_or_insert_with(|| Move::new(target.pos(), &clock));
        let place: Vec2 = moving.show(target, &clock);
        let glow: f32 = moving.glow(&clock);

        ui.m_gui.m_moving |= !moving.rest();
        (place, glow)
    }

    fn enter(&mut self, ui: &mut Ui<'_>, id: Id, rect: Rect) -> (f32, Vec2) {
        let clock: Clock = ui.clock().of(Part::Stagger);
        let (Some(wave), Some(block)) = (&self.m_wave, self.m_pages.m_blocks.get_mut(&id)) else {
            return (1.0, Vec2::ZERO);
        };

        let shown: (f32, Vec2) = block.m_entry.sample(wave, rect, &clock);

        ui.m_gui.m_moving |= !block.m_entry.rest();
        shown
    }

    fn culled(&self, rect: Rect) -> bool {
        let near: bool = rect.bottom() >= self.m_rect.y - layout::CULL && rect.y <= self.m_rect.bottom() + layout::CULL;
        !self.m_stage.m_frozen && !near
    }

    fn hover(&mut self, ui: &Ui<'_>, id: Id, rect: Rect) {
        let watched: bool = self.m_live && !self.m_stage.m_frozen;
        if watched && ui.events().pointer().is_some_and(|pointer| ui.reaches(rect, pointer)) {
            self.m_pages.m_anchor = Some(Anchor { m_block: id, m_seen: ui.time() });
        }
    }

    fn note(&mut self, ui: &mut Ui<'_>, id: Id, measure: Measure) {
        if self.m_pages.m_planner.note(id, measure) {
            ui.repaint();
        }
    }
}

impl Stage {
    fn request<'a>(self, ui: &Ui<'_>, pages: &Pages, blocks: &'a [Id], width: f32) -> Request<'a> {
        Request {
            m_blocks: blocks,
            m_width: width,
            m_frame: ui.m_gui.m_storage.frame(),
            m_resizing: self.m_resizing,
            m_settle: self.m_settle,
            m_anchor: pages.anchor(blocks, self.m_frozen, ui.time()),
        }
    }
}

// draw out of sight to learn heights
fn measured(ui: &mut Ui<'_>, room: Rect, draw: impl FnOnce(&mut Ui<'_>)) {
    ui.painter().pushClip(Rect::fromPosSize(room.pos(), Vec2::ZERO));

    ui.sealed(true, |ui| ui.faded(0.0, draw));

    ui.painter().popClip();
}

fn drawBox(ui: &mut Ui<'_>, rect: Rect, glow: f32) {
    let theme: Theme = *ui.theme();
    let (radius, border): (f32, f32) = (theme.rounding.panel, theme.sizes.border);
    let painter: &mut Painter = ui.painter();
    casing::casing(painter, &theme, rect, |painter, radius| {
        painter.roundRect(rect, radius, theme.blockFill());
        painter.border(rect, radius, border, theme.blockEdge());
    });

    if glow > 0.0 {
        painter.border(rect.inset(-border), radius, border, theme.glow().faded(glow));
    }
}

fn content(ui: &mut Ui<'_>, id: Id, rect: Rect, add: impl FnOnce(&mut Ui<'_>)) -> Measure {
    let skin: Style = ui.theme().style;
    let pad: Vec2 = skin.card.pad(skin.blocks.pad);
    let outer: f32 = std::mem::take(&mut ui.m_unsettled);
    let (_, content): ((), Vec2) = ui.id(id, |ui| {
        ui.stackAt("block", rect.insetBy(pad), Stack::vertical(), |ui| {
            ui.region().indent(skin.rows.indent);

            ui.flowRows("rows", true, |ui| {
                ui.m_frame = Some(rect);

                add(ui);
            });
        })
    });
    let drift: f32 = std::mem::replace(&mut ui.m_unsettled, outer);
    let live: f32 = content.y + pad.y * 2.0 + casing::lift(ui.theme());
    Measure { m_live: live, m_settled: live + drift }
}
