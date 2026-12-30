use super::{Id, Ui};
use crate::layout::{Align, Axis, Memory, Region, Size, Stack, around};
use crate::paint::{Layer, Mark};
use crate::theme::{Slot, Space, Theme};
use crate::widgets::casing;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// scopes held open by callers with no closures, each ends in the reverse order it began

#[derive(Debug)]
#[must_use]
pub struct OpenStack {
    m_size: Size,
    m_padding: Vec2,
    m_limit: Option<f32>,
}

#[derive(Debug)]
#[must_use]
pub struct OpenBox {
    m_stack: OpenStack,
    m_mark: Mark,
    m_slot: Slot,
    m_lift: f32,
    m_ground: Option<Color>,
}

#[derive(Debug)]
#[must_use]
pub struct OpenInset {
    m_outer: OpenStack,
    m_inner: OpenStack,
}

#[derive(Debug)]
#[must_use]
pub(crate) struct OpenSunk {
    m_inset: OpenInset,
    m_mark: Mark,
    // reach of box past outer rows
    m_reach: f32,
}

#[derive(Debug)]
#[must_use]
pub struct OpenFade {
    m_alpha: f32,
    m_dim: f32,
    m_depth: u32,
}

#[derive(Debug)]
#[must_use]
pub(crate) struct OpenClip {
    m_stack: OpenStack,
    m_fade: OpenFade,
    m_clipped: bool,
}

// a region at a rect outside the flow
#[derive(Debug)]
#[must_use]
pub struct OpenPlace {
    m_id: Id,
    m_rect: Rect,
}

// drawing above the page
#[derive(Debug)]
#[must_use]
pub struct OpenLayer {
    m_layer: Layer,
    m_reveal: Option<Rect>,
}

fn boxFill(theme: &Theme, slot: Slot) -> Color {
    match slot {
        Slot::Panel => theme.panelFill(),
        Slot::Container => theme.blockFill(),
        other => theme.palette.get(other),
    }
}

impl Ui<'_> {
    // one row of widgets that fill the height of the rect
    pub fn beginPlace(&mut self, key: &str, rect: Rect) -> OpenPlace {
        let gap: f32 = self.theme().spacing.sm;
        self.placeAt(key, rect, |id, memory| {
            Region::new(id, rect, Axis::Horizontal, gap, Align::Center, Some(rect.h), memory)
        })
    }

    // the same for rows from its top down
    pub fn beginPanel(&mut self, key: &str, rect: Rect) -> OpenPlace {
        let gap: f32 = self.theme().spacing.get(Stack::vertical().m_gap);
        self.placeAt(key, rect, |id, memory| Region::new(id, rect, Axis::Vertical, gap, Align::Start, None, memory))
    }

    pub(super) fn placeAt(&mut self, key: &str, rect: Rect, build: impl FnOnce(Id, Memory) -> Region) -> OpenPlace {
        self.flushItem();

        let id: Id = self.makeId(key);
        let memory: Memory = self.memory(id);
        self.pushRegion(build(id, memory));
        OpenPlace { m_id: id, m_rect: rect }
    }

    // the size its content took
    pub fn endPlace(&mut self, open: OpenPlace) -> Vec2 {
        let content: Vec2 = self.closeRegion().map_or(Vec2::ZERO, |region| region.content());

        self.m_gui.m_rects.insert(open.m_id, open.m_rect);
        content
    }

    pub fn beginLayer(&mut self, layer: Layer) -> OpenLayer {
        self.flushItem();

        let previous: Layer = self.m_gui.m_painter.setLayer(layer);
        OpenLayer { m_layer: previous, m_reveal: self.m_gui.m_reveal.take() }
    }

    pub fn endLayer(&mut self, open: OpenLayer) {
        self.flushItem();

        self.m_gui.m_reveal = open.m_reveal;

        self.m_gui.m_painter.setLayer(open.m_layer);
    }

    pub fn beginStack(&mut self, stack: Stack) -> OpenStack {
        let padding: Vec2 = Vec2::splat(self.theme().spacing.get(stack.m_padding));
        self.beginPadded(stack, padding, None, None)
    }

    pub fn beginRow(&mut self) -> OpenStack {
        let height: f32 = self.theme().sizes.row;
        self.beginPadded(Stack::horizontal(), Vec2::ZERO, Some(height), None)
    }

    pub(crate) fn beginPadded(
        &mut self,
        stack: Stack,
        padding: Vec2,
        cross: Option<f32>,
        limit: Option<f32>,
    ) -> OpenStack {
        let gap: f32 = self.theme().spacing.get(stack.m_gap);
        let size: Size = self.open("stack", padding, |id, rect, memory| {
            let least: Option<f32> = cross.map(|least| least - stack.m_axis.cross(padding) * 2.0);
            let known: Option<f32> = least.map(|least| least.max(memory.m_cross));
            Region::new(id, rect, stack.m_axis, gap, stack.m_align, known, memory).withLeast(least.unwrap_or(0.0))
        });
        OpenStack { m_size: size, m_padding: padding, m_limit: limit }
    }

    // rect taken and size of content
    pub fn endStack(&mut self, open: OpenStack) -> (Rect, Vec2) {
        self.close(open.m_size, open.m_padding, open.m_limit)
    }

    pub fn beginId(&mut self, key: impl std::hash::Hash) {
        let parent: Id = self.m_ids.last().copied().unwrap_or(Id::ROOT);
        self.m_ids.push(parent.with(key));
    }

    pub fn endId(&mut self) { self.m_ids.pop(); }

    pub fn beginGroup(&mut self) -> OpenBox { self.beginBox(Slot::Container) }

    pub(crate) fn beginBox(&mut self, slot: Slot) -> OpenBox {
        self.flushItem();

        let mark: Mark = self.m_gui.m_painter.reserve();
        let theme: Theme = self.m_gui.m_theme;
        let (pad, lift): (Vec2, f32) = (theme.style.card.pad(theme.spacing.md), casing::lift(&theme));
        let stack: OpenStack = self.beginPadded(Stack::vertical(), pad, None, None);
        let content: Rect = self.available();

        self.region().indent(theme.style.rows.indent);
        self.region().advance(lift);

        self.m_frame = Some(content.insetBy(-pad).splitTop(lift).1);

        let ground: Option<Color> = self.ground(Some(boxFill(&theme, slot)));
        OpenBox { m_stack: stack, m_mark: mark, m_slot: slot, m_lift: lift, m_ground: ground }
    }

    pub fn endGroup(&mut self, open: OpenBox) -> Rect {
        let (taken, _): (Rect, Vec2) = self.endStack(open.m_stack);

        self.ground(open.m_ground);

        let theme: Theme = self.m_gui.m_theme;
        let rect: Rect = taken.splitTop(open.m_lift).1;
        let fill: Color = boxFill(&theme, open.m_slot);
        let edge: Color = if open.m_slot == Slot::Container {
            theme.blockEdge()
        } else {
            theme.palette.get(Slot::Border)
        };
        self.m_gui.m_painter.fillMark(open.m_mark, |painter| {
            casing::casing(painter, &theme, rect, |painter, radius| {
                painter.framed(rect, radius, theme.sizes.border, fill, edge);
            });
        });
        rect
    }

    // sets the fill scroll views fade into and returns the one before
    pub(crate) fn ground(&mut self, fill: Option<Color>) -> Option<Color> {
        std::mem::replace(&mut self.m_gui.m_ground, fill)
    }

    pub fn beginInset(&mut self) -> OpenInset {
        self.flushItem();

        let room: Rect = self.available();
        let hang: f32 = self.region().hang(room);
        let outer: OpenStack = self.beginStack(Stack::horizontal().withGap(Space::None).withAlign(Align::Start));

        self.space(Space::Lg);

        let inner: OpenStack = self.fill().beginStack(Stack::vertical());

        self.region().m_hang = hang;
        OpenInset { m_outer: outer, m_inner: inner }
    }

    pub fn endInset(&mut self, open: OpenInset) {
        self.endStack(open.m_inner);

        self.endStack(open.m_outer);
    }

    pub(crate) fn beginSunk(&mut self) -> OpenSunk {
        self.flushItem();

        let mark: Mark = self.m_gui.m_painter.reserve();
        let indent: f32 = self.theme().style.rows.indent;
        let room: Rect = self.available();
        let reach: f32 = self.boxReach(room);
        let outer: OpenStack = self.beginStack(Stack::horizontal().withGap(Space::None).withAlign(Align::Start));

        self.region().outdent(reach);

        self.space(Space::Hair);

        let snug: f32 = self.theme().spacing.snug;
        let side: f32 = if reach > 0.0 {
            reach - self.theme().spacing.get(Space::Hair)
        } else {
            snug
        };
        let inner: OpenStack = self.fill().beginPadded(Stack::vertical(), Vec2::new(side, snug), None, None);

        self.region().indent(indent);

        OpenSunk { m_inset: OpenInset { m_outer: outer, m_inner: inner }, m_mark: mark, m_reach: reach }
    }

    // reach of nested box past rows
    pub(crate) fn boxReach(&mut self, rect: Rect) -> f32 {
        if self.region().hang(rect) > 0.0 {
            self.theme().style.section.reach
        } else {
            0.0
        }
    }

    pub(crate) fn endSunk(&mut self, open: OpenSunk) {
        self.endStack(open.m_inset.m_inner);

        self.space(Space::Hair);

        let (taken, _): (Rect, Vec2) = self.endStack(open.m_inset.m_outer);
        let rect: Rect = around(taken, self.region().hang(taken), open.m_reach);
        let theme: Theme = self.m_gui.m_theme;
        self.m_gui.m_painter.fillMark(open.m_mark, |painter| match theme.style.section.box_edge {
            Some(edge) => {
                let edge: Color = edge.color(&theme.palette);
                casing::casing(painter, &theme, rect, |painter, radius| {
                    painter.framed(rect, radius, theme.sizes.border, theme.insetFill(), edge);
                });
            }

            None => painter.roundRect(rect, theme.rounding.panel, theme.insetFill()),
        });
    }

    pub fn beginDisabled(&mut self, condition: bool) -> OpenFade {
        self.flushItem();

        let id: Id = self.makeId("disabled");
        let dim: f32 = self.dimness(id, !condition);
        let depth: u32 = u32::from(condition);
        let fade: OpenFade = self.beginFade(1.0);
        self.m_gui.m_painter.setDim(fade.m_dim * dim);

        self.m_disabled += depth;
        OpenFade { m_depth: depth, ..fade }
    }

    pub fn beginFade(&mut self, light: f32) -> OpenFade {
        self.flushItem();

        let previous: f32 = self.m_gui.m_painter.alpha();
        self.m_gui.m_painter.setAlpha(previous * light);
        OpenFade { m_alpha: previous, m_dim: self.m_gui.m_painter.dim(), m_depth: 0 }
    }

    pub fn endFade(&mut self, open: OpenFade) {
        self.flushItem();

        self.m_disabled -= open.m_depth;

        self.m_gui.m_painter.setDim(open.m_dim);
        self.m_gui.m_painter.setAlpha(open.m_alpha);
    }

    pub(crate) fn beginClip(&mut self, limit: Option<f32>, light: f32, stack: Stack) -> OpenClip {
        if let Some(height) = limit {
            let room: Rect = self.available();
            let reach: f32 = self.boxReach(room);
            let mut clip: Rect = around(room, self.region().hang(room), reach);
            clip.h = height;

            self.painter().pushClip(clip);
        }

        let fade: OpenFade = self.beginFade(light);
        let padding: Vec2 = Vec2::splat(self.theme().spacing.get(stack.m_padding));
        OpenClip { m_stack: self.beginPadded(stack, padding, None, limit), m_fade: fade, m_clipped: limit.is_some() }
    }

    pub(crate) fn endClip(&mut self, open: OpenClip) -> Vec2 {
        let (_, content): (Rect, Vec2) = self.endStack(open.m_stack);

        self.endFade(open.m_fade);

        if open.m_clipped {
            self.m_gui.m_painter.popClip();
        }
        content
    }
}
