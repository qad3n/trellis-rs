use super::{Look, glyph};
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::layout::Align;
use crate::menu::shelf;
use crate::paint::Painter;
use crate::response::{ItemState, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::shape::RailMark;
use crate::theme::{Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// the frame an app draws around a window with no system title bar
#[derive(Clone, Copy, Debug, Default)]
pub struct Shell<'a> {
    m_title: &'a [(&'a str, Slot)],
    m_face: Option<(Face, f32)>,
    m_meta: &'a str,
    m_footer: [&'a str; 2],
    m_action: &'a str,
    m_stripe: bool,
    m_bare: bool,
}

// what the window buttons asked for this frame
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShellAction {
    pub m_close: bool,
    pub m_action: bool,
}

impl<'a> Shell<'a> {
    // the title as runs of text in their own colours
    pub fn new(title: &'a [(&'a str, Slot)]) -> Self { Self { m_title: title, ..Self::default() } }

    pub fn withFace(mut self, face: Face, size: f32) -> Self {
        self.m_face = Some((face, size));
        self
    }

    // a small note at the right of the title band
    pub fn withMeta(mut self, meta: &'a str) -> Self {
        self.m_meta = meta;
        self
    }

    pub fn withFooter(mut self, left: &'a str, right: &'a str) -> Self {
        self.m_footer = [left, right];
        self
    }

    // a quiet text button in the footer before its right text
    pub fn withAction(mut self, label: &'a str) -> Self {
        self.m_action = label;
        self
    }

    // an accent line along the top edge
    pub fn withStripe(mut self) -> Self {
        self.m_stripe = true;
        self
    }

    // no minimize or close button
    pub fn withoutButtons(mut self) -> Self {
        self.m_bare = true;
        self
    }
}

impl Ui<'_> {
    // the whole window: title band, one panel with the content and a footer, the band moves the window
    pub fn shell(&mut self, shell: &Shell<'_>, add: impl FnOnce(&mut Self)) -> ShellAction {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let screen: Rect = self.screen();
        let room: Rect = super::within(screen, &skin, self.painter().scale());
        let striped: bool = shell.m_stripe && skin.crown.colors.is_empty();
        let stripe: f32 = if striped {
            skin.shell.stripe + theme.sizes.border
        } else {
            0.0
        };
        let band: Rect = Rect::new(room.x, room.y + stripe, room.w, theme.sizes.title_band);

        self.backing(screen, 0.0);

        // bars cover window outline
        self.surround(screen, 0.0);

        let painter: &mut Painter = self.painter();
        if skin.tabs.strip == RailMark::Join {
            shelf(painter, &theme, band);
        } else {
            super::titleBand(painter, &theme, band, 0.0, theme.glow());
        }

        if striped {
            painter.rect(Rect::new(room.x, room.y, room.w, skin.shell.stripe), theme.palette.get(Slot::Accent));
            painter.rect(
                Rect::new(room.x, room.y + skin.shell.stripe, room.w, theme.sizes.border),
                theme.palette.get(Slot::Veil),
            );
        }

        let (mut action, taken): (ShellAction, f32) = if shell.m_bare {
            (ShellAction::default(), 0.0)
        } else {
            (self.shellButtons(band), band.h * 2.0)
        };

        self.shellTitle(shell, Rect::new(band.x, band.y, band.w - taken, band.h - theme.sizes.bar));

        let written: bool = shell.m_footer.iter().chain([&shell.m_action]).any(|text| !text.is_empty());
        let foot: f32 = if written {
            skin.shell.footer
        } else {
            skin.shell.pad
        };
        let top: f32 = band.bottom() + skin.shell.pad;
        let tall: f32 = (room.bottom() - foot - top).max(0.0);
        let panel: Rect = Rect::new(room.x + skin.shell.pad, top, room.w - skin.shell.pad * 2.0, tall);
        let painter: &mut Painter = self.painter();
        let fill: Color = skin.shell.panel.map_or(theme.panelFill(), |tint| tint.color(&theme.palette));
        let edge: Color = theme.tinted(skin.shell.panel_edge, Slot::Border);
        super::frame(painter, &theme, panel, fill, edge);

        painter.pushClip(panel);

        let ground: Option<Color> = self.ground(Some(fill));

        self.inside("shell", panel.inset(skin.shell.margin), add);

        self.ground(ground);

        self.painter().popClip();

        let line: Rect = Rect::new(panel.x, room.bottom() - foot, panel.w, foot);
        let muted: Color = theme.palette.get(Slot::MutedText);
        self.caption(line, shell.m_footer[0], TextStyle::Small, Align::Start, muted);
        self.caption(line, shell.m_footer[1], TextStyle::Small, Align::End, muted);

        if !shell.m_action.is_empty() {
            action.m_action = self.shellFooterButton(shell, line);
        }
        action
    }

    fn shellTitle(&mut self, shell: &Shell<'_>, band: Rect) {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let (face, size): (Face, f32) = shell.m_face.unwrap_or((Face::Bold, theme.fonts.heading));
        let height: f32 = self.fonts().lineHeight(face, size);
        let mut at: Vec2 = Vec2::new(band.x + skin.shell.title_inset, band.y + (band.h - height) * 0.5);
        for (run, slot) in shell.m_title {
            let width: f32 = self.fonts().measure(face, size, run).x;

            self.painter().text(at, face, size, run, theme.palette.get(*slot));

            at.x += width;
        }

        let left: f32 = at.x + skin.shell.pad;
        let room: Vec2 = Vec2::new((band.right() - skin.shell.pad - left).max(0.0), band.h);
        let meta: Vec2 = self.fonts().measure(Face::Sans, skin.shell.meta_size, shell.m_meta);
        let shown: String = self.fonts().ellipsize(Face::Sans, skin.shell.meta_size, shell.m_meta, room.x).into_owned();
        let spot: Vec2 = Vec2::new(left + (room.x - meta.x).max(0.0), band.y + (band.h - meta.y) * 0.5);
        let muted: Color = theme.palette.get(Slot::MutedText);
        self.painter().text(spot, Face::Sans, skin.shell.meta_size, &shown, muted);

        let id: Id = self.makeId("shell band");
        let state: ItemState = self.interact(id, band, Sense::drag());
        if state.m_dragStarted {
            let window: crate::host::WindowKey = self.windowKey();
            self.commands().drag(window);
        }
    }

    fn shellButtons(&mut self, band: Rect) -> ShellAction {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let side: f32 = band.h;
        let cell = |place: f32| Rect::new(band.right() - side * place, band.y, side, band.h - theme.sizes.bar);
        let minimize: ItemState = self.shellButton("Minimize", cell(2.0), Slot::WidgetHover);
        let close: ItemState = self.shellButton("Close", cell(1.0), Slot::Danger);
        let ink = |state: &ItemState| {
            if state.m_hovered {
                Slot::Text
            } else {
                Slot::MutedText
            }
        };
        let (dash, cross): (Color, Color) = (theme.palette.get(ink(&minimize)), theme.palette.get(ink(&close)));
        let middle: Vec2 = minimize.m_rect.center();
        let reach: f32 = theme.sizes.icon * 0.3;
        let painter: &mut Painter = self.painter();
        painter.hline(middle.x - reach, middle.x + reach, middle.y, theme.sizes.border, dash);

        glyph::cross(painter, close.m_rect.center(), theme.sizes.icon, theme.sizes.border * 1.5, cross, &skin);

        if minimize.m_clicked {
            let window: crate::host::WindowKey = self.windowKey();
            self.commands().minimize(window);
        }
        ShellAction { m_close: close.m_clicked, ..ShellAction::default() }
    }

    fn shellFooterButton(&mut self, shell: &Shell<'_>, line: Rect) -> bool {
        let pad: f32 = self.theme().style.shell.pad;
        let (face, size): (Face, f32) = (TextStyle::Small.face(), TextStyle::Small.size(&self.theme().fonts));
        let note: f32 = self.fonts().measure(face, size, shell.m_footer[1]).x;
        let width: f32 = self.fonts().measure(face, size, shell.m_action).x + pad * 2.0;
        let cell: Rect = Rect::new(line.right() - note - width, line.y, width, line.h);

        let id: Id = self.makeId("shell action");
        let state: ItemState = self.interact(id, cell, Sense::click());
        let ink: Color = self.color(Slot::MutedText).lerp(self.color(Slot::Text), super::hovered(self, &state));
        self.caption(cell, shell.m_action, TextStyle::Small, Align::Center, ink);

        self.add(state, Look::None).note(Role::Button, shell.m_action, false);
        state.m_clicked
    }

    fn shellButton(&mut self, label: &str, cell: Rect, lit: Slot) -> ItemState {
        let id: Id = self.makeId(("shell", label));
        let state: ItemState = self.interact(id, cell, Sense::click());
        let hover: f32 = super::hovered(self, &state);
        let fill: Color = self.color(lit).faded(hover);
        self.painter().rect(cell, fill);

        self.add(state, Look::None).note(Role::Button, label, false);
        state
    }
}
