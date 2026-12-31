use crate::context::{Exit, Hold, Id, Ui};
use crate::host::PointerButton;
use crate::input::{Key, Shortcut};
use crate::layout::Stack;
use crate::motion::Part;
use crate::paint::{Layer, Painter};
use crate::theme::{Space, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, spring};

// where a popup opens against its anchor
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Below,
    // right edges in line
    BelowEnd,
    // left of anchor and level with it
    Aside,
    Right,
    // a panel past a gap that only fades in
    Beside,
}

impl Side {
    fn under(self) -> bool { matches!(self, Side::Below | Side::BelowEnd) }
}

// open flag, last size and open submenu of one popup kept by id
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PopupState {
    pub(crate) m_open: bool,
    pub(crate) m_at: Vec2,
    pub(crate) m_child: Option<Id>,
    m_size: Vec2,
    m_want: f32,
    // how far rows taller than the screen moved up
    m_scroll: f32,
}

pub(crate) fn opened(ui: &mut Ui<'_>, id: Id) -> bool { ui.state::<PopupState>(id).m_open }

pub(crate) fn set(ui: &mut Ui<'_>, id: Id, open: bool) {
    let state: &mut PopupState = ui.state::<PopupState>(id);
    state.m_open = open;
    if !open {
        state.m_child = None;
    }
}

pub(crate) fn toggle(ui: &mut Ui<'_>, id: Id) {
    let open: bool = opened(ui, id);
    set(ui, id, !open);
}

// asks the running popup for at least this width next frame
pub(crate) fn want(ui: &mut Ui<'_>, width: f32) { ui.m_popups.m_want = ui.m_popups.m_want.max(width); }

// the popup id whose body is running, if any
pub(crate) fn current(ui: &Ui<'_>) -> Option<Id> { ui.m_popups.m_stack.last().copied() }

// below the anchor or to its right and kept on screen
pub(crate) fn place(anchor: Rect, size: Vec2, screen: Rect, side: Side, skin: &Style) -> Rect {
    let (x, y): (f32, f32) = match side {
        // a popup with no room below moves up over its anchor
        Side::Below => (anchor.x, anchor.bottom() + skin.popup.gap),
        Side::BelowEnd => (anchor.right() - size.x, anchor.bottom() + skin.popup.gap),
        Side::Aside => (anchor.x - size.x, anchor.y),

        Side::Right | Side::Beside => {
            let gap: f32 = if side == Side::Beside {
                skin.popup.beside
            } else {
                0.0
            };
            let right: bool = anchor.right() + gap + size.x <= screen.right();
            let x: f32 = if right {
                anchor.right() + gap
            } else {
                anchor.x - size.x - gap
            };
            (x, anchor.y)
        }
    };
    Rect::fromPosSize(Vec2::new(x, y), size).keptInside(&screen)
}

// the height a popup may take, one taller than the screen stays below its anchor where most of the screen is
fn room(anchor: Rect, height: f32, screen: Rect, side: Side, skin: &Style) -> f32 {
    let below: f32 = screen.bottom() - anchor.bottom() - skin.popup.gap;
    if side.under() && height > screen.h && below > screen.h * 0.5 {
        return below;
    }
    screen.h
}

// true with the pointer on a popup or on what opened it
pub(crate) fn holds(ui: &Ui<'_>, anchor: Rect) -> bool {
    let gui: &crate::Gui = &*ui.m_gui;
    gui.m_input.pointer().is_some_and(|point| {
        let popups: bool = gui.m_popupRects.iter().chain(&gui.m_lastPopupRects).any(|area| area.contains(point));
        popups || anchor.contains(point)
    })
}

// rows of a popup, end ones may reach over its edge
pub(crate) fn rows(ui: &mut Ui<'_>, add: impl FnOnce(&mut Ui<'_>)) {
    let theme: Theme = *ui.theme();
    let lap: f32 = if theme.style.popup.lap {
        theme.sizes.border
    } else {
        0.0
    };
    ui.region().advance(-lap);

    add(ui);

    ui.flushItem();
    ui.region().advance(-lap);
}

// draws an open popup by its anchor, closing it on escape, a press outside every popup or a menu action
pub(crate) fn show<'f>(
    ui: &mut Ui<'f>,
    id: Id,
    anchor: Rect,
    side: Side,
    width: f32,
    add: impl FnOnce(&mut Ui<'f>),
) -> bool {
    let skin: Style = ui.theme().style;
    let saved: PopupState = *ui.state::<PopupState>(id);
    if !saved.m_open {
        return false;
    }

    // an anchor scrolled out of sight takes its popup along
    let sight: Rect = ui.m_gui.m_painter.clip().unwrap_or(ui.screen()).intersection(&ui.screen());
    let covered: bool = anchor.h > 0.0 && sight.intersection(&anchor).h <= 0.0;
    if covered {
        set(ui, id, false);
        return false;
    }

    let theme: Theme = *ui.theme();
    let pad: Vec2 = Vec2::new(theme.sizes.border, theme.sizes.border + skin.popup.pad);
    let height: f32 = if saved.m_size.y > 0.0 {
        saved.m_size.y
    } else {
        theme.sizes.control
    };
    let size: Vec2 = Vec2::new(width.max(saved.m_want), height);
    let screen: Rect = ui.screen();
    let shown: Vec2 = Vec2::new(size.x, height.min(room(anchor, height, screen, side, &skin)));
    let rect: Rect = place(anchor, shown, screen, side, &skin);
    let limit: f32 = (height - shown.y).max(0.0);
    let scroll: f32 = saved.m_scroll.clamp(0.0, limit);
    let layer: Layer = ui.m_gui.m_painter.layer().max(Layer::Popups);

    ui.m_gui.m_popupRects.push(rect);

    let outer: f32 = std::mem::replace(&mut ui.m_popups.m_want, 0.0);
    let ground: Option<Color> = ui.ground(skin.popup.fill.map(|tint| tint.color(&theme.palette)));

    ui.m_popups.m_stack.push(id);

    // one step deeper than its owner so a popup inside a modal still blocks the modal below it
    let up: bool = side.under() && rect.y < anchor.bottom();
    let from: Option<bool> = (side != Side::Beside).then_some(up);
    let content: Vec2 = ui.layer(layer, |ui| {
        let depth: u32 = ui.m_gui.m_painter.depth() + 1;
        let previous: u32 = ui.m_gui.m_painter.setDepth(depth);

        ui.holdFocus(id, Hold::Rows);

        // a submenu shows outside its parent
        ui.m_gui.m_painter.pushOpenClip(screen);
        let content: Vec2 = ui.surface(id, ui.exit(Part::Popups, Exit::Frame(spring::extent(rect.w, rect.h))), |ui| {
            ui.sheetScope(Part::Popups, id, rect, from, |ui| {
                let painter: &mut Painter = ui.painter();
                super::sheet(painter, &theme, rect);

                painter.pushClip(rect);

                let top: Vec2 = rect.pos() + pad - Vec2::new(0.0, scroll);
                let body: Rect = Rect::fromPosSize(top, (size - pad * 2.0).max(Vec2::ZERO));
                let rows: Stack = Stack::vertical().withGap(Space::None);
                let (_, content): ((), Vec2) = ui.stackAt("popup", body, rows, add);

                ui.painter().popClip();
                content
            })
        });
        ui.block(rect);
        ui.flushItem();

        let mut next: f32 = scroll;
        if let Some(target) = ui.m_gui.m_reveal.take().filter(|_| limit > 0.0) {
            next = next.min(next + target.y - rect.y).max(next + target.bottom() - rect.bottom());
        }

        let over: bool = ui.events().pointer().is_some_and(|point| rect.contains(point));
        if over && limit > 0.0 {
            next -= ui.eventsMut().takeWheel().y;
        }
        ui.state::<PopupState>(id).m_scroll = next.clamp(0.0, limit);
        if next != scroll {
            ui.repaint();
        }

        ui.m_gui.m_painter.popClip();

        ui.m_gui.m_painter.setDepth(previous);
        content
    });
    ui.m_popups.m_stack.pop();

    ui.ground(ground);

    let wanted: f32 = std::mem::replace(&mut ui.m_popups.m_want, outer);

    let back: bool = side == Side::Right && ui.eventsMut().take(Shortcut::plain(Key::Left));
    let escape: bool = back || ui.eventsMut().take(Shortcut::plain(Key::Escape));
    let buttons: [PointerButton; 3] = [PointerButton::Primary, PointerButton::Secondary, PointerButton::Middle];
    let pressed: bool = buttons.into_iter().any(|button| ui.events().button(button).m_pressed);
    let close: bool = escape || (pressed && !holds(ui, anchor)) || ui.m_popups.m_close;

    let grown: Vec2 = Vec2::new(size.x, content.y + pad.y * 2.0);
    let want: f32 = wanted + pad.x * 2.0;
    let state: &mut PopupState = ui.state::<PopupState>(id);
    let moved: bool = state.m_size != grown || state.m_want != want;

    state.m_size = grown;
    state.m_want = want;
    if close {
        state.m_open = false;
        state.m_child = None;
    }

    if moved || close {
        ui.repaint();
    }
    !close
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::new(0.0, 0.0, 50.0, 50.0);

    #[test]
    fn popupsStayOnScreen() {
        let anchor: Rect = Rect::new(10.0, 10.0, 10.0, 5.0);
        let size: Vec2 = Vec2::new(20.0, 20.0);
        assert_eq!(place(anchor, size, SCREEN, Side::Below, &Style::default()).pos(), Vec2::new(10.0, 17.0));
        assert_eq!(place(anchor, size, SCREEN, Side::Right, &Style::default()).pos(), Vec2::new(20.0, 10.0));

        let last: Rect = Rect::new(35.0, 10.0, 10.0, 5.0);
        assert_eq!(place(last, size, SCREEN, Side::BelowEnd, &Style::default()).pos(), Vec2::new(25.0, 17.0));
        assert_eq!(place(last, size, SCREEN, Side::Aside, &Style::default()).pos(), Vec2::new(15.0, 10.0));

        let low: Rect = Rect::new(10.0, 40.0, 10.0, 5.0);
        assert_eq!(place(low, size, SCREEN, Side::Below, &Style::default()).y, 30.0);

        let edge: Rect = Rect::new(40.0, 10.0, 10.0, 5.0);
        assert_eq!(place(edge, size, SCREEN, Side::Right, &Style::default()).x, 20.0);
    }
}
