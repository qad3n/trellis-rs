use super::open::{OpenBox, OpenFade, OpenInset, OpenPlace, OpenStack};
use super::{Id, Ui};
use crate::headless::Role;
use crate::host::Cursor;
use crate::layout::{Align, Axis, Memory, Region, Size, Stack, around, split};
use crate::paint::{Layer, Painter};
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::shape::LabelPlace;
use crate::theme::style::RowsStyle;
use crate::theme::{Slot, Space, Theme};
use crate::widgets::casing;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// a drag handle between two panes laid out this frame, index is the pane on its left
struct Edge {
    m_index: usize,
    m_id: Id,
    m_lit: bool,
}

impl Ui<'_> {
    // opens a child region where the parent would put its next item
    pub(crate) fn open(&mut self, key: &str, padding: Vec2, build: impl FnOnce(Id, Rect, Memory) -> Region) -> Size {
        self.flushItem();

        let id: Id = self.makeId(key);
        let memory: Memory = self.memory(id);
        let last: Option<Rect> = self.lastRect(id);
        let parent: &mut Region = self.region();
        if let Some(last) = last {
            let main: f32 = parent.axis().main(last.size());
            parent.reserve(main);
        }

        let size: Size = std::mem::take(&mut parent.m_next);
        let outer: Rect = parent.peek(size);
        let hang: f32 = if padding.x > 0.0 {
            0.0
        } else {
            parent.hang(outer)
        };
        let trim: bool = hang > 0.0 && parent.trims(outer);
        let mut region: Region = build(id, outer.insetBy(padding), memory).hung(hang);
        region.m_trim = trim;

        self.pushRegion(region);
        size
    }

    // closes the child region and gives its size to the parent, a limit caps the main axis
    pub(crate) fn close(&mut self, size: Size, padding: Vec2, limit: Option<f32>) -> (Rect, Vec2) {
        let Some(region) = self.closeRegion() else {
            tracing::warn!("scope closed with no open region");
            return (Rect::new(0.0, 0.0, 0.0, 0.0), Vec2::ZERO);
        };

        let content: Vec2 = region.content() + padding * 2.0;
        let parent: &mut Region = self.region();
        let axis: Axis = parent.axis();
        let main: f32 = limit.map_or(axis.main(content), |limit| limit.min(axis.main(content)));
        let align: Align = if parent.align() == Align::Stretch {
            Align::Stretch
        } else {
            Align::Start
        };
        let rect: Rect = parent.place(size, axis.vec(main, axis.cross(content)), align);
        self.m_gui.m_rects.insert(region.m_id, rect);

        if self.m_gui.m_debug {
            self.outline(rect, region.overflowed());
        }
        (rect, content)
    }

    pub(crate) fn scope<R>(&mut self, stack: Stack, cross: Option<f32>, add: impl FnOnce(&mut Self) -> R) -> (R, Rect) {
        let (result, rect, _): (R, Rect, Vec2) = self.scopeLimited(stack, cross, None, add);
        (result, rect)
    }

    pub(crate) fn scopeLimited<R>(
        &mut self,
        stack: Stack,
        cross: Option<f32>,
        limit: Option<f32>,
        add: impl FnOnce(&mut Self) -> R,
    ) -> (R, Rect, Vec2) {
        let padding: Vec2 = Vec2::splat(self.theme().spacing.get(stack.m_padding));
        self.scopePadded(stack, padding, cross, limit, add)
    }

    pub(crate) fn scopePadded<R>(
        &mut self,
        stack: Stack,
        padding: Vec2,
        cross: Option<f32>,
        limit: Option<f32>,
        add: impl FnOnce(&mut Self) -> R,
    ) -> (R, Rect, Vec2) {
        let open: OpenStack = self.beginPadded(stack, padding, cross, limit);
        let result: R = add(self);
        let (rect, content): (Rect, Vec2) = self.endStack(open);
        (result, rect, content)
    }

    pub fn stack<R>(&mut self, stack: Stack, add: impl FnOnce(&mut Self) -> R) -> R { self.scope(stack, None, add).0 }

    pub fn vertical<R>(&mut self, add: impl FnOnce(&mut Self) -> R) -> R { self.stack(Stack::vertical(), add) }

    pub fn horizontal<R>(&mut self, add: impl FnOnce(&mut Self) -> R) -> R { self.stack(Stack::horizontal(), add) }

    // a horizontal line of controls at least one row tall with items centred on it
    pub fn row<R>(&mut self, add: impl FnOnce(&mut Self) -> R) -> R {
        let height: f32 = self.theme().sizes.row;
        self.scope(Stack::horizontal(), Some(height), add).0
    }

    // a row of controls that moves the ones that no longer fit onto a new line below
    pub fn wrap<R>(&mut self, add: impl FnOnce(&mut Self) -> R) -> R {
        let theme: &Theme = self.theme();
        let (line, gap): (f32, f32) = (theme.sizes.row, theme.spacing.sm);
        let size: Size = self.open("wrap", Vec2::ZERO, |id, rect, memory| Region::wrap(id, rect, gap, line, memory));
        let result: R = add(self);

        self.close(size, Vec2::ZERO, None);
        result
    }

    // side by side vertical columns, the closure runs once per column with its index
    pub fn columns(&mut self, sizes: &[Size], add: impl FnMut(&mut Self, usize)) { self.lanes(sizes, false, add); }

    // columns whose fixed widths the hand drags at their edges, kept while the view is hidden
    pub fn panes(&mut self, sizes: &[Size], add: impl FnMut(&mut Self, usize)) { self.lanes(sizes, true, add); }

    fn lanes(&mut self, sizes: &[Size], resizable: bool, mut add: impl FnMut(&mut Self, usize)) {
        self.flushItem();

        let space: f32 = self.theme().spacing.sm;
        let id: Id = self.makeId("columns");
        let parent: &mut Region = self.region();
        let size: Size = std::mem::take(&mut parent.m_next);
        let outer: Rect = parent.peek(size);
        // check boxes of every column have room
        let hang: f32 = parent.hang(outer);
        // keep row pitch of box
        let pitch: f32 = if hang > 0.0 { parent.gap() } else { space };
        // leave room for nested boxes
        let reach: f32 = self.boxReach(outer);
        let gap: f32 = if hang > 0.0 {
            hang + reach * 2.0 + self.theme().spacing.xs
        } else {
            space
        };

        let mut sizes: Vec<Size> = sizes.to_vec();
        let edges: Vec<Edge> = if resizable {
            self.grips(id, &mut sizes, outer, gap)
        } else {
            Vec::new()
        };
        let widths: Vec<f32> = split(outer.w, &sizes, gap);
        // columns as tall as their content reach past the room left
        let painter: &Painter = &self.m_gui.m_painter;
        let sight: Rect = match painter.clip().filter(|_| size == Size::Auto) {
            Some(clip) => clip.translated(-painter.origin()),
            None => outer,
        };

        let mut x: f32 = outer.x;
        let mut height: f32 = 0.0;
        for (index, width) in widths.iter().copied().enumerate() {
            let column: Id = id.with(index);
            let memory: Memory = self.memory(column);
            let rect: Rect = Rect::new(x, outer.y, width, outer.h);
            let region: Region = Region::new(column, rect, Axis::Vertical, pitch, Align::Stretch, None, memory);
            self.pushRegion(region.hung(hang));

            // content wider than its column is cut at the edge instead of drawing over the next one
            self.m_gui.m_painter.pushClip(around(Rect::new(x, sight.y, width, sight.h), hang, reach));

            add(self, index);

            let closed: Option<Region> = self.closeRegion();

            self.m_gui.m_painter.popClip();

            if let Some(region) = closed {
                height = height.max(region.content().y);
            }
            x += width + gap;
        }

        self.paintGrips(&edges, &widths, outer, gap);

        let rect: Rect = self.region().place(size, Vec2::new(outer.w, height), Align::Stretch);
        self.m_gui.m_rects.insert(id, rect);
    }

    // fixed columns take the width the hand left them at, an edge next to one drags it and the rest give the room
    fn grips(&mut self, id: Id, sizes: &mut [Size], outer: Rect, gap: f32) -> Vec<Edge> {
        let theme: Theme = *self.theme();
        for (index, size) in sizes.iter_mut().enumerate() {
            if let Size::Fixed(width) = size {
                *width = self.kept::<Option<f32>>(id.with(("pane", index))).unwrap_or(*width);
            }
        }

        let widths: Vec<f32> = split(outer.w, sizes, gap);
        let flexible: f32 = sizes.iter().zip(&widths).filter(|(size, _)| !fixed(size)).map(|(_, width)| width).sum();
        let mut edges: Vec<Edge> = Vec::new();
        let mut left: f32 = outer.x;
        for index in 0..widths.len().saturating_sub(1) {
            let start: f32 = left;
            let at: f32 = start + widths[index] + gap * 0.5;
            let right: f32 = at + gap * 0.5 + widths[index + 1];

            left = at + gap * 0.5;

            let leading: bool = fixed(&sizes[index]);
            if !leading && !fixed(&sizes[index + 1]) {
                continue;
            }

            let grip: Id = id.with(("grip", index));
            let handle: Rect = Rect::new(at - theme.sizes.grip * 0.5, outer.y, theme.sizes.grip, outer.h);
            let (lit, held): (bool, Option<Vec2>) = self.grip(grip, handle);
            edges.push(Edge { m_index: index, m_id: grip, m_lit: lit });
            let Some(pointer) = held else {
                continue;
            };

            let target: usize = if leading { index } else { index + 1 };
            let wanted: f32 = if leading {
                pointer.x - gap * 0.5 - start
            } else {
                right - pointer.x - gap * 0.5
            };
            let least: f32 = theme.sizes.pane;
            let most: f32 = (widths[target] + flexible - least).max(least);
            let width: f32 = wanted.clamp(least, most);
            *self.kept::<Option<f32>>(id.with(("pane", target))) = Some(width);
            sizes[target] = Size::Fixed(width);

            self.repaint();
        }
        edges
    }

    // an edge the hand drags sideways, returns whether it is lit and the pointer while held
    pub fn grip(&mut self, id: Id, handle: Rect) -> (bool, Option<Vec2>) {
        let state: ItemState = self.interact(id, handle, Sense::drag());
        self.note(&state, Role::Splitter, "", false, Some("Drag to resize the panels on both sides"));

        let lit: bool = state.m_hovered || state.m_dragged;
        if lit {
            self.setCursor(Cursor::ResizeColumn);
        }

        (lit, self.events().pointer().filter(|_| state.m_dragged))
    }

    fn paintGrips(&mut self, edges: &[Edge], widths: &[f32], outer: Rect, gap: f32) {
        let theme: Theme = *self.theme();
        let accent: Color = theme.palette.get(Slot::Accent);
        for edge in edges {
            let light: f32 = self.light(edge.m_id, edge.m_lit);
            let before: f32 = widths[..=edge.m_index].iter().sum();
            let at: f32 = outer.x + before + gap * (edge.m_index as f32 + 0.5);
            let color: Color = accent.withAlpha(accent.m_a * light);
            self.painter().vline(at, outer.y, outer.bottom(), theme.sizes.border, color);
        }
    }

    // equal columns that fill row by row
    pub fn grid<R>(&mut self, columns: usize, add: impl FnOnce(&mut Self) -> R) -> R {
        let gap: f32 = self.theme().spacing.sm;
        let size: Size = self.open("grid", Vec2::ZERO, |id, rect, memory| Region::grid(id, rect, columns, gap, memory));
        let result: R = add(self);

        self.close(size, Vec2::ZERO, None);
        result
    }

    // a stack of fields whose labels share one column as wide as the widest label
    pub fn form<R>(&mut self, add: impl FnOnce(&mut Self) -> R) -> R {
        self.stack(Stack::vertical(), |ui| {
            ui.region().m_form = true;
            add(ui)
        })
    }

    // one label and field row, the field takes what the label column leaves
    pub fn field<R>(&mut self, label: &str, add: impl FnOnce(&mut Self) -> R) -> R { self.fieldRow(label, None, add) }

    // the same with a hint on the label, for forms whose fields explain themselves on hover
    pub fn fieldTip<R>(&mut self, label: &str, tip: &str, add: impl FnOnce(&mut Self) -> R) -> R {
        self.fieldRow(label, Some(tip), add)
    }

    fn fieldRow<R>(&mut self, label: &str, tip: Option<&str>, add: impl FnOnce(&mut Self) -> R) -> R {
        self.flushItem();

        if self.theme().style.rows.place == LabelPlace::Above {
            return self.fieldBelow(label, tip, add);
        }

        let own: f32 = self.measure(TextStyle::Strong, label).x;
        let column: f32 = match self.m_regions.iter_mut().rev().find(|region| region.m_form) {
            Some(form) => {
                form.m_label = form.m_label.max(own);
                form.memory().m_label.max(own)
            }

            None => own,
        };

        let height: f32 = self.theme().sizes.row;
        let line: f32 = self.theme().sizes.entry;
        let stack: Stack = Stack::horizontal().withGap(Space::Md).withAlign(Align::Start);
        self.id(label, |ui| {
            ui.scope(stack, Some(height), |ui| {
                // the label centres on the first line, a control high, so fields with hints below still line up
                ui.size(Size::Fixed(column)).scope(Stack::horizontal(), Some(line), |ui| {
                    let shown: Response<'_, '_> = ui.text(label, TextStyle::Strong, Slot::Text);
                    if let Some(tip) = tip {
                        shown.tip(tip);
                    }
                });
                ui.fill().vertical(|ui| {
                    ui.region().m_lead = line;
                    add(ui)
                })
            })
            .0
        })
    }

    fn fieldBelow<R>(&mut self, label: &str, tip: Option<&str>, add: impl FnOnce(&mut Self) -> R) -> R {
        let rows: RowsStyle = self.theme().style.rows;
        let width: Size = rows.width.map_or(Size::Fill, Size::Fixed);
        let outer: Stack = Stack::horizontal().withGap(Space::None).withAlign(Align::Start);
        self.id(label, |ui| {
            ui.stack(outer, |ui| {
                ui.size(width).stack(Stack::vertical().withGap(Space::None), |ui| {
                    let line: Stack = Stack::horizontal().withAlign(Align::Center);
                    ui.scope(line, Some(rows.above), |ui| {
                        let shown: Response<'_, '_> = ui.text(label, rows.name, Slot::Text);
                        if let Some(tip) = tip {
                            shown.tip(tip);
                        }

                        if let Some(item) = ui.item() {
                            item.m_state.m_rect = item.m_state.m_rect.translated(Vec2::new(0.0, -rows.lift));
                        }
                    });
                    let result: R = ui.vertical(add);

                    ui.region().advance(rows.below);
                    result
                })
            })
        })
    }

    // empty room that takes what the stack has left, to push later items to the end
    pub fn spacer(&mut self) {
        self.fill();

        self.place(Vec2::ZERO);
    }

    pub fn space(&mut self, space: Space) {
        self.flushItem();

        let amount: f32 = self.theme().spacing.get(space);
        self.region().advance(amount);
    }

    // next item touches one before it
    pub(crate) fn abut(&mut self) {
        self.flushItem();

        self.region().abut();
    }

    // ends box of a menu block and returns frame of next one below it
    pub(crate) fn splitBox(&mut self) -> Option<Rect> {
        let depth: usize = self.m_regions.len();
        if self.m_split.as_ref().is_none_or(|split| split.m_depth != depth) {
            return None;
        }

        self.abut();

        let theme: Theme = *self.theme();
        let pad: f32 = theme.style.card.pad(theme.style.blocks.pad).y;
        let end: f32 = self.available().y + pad;
        let gap: f32 = theme.style.blocks.below() + casing::lift(&theme);
        self.region().advance(pad * 2.0 + gap);

        self.m_split.as_mut().map(|split| split.cut(end, end + gap))
    }

    // a thin line across the stack
    pub fn separator(&mut self) {
        let theme: &Theme = self.theme();
        let (thickness, color): (f32, Color) = (theme.sizes.border, theme.divider());
        let axis: Axis = self.region().axis();
        // menu rows sit flush so a rule between them brings its own room
        let menu: bool = crate::widgets::popup::current(self).is_some();
        if menu {
            self.space(Space::Xs);
        }

        self.flushItem();

        let region: &mut Region = self.region();
        let size: Size = std::mem::take(&mut region.m_next);
        let rect: Rect = region.place(size, axis.vec(thickness, 0.0), Align::Stretch);
        self.m_gui.m_painter.stroke(rect, color);

        if menu {
            self.space(Space::Xs);
        }
    }

    // a debug outline over everything, red for a row that overflowed
    fn outline(&mut self, rect: Rect, overflowed: bool) {
        let slot: Slot = if overflowed {
            Slot::Danger
        } else {
            Slot::Accent
        };
        let (ink, border): (Color, f32) = (self.color(slot), self.theme().sizes.border);
        let previous: Layer = self.m_gui.m_painter.setLayer(Layer::Tooltips);

        self.m_gui.m_painter.border(rect, border, ink);
        self.m_gui.m_painter.setLayer(previous);
    }

    // a thin line across the stack led by a small title, to split a long form into named parts
    pub fn rule(&mut self, title: &str) {
        let (thickness, color): (f32, Color) = (self.theme().sizes.border, self.theme().divider());
        self.stack(Stack::horizontal(), |ui| {
            if !title.is_empty() {
                ui.text(title, TextStyle::Small, Slot::MutedText);
            }

            let line: Rect = ui.fill().place(Vec2::new(0.0, thickness));
            ui.painter().stroke(line, color);
        });
    }

    // a padded box with a title over its content, for a few related fields that belong together
    pub fn card<R>(&mut self, title: &str, add: impl FnOnce(&mut Self) -> R) -> R {
        self.id(("card", title), |ui| {
            ui.boxed(Slot::Container, |ui| {
                ui.header(title);
                add(ui)
            })
            .0
        })
    }

    // a padded container with its own background
    pub fn group<R>(&mut self, add: impl FnOnce(&mut Self) -> R) -> R { self.boxed(Slot::Container, add).0 }

    // a padded box filled with a palette slot behind its content, returns the rect it took
    pub(crate) fn boxed<R>(&mut self, slot: Slot, add: impl FnOnce(&mut Self) -> R) -> (R, Rect) {
        let open: OpenBox = self.beginBox(slot);
        let result: R = add(self);
        (result, self.endGroup(open))
    }

    // content pushed in from the left by one indent step
    pub fn inset<R>(&mut self, add: impl FnOnce(&mut Self) -> R) -> R {
        let open: OpenInset = self.beginInset();
        let result: R = add(self);

        self.endInset(open);
        result
    }

    // everything inside draws dimmed and ignores input in this frame while the condition holds
    pub fn disabled<R>(&mut self, condition: bool, add: impl FnOnce(&mut Self) -> R) -> R {
        let open: OpenFade = self.beginDisabled(condition);
        let result: R = add(self);

        self.endFade(open);
        result
    }

    // no input reach content and nothing dim
    pub(crate) fn sealed<R>(&mut self, condition: bool, add: impl FnOnce(&mut Self) -> R) -> R {
        self.flushItem();

        let depth: u32 = u32::from(condition);
        self.m_muted += depth;

        let result: R = add(self);

        self.flushItem();

        self.m_muted -= depth;
        result
    }

    // draws the content into another layer at the current place in the layout
    pub fn layer<R>(&mut self, layer: Layer, add: impl FnOnce(&mut Self) -> R) -> R {
        self.flushItem();

        let previous: Layer = self.m_gui.m_painter.setLayer(layer);
        // items above the page never scroll it
        let reveal: Option<Rect> = self.m_gui.m_reveal.take();
        let result: R = add(self);

        self.flushItem();

        self.m_gui.m_reveal = reveal;

        self.m_gui.m_painter.setLayer(previous);
        result
    }

    // a free standing region at a rect in a layer, such as a popup, that blocks hover below it
    pub fn area<R>(&mut self, layer: Layer, rect: Rect, add: impl FnOnce(&mut Self) -> R) -> R {
        self.layer(layer, |ui| {
            ui.m_gui.m_painter.pushClip(rect);

            let (result, _): (R, Vec2) = ui.inside("area", rect, add);

            ui.m_gui.m_painter.popClip();

            ui.block(rect);
            result
        })
    }

    // a vertical region at a given rect outside the flow, returns what its content measured
    pub fn inside<R>(&mut self, key: &str, rect: Rect, add: impl FnOnce(&mut Self) -> R) -> (R, Vec2) {
        self.stackAt(key, rect, Stack::vertical(), add)
    }

    // a stack at a given rect outside the flow, returns what its content measured with padding
    pub fn stackAt<R>(&mut self, key: &str, rect: Rect, stack: Stack, add: impl FnOnce(&mut Self) -> R) -> (R, Vec2) {
        let theme: &Theme = self.theme();
        let (gap, padding): (f32, f32) = (theme.spacing.get(stack.m_gap), theme.spacing.get(stack.m_padding));
        let inner: Rect = rect.inset(padding);
        let cross: Option<f32> = match stack.m_axis {
            Axis::Horizontal => Some(inner.h),
            Axis::Vertical => None,
        };
        let open: OpenPlace = self
            .placeAt(key, rect, |id, memory| Region::new(id, inner, stack.m_axis, gap, stack.m_align, cross, memory));
        let result: R = add(self);
        (result, self.endPlace(open) + Vec2::splat(padding * 2.0))
    }
}

fn fixed(size: &Size) -> bool { matches!(size, Size::Fixed(_)) }
