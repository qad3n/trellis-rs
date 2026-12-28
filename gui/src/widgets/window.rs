use super::scroll::Scroll;
use super::{Look, glyph};
use crate::context::{Exit, Id, Ui};
use crate::headless::Role;
use crate::host::Cursor;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::Face;
use crate::theme::{Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// where a floating window sits, kept by id
#[derive(Clone, Copy, Debug, Default)]
struct Placement {
    m_rect: Option<Rect>,
}

// the rect moved and resized by this frame's drags and kept inside the screen
pub(crate) fn settle(rect: Rect, moved: Vec2, grown: Vec2, least: Vec2, screen: Rect) -> Rect {
    let size: Vec2 = (rect.size() + grown).max(least).min(screen.size());
    Rect::fromPosSize(rect.pos() + moved, size).keptInside(&screen)
}

// where the close cross sits at the end of a title band
pub(crate) fn closeRect(band: Rect) -> Rect { Rect::new(band.right() - band.h, band.y, band.h, band.h) }

// the close cross of a title band, its red hover fill stays under the accent rule like the band it sits in
pub(crate) fn closeMark(painter: &mut Painter, theme: &Theme, band: Rect, danger: f32) {
    let close: Rect = closeRect(band);
    let red: Color = theme.palette.get(Slot::Danger);
    let fill: Rect = Rect::new(close.x, close.y + theme.sizes.bar, close.w, close.h - theme.sizes.bar);
    painter.rect(fill, red.withAlpha(red.m_a * danger));

    let cross: Color = theme.palette.get(Slot::MutedText).lerp(theme.palette.get(Slot::Text), danger);
    glyph::cross(painter, close.center(), theme.sizes.icon, theme.sizes.border * 2.0, cross);
}

impl<'f> Ui<'f> {
    // a floating window with a title band, moved by the band and resized by its corner, open false closes it,
    // and so does its cross or an escape no other widget took while it is the window in front
    pub fn window(&mut self, title: &str, open: &mut bool, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        let theme: Theme = *self.theme();
        self.windowSized(title, Vec2::new(theme.sizes.window_width, theme.sizes.window_height), open, add)
    }

    // the same opening at the given size, kept inside the screen
    pub fn windowSized(
        &mut self,
        title: &str,
        size: Vec2,
        open: &mut bool,
        add: impl FnOnce(&mut Self),
    ) -> Response<'_, 'f> {
        let id: Id = self.makeId(("window", title));
        let screen: Rect = self.screen();
        let default: Vec2 = size.min(screen.size());
        let rect: Rect = self.kept::<Placement>(id).m_rect.unwrap_or(Rect::centered(screen.center(), default));
        if !*open {
            return self.add(ItemState::new(id, rect, true), Look::None);
        }

        // a window lights over its size as it opens and cuts out from its last look when closed
        let state: ItemState = self.floating(id, rect, |ui| {
            ui.surface(id, Exit::Cut, |ui| {
                ui.sheetScope(id, rect, None, |ui| ui.windowBody(id, rect, title, open, add))
            })
        });
        self.add(state, Look::None).note(Role::Window, title, false)
    }

    // the band, close and grip input, the frame and the scrolled body of an open window
    fn windowBody(
        &mut self,
        id: Id,
        rect: Rect,
        title: &str,
        open: &mut bool,
        add: impl FnOnce(&mut Self),
    ) -> ItemState {
        let theme: Theme = *self.theme();
        let screen: Rect = self.screen();
        let band: Rect = Rect::new(rect.x, rect.y, rect.w, theme.sizes.title_band);
        let corner: f32 = theme.sizes.grip * 2.0;
        let grip: Rect = Rect::new(rect.right() - corner, rect.bottom() - corner, corner, corner);

        let closed: ItemState = self.interact(id.with("close"), closeRect(band), Sense::click());
        let resize: ItemState = self.interact(id.with("grip"), grip, Sense::drag());
        let state: ItemState = self.interact(id.with("band"), band, Sense::drag());

        self.m_gui.m_windows.push(id);

        let dismissed: bool = self.m_gui.m_dismiss.take_if(|front| *front == id).is_some();
        if closed.m_clicked || dismissed {
            *open = false;
        }

        if resize.m_hovered || resize.m_dragged {
            self.setCursor(Cursor::ResizeRow);
        }

        let delta: Vec2 = self.events().delta();
        let moved: Vec2 = if state.m_dragged { delta } else { Vec2::ZERO };
        let grown: Vec2 = if resize.m_dragged { delta } else { Vec2::ZERO };
        let least: Vec2 = Vec2::splat(theme.sizes.window_min);
        let next: Rect = settle(rect, moved, grown, least, screen);
        self.kept::<Placement>(id).m_rect = Some(next);

        let danger: f32 = self.light(closed.m_id.with(super::lights::HOVER), closed.m_hovered);
        self.windowFrame(next, title, danger);

        let body: Rect = Rect::new(next.x, next.y + band.h, next.w, next.h - band.h);
        self.painter().pushClip(body);
        self.inside("body", body.inset(theme.spacing.md), |ui| {
            ui.fill().scroll(Scroll::Vertical, add);
        });
        self.painter().popClip();

        self.block(next);
        state
    }

    // the window background, band with its accent rule, title, close cross and resize mark
    fn windowFrame(&mut self, rect: Rect, title: &str, danger: f32) {
        let theme: Theme = *self.theme();
        let band: Rect = Rect::new(rect.x, rect.y, rect.w, theme.sizes.title_band);
        let size: f32 = theme.fonts.body;
        let room: f32 = (closeRect(band).x - band.x - theme.spacing.md * 2.0).max(0.0);
        let shown: String = self.fonts().ellipsize(Face::Sans, size, title, room).into_owned();
        let height: f32 = self.fonts().lineHeight(Face::Sans, size);
        let ink: Color = theme.palette.get(Slot::Text);
        let radius: f32 = theme.rounding.panel;
        let corner: f32 = theme.sizes.grip * 2.0;
        let mark: Vec2 = Vec2::new(rect.right(), rect.bottom()) - Vec2::splat(theme.sizes.grip * 0.5);

        let painter: &mut Painter = self.painter();
        painter.roundRect(rect, radius, theme.palette.get(Slot::Panel));
        painter.rect(band, theme.palette.get(Slot::TitleBar));
        painter.stroke(Rect::new(band.x, band.y, band.w, theme.sizes.bar), theme.palette.get(Slot::Accent));
        painter.hline(band.x, band.right(), band.bottom(), theme.sizes.border, theme.palette.get(Slot::Border));
        painter.text(
            Vec2::new(band.x + theme.spacing.md, band.center().y - height * 0.5),
            Face::Sans,
            size,
            &shown,
            ink,
        );
        closeMark(painter, &theme, band, danger);

        painter.line(mark - Vec2::new(corner, 0.0), mark - Vec2::new(0.0, corner), theme.sizes.border, ink);
        painter.border(rect, radius, theme.sizes.border, theme.palette.get(Slot::Border));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::new(0.0, 0.0, 40.0, 30.0);

    #[test]
    fn windowsStayOnScreenAndAboveTheirLeastSize() {
        let rect: Rect = Rect::new(5.0, 5.0, 20.0, 10.0);
        let least: Vec2 = Vec2::splat(8.0);
        assert_eq!(settle(rect, Vec2::new(2.0, 1.0), Vec2::ZERO, least, SCREEN), Rect::new(7.0, 6.0, 20.0, 10.0));
        assert_eq!(settle(rect, Vec2::new(30.0, 0.0), Vec2::ZERO, least, SCREEN).x, 20.0);
        assert_eq!(settle(rect, Vec2::ZERO, Vec2::new(-30.0, -30.0), least, SCREEN).size(), least);
    }
}
