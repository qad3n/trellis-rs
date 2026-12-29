use super::tree::Drop;
use super::{Action, Dock, geometry};
use crate::context::{Exit, Ui};
use crate::host::PointerButton;
use crate::input::{Button, Key, Shortcut};
use crate::paint::{Layer, Painter};
use crate::text::{Face, TextStyle};
use crate::theme::{Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod look {
    pub const HALF: f32 = 0.5;
}

impl Dock {
    // while a tab is dragged the landing spot lights up, letting go lands it there and escape cancels
    pub(crate) fn drawDrag(&mut self, ui: &mut Ui<'_>) {
        let Some(carry) = self.m_drag.take() else {
            return;
        };

        let primary: Button = *ui.events().button(PointerButton::Primary);
        let cancelled: bool = ui.eventsMut().take(Shortcut::plain(Key::Escape));
        let lost: bool = !primary.m_down && !primary.m_released;
        let Some(pointer) = ui.events().pointer().filter(|_| !cancelled && !lost) else {
            // a tab moved along its strip goes back
            if let Some(stack) = self.stackMut(carry.m_stack) {
                stack.shift(&carry.m_view, carry.m_index);
            }

            ui.repaint();
            return;
        };

        let view: &str = &carry.m_view;
        let theme: Theme = *ui.theme();
        let drop: Drop = self.target(view, pointer, &theme);
        let landing: Option<Rect> = self.landing(drop, view);
        self.paintDrag(ui, landing, view, pointer);

        if primary.m_released {
            self.m_actions.push(Action::Land(view.to_string(), drop));
            return;
        }

        self.m_drag = Some(carry);

        ui.repaint();
    }

    // a drag that stays on its own tab strip changes nothing
    fn target(&self, view: &str, pointer: Vec2, theme: &Theme) -> Drop {
        let strip: f32 = theme.style.tabs.band(theme.sizes.title_band);
        let home: Option<u32> = self.m_root.holder(view).filter(|id| {
            let held =
                |(known, rect): &(u32, Rect)| known == id && Rect::new(rect.x, rect.y, rect.w, strip).contains(pointer);
            self.m_stacks.iter().any(held)
        });
        match home {
            Some(id) => Drop::Join(id),
            None => geometry::aim(pointer, self.m_area, &self.m_stacks, strip, theme.spacing.lg),
        }
    }

    // the rect a drop would fill, a drop outside the dock fills nothing
    fn landing(&self, drop: Drop, view: &str) -> Option<Rect> {
        let stackRect = |id: u32| self.m_stacks.iter().find(|(known, _)| *known == id).map(|(_, rect)| *rect);
        match drop {
            // already there
            Drop::Join(id) if self.holder(view) == Some(id) => None,
            Drop::Join(id) => stackRect(id),
            Drop::Split(id, side) => stackRect(id).map(|rect| geometry::sideRect(rect, side, look::HALF)),
            Drop::Edge(side) => Some(geometry::sideRect(self.m_area, side, self.edgeShare(view, side))),
            Drop::Outside => None,
        }
    }

    // the landing preview and a ghost of the tab under the pointer, above everything else
    fn paintDrag(&self, ui: &mut Ui<'_>, landing: Option<Rect>, view: &str, pointer: Vec2) {
        let skin: Style = ui.theme().style;
        let theme: Theme = *ui.theme();
        let title: &str = self.view(view).map_or(view, |known| known.m_title.as_str());
        let size: Vec2 = ui.measure(TextStyle::Body, title);
        let accent: Color = theme.palette.get(Slot::Accent);
        let previous: Layer = ui.m_gui.m_painter.setLayer(Layer::Tooltips);
        let id: crate::Id = self.m_id.with("drop");
        let lit: f32 = ui.light(id, landing.is_some());
        let anchor: Vec2 = self.m_area.pos();
        // the preview glides between landing spots and fades once the drag lets go
        ui.surface(id, Exit::Release, |ui| {
            let Some(rect) = landing else {
                return;
            };

            let shown: Rect = ui.anchored(id, anchor, rect, false);
            let painter: &mut Painter = ui.painter();
            painter.pushUnsnapped();
            painter.rect(shown, accent.withAlpha(skin.drop.preview * lit));
            painter.border(shown, 0.0, theme.sizes.border * skin.drop.outline, accent.withAlpha(lit));
            painter.popUnsnapped();
        });

        let screen: Rect = ui.screen();
        let painter: &mut Painter = ui.painter();
        let pad: f32 = theme.spacing.sm;
        let rect: Rect =
            Rect::fromPosSize(pointer + Vec2::splat(pad), size + Vec2::splat(pad * 2.0)).keptInside(&screen);
        painter.rect(rect, theme.palette.get(Slot::TitleBar));
        painter.border(rect, 0.0, theme.sizes.border, accent);
        painter.text(rect.pos() + Vec2::splat(pad), Face::Sans, theme.fonts.body, title, theme.palette.get(Slot::Text));
        painter.setLayer(previous);
    }
}
