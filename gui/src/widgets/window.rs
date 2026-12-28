use super::scroll::Scroll;
use super::{Look, glyph};
use crate::context::{Exit, Id, Ui};
use crate::headless::Role;
use crate::host::Cursor;
use crate::layout::Align;
use crate::motion::Part;
use crate::paint::{BoxMetrics, Painter};
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Slot, Style, Theme};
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

// the close cross of a title band, its red hover fill stays above the accent rule like the band it sits in
pub(crate) fn closeMark(painter: &mut Painter, theme: &Theme, band: Rect, danger: f32) {
    let skin: Style = theme.style;
    let close: Rect = closeRect(band);
    let red: Color = theme.palette.get(Slot::Danger);
    let fill: Rect = Rect::new(close.x, close.y, close.w, close.h - theme.sizes.bar);
    painter.rect(fill, red.withAlpha(red.m_a * danger));

    let cross: Color = theme.palette.get(Slot::MutedText).lerp(theme.palette.get(Slot::Text), danger);
    glyph::cross(painter, close.center(), theme.sizes.icon, theme.sizes.border * skin.glyph.stroke, cross, &skin);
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
            ui.surface(id, ui.exit(Part::Window, Exit::Cut), |ui| {
                ui.sheetScope(Part::Window, id, rect, None, |ui| ui.windowBody(id, rect, title, open, add))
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
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let screen: Rect = self.screen();
        let band: Rect = Rect::new(rect.x, rect.y, rect.w, theme.sizes.title_band);
        let corner: f32 = theme.sizes.grip * skin.window.corner;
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

        let danger: f32 = self.lightOf(Part::Hover, closed.m_id.with(super::lights::HOVER), closed.m_hovered);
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
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let band: Rect = Rect::new(rect.x, rect.y, rect.w, theme.sizes.title_band);
        let pad: f32 = theme.spacing.md;
        let room: Rect = Rect::new(band.x + pad, band.y, (closeRect(band).x - band.x - pad * 2.0).max(0.0), band.h);
        let ink: Color = theme.palette.get(Slot::Text);
        let radius: f32 = theme.rounding.panel;
        let corner: f32 = theme.sizes.grip * skin.window.corner;
        let mark: Vec2 = Vec2::new(rect.right(), rect.bottom()) - Vec2::splat(theme.sizes.grip * 0.5);
        let painter: &mut Painter = self.painter();
        let border: f32 = theme.sizes.border;
        let metrics: BoxMetrics = painter.metrics(rect, radius, border);

        painter.framed(rect, radius, border, theme.palette.get(Slot::Window), theme.palette.get(Slot::Border));

        super::bandIn(painter, &theme, &metrics, band.h, theme.glow());

        closeMark(painter, &theme, band, danger);

        let body: Rect = Rect::new(rect.x, band.bottom(), rect.w, rect.h - band.h);
        painter.part(&metrics, body, theme.panelFill());
        painter.footShade(&metrics, theme.panelFill());
        painter.line(mark - Vec2::new(corner, 0.0), mark - Vec2::new(0.0, corner), border, ink);

        self.caption(room, title, TextStyle::Heading, Align::Start, ink);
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
