use crate::context::{Exit, Id, Ui};
use crate::paint::{Layer, Painter};
use crate::response::{ItemState, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::{Slot, Theme};
use std::time::Duration;
use trellis_core::Vec2;
use trellis_core::math::easing::cubicFalloff;
use trellis_core::math::{Color, Rect, spring};

mod card {
    pub const MARGIN: f32 = 16.0;
    pub const GAP: f32 = 6.0;
    pub const PAD_X: f32 = 12.0;
    pub const PAD_Y: f32 = 10.0;
    pub const BAR: f32 = 3.0;
    pub const HEADER_GAP: f32 = 3.0;
    pub const CLEARANCE: f32 = 24.0;
    pub const WASH: f32 = 0.28;
    pub const SHADOW: f32 = 0.85;
    pub const PLUCK: f32 = 0.9;
    pub const HALO: f32 = 0.4;
    pub const SLICES: usize = 12;
}

// how serious a toast is, which sets its colour
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Level {
    Info,
    Success,
    Warning,
    Error,
}

impl Level {
    fn slot(self) -> Slot {
        match self {
            Self::Info => Slot::Accent,
            Self::Success => Slot::Positive,
            Self::Warning => Slot::Warning,
            Self::Error => Slot::Danger,
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Success => "OK",
            Self::Warning => "WARN",
            Self::Error => "ERROR",
        }
    }
}

// one short notice in the corner stack, a repeat of the same text counts up instead of stacking
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Toast {
    m_level: Level,
    m_text: String,
    m_since: f64,
    m_count: u32,
}

// adds a notice or refreshes the one with the same level and text and brings it to the top
fn push(toasts: &mut Vec<Toast>, level: Level, text: &str, now: f64) {
    let same: Option<usize> = toasts.iter().position(|toast| toast.m_level == level && toast.m_text == text);
    let count: u32 = same.map_or(1, |index| toasts.remove(index).m_count + 1);
    toasts.push(Toast { m_level: level, m_text: text.to_string(), m_since: now, m_count: count });
}

impl Ui<'_> {
    // shows a notice in the top right corner for the theme's toast seconds, click to dismiss
    pub fn toast(&mut self, level: Level, text: &str) {
        let now: f64 = self.time();
        push(&mut self.m_gui.m_toasts, level, text, now);

        self.repaint();
    }
}

// where one notice sits and what it says
struct Card {
    m_rect: Rect,
    m_header: Vec2,
    m_text: String,
}

// draws notices newest first from the top right corner, each slides in from the side and back out
pub(crate) fn drawToasts(ui: &mut Ui<'_>) {
    if ui.m_gui.m_toasts.is_empty() {
        return;
    }

    let now: f64 = ui.time();
    let life: f32 = ui.theme().motion.toast;
    let screen: Rect = ui.screen();
    let width: f32 = ui.theme().sizes.toast_width.min(screen.w - card::MARGIN * 2.0);
    let travel: f32 = width + card::MARGIN + card::CLEARANCE;
    let previous: Layer = ui.m_gui.m_painter.setLayer(Layer::Tooltips);
    let mut top: f32 = screen.y + card::MARGIN;
    let mut gone: Vec<usize> = Vec::new();
    let toasts: Vec<Toast> = ui.m_gui.m_toasts.clone();
    for (index, toast) in toasts.iter().enumerate().rev() {
        let id: Id = Id::new(("toast", toast.m_level, &toast.m_text));
        let mut shown: Card = measure(ui, toast, width);
        let extent: f32 = spring::extent(width, shown.m_rect.h);
        let leaving: bool = now - toast.m_since >= f64::from(life);
        let (slide, rests): (f32, bool) = ui.slide(id.with("slide"), leaving, extent, travel);
        if leaving && rests {
            gone.push(index);
            continue;
        }

        if !leaving {
            ui.repaintAfter(Duration::from_secs_f64((f64::from(life) - (now - toast.m_since)).max(0.0)));
        }

        let light: f32 = ui.motion(id.with("light"), 0.0, |light, clock| {
            light.reel(1.0, clock.light(), clock);
            light.light(clock)
        });
        let y: f32 = ui.body(id.with("top"), top, extent);
        let height: f32 = shown.m_rect.h;
        shown.m_rect = Rect::new(screen.right() - card::MARGIN - width + slide * travel, y, width, height);

        let state: ItemState = ui.interact(id, shown.m_rect, Sense::click());
        if state.m_clicked {
            gone.push(index);
        }

        let glow: f32 = if toast.m_count > 1 {
            ui.spawn(id.with(("glow", toast.m_since.to_bits())), 0.0, extent)
        } else {
            0.0
        };
        ui.surface(id, Exit::Cut, |ui| ui.faded(light, |ui| paint(ui, toast, &shown, glow)));
        ui.block(shown.m_rect);

        top += height + card::GAP;
    }

    let mut index: usize = 0;
    ui.m_gui.m_toasts.retain(|_| {
        index += 1;
        !gone.contains(&(index - 1))
    });
    ui.m_gui.m_painter.setLayer(previous);
}

fn measure(ui: &mut Ui<'_>, toast: &Toast, width: f32) -> Card {
    let text: String = if toast.m_count > 1 {
        format!("{} (x{})", toast.m_text, toast.m_count)
    } else {
        toast.m_text.clone()
    };
    let header: Vec2 = ui.measure(TextStyle::CompactStrong, toast.m_level.tag());
    let size: f32 = ui.theme().fonts.compact;
    let body: Vec2 = ui.fonts().measureWrapped(Face::Sans, size, &text, wrap(width));
    let height: f32 = card::PAD_Y * 2.0 + header.y + card::HEADER_GAP + body.y;
    Card { m_rect: Rect::new(0.0, 0.0, width, height), m_header: header, m_text: text }
}

fn wrap(width: f32) -> f32 { width - card::PAD_X * 2.0 - card::BAR }

fn paint(ui: &mut Ui<'_>, toast: &Toast, shown: &Card, glow: f32) {
    let theme: Theme = *ui.theme();
    let rect: Rect = shown.m_rect;
    let (radius, border): (f32, f32) = (theme.rounding.popup, theme.sizes.border);
    let accent: Color = theme.palette.get(toast.m_level.slot());
    let inner: Rect = rect.inset(border);
    let size: f32 = theme.fonts.compact;
    let shadow: Color = Color::BLACK.withAlpha(card::SHADOW);
    let ink: Color = theme.palette.get(Slot::Text);
    let body: Color = if toast.m_level == Level::Error || toast.m_level == Level::Warning {
        accent
    } else {
        ink
    };

    let painter: &mut Painter = ui.painter();
    painter.border(rect.inset(-border), radius, border, accent.withAlpha(card::HALO * glow));
    painter.roundRect(rect, radius, theme.palette.get(Slot::Window));
    painter.border(rect, radius, border, theme.palette.get(Slot::Border));
    painter.border(rect, radius, border, accent.withAlpha(card::PLUCK * glow));

    // a wash of the level's colour falling off to the right
    let washed: Rect = Rect::new(inner.x + card::BAR, inner.y, inner.w - card::BAR, inner.h);
    let slice: f32 = washed.w / card::SLICES as f32;
    for index in 0..card::SLICES {
        let near = |step: usize| accent.withAlpha(card::WASH * cubicFalloff(step as f32 / card::SLICES as f32));
        let (from, to): (Color, Color) = (near(index), near(index + 1));
        let part: Rect = Rect::new(washed.x + slice * index as f32, washed.y, slice, washed.h);
        painter.gradient(part, [from, to, to, from]);
    }
    painter.rect(Rect::new(inner.x, inner.y, card::BAR, inner.h), accent);

    let at: Vec2 = Vec2::new(washed.x + card::PAD_X, rect.y + card::PAD_Y);
    painter.textShadowed(at, Face::Bold, size, toast.m_level.tag(), ink, shadow);

    let line: Vec2 = Vec2::new(at.x, at.y + shown.m_header.y + card::HEADER_GAP);
    let room: f32 = wrap(rect.w);
    painter.textWrapped(line + Vec2::splat(1.0), Face::Sans, size, room, &shown.m_text, shadow);
    painter.textWrapped(line, Face::Sans, size, room, &shown.m_text, body);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeatsCountUpInsteadOfStacking() {
        let mut toasts: Vec<Toast> = Vec::new();
        push(&mut toasts, Level::Info, "Saved", 1.0);
        push(&mut toasts, Level::Info, "Saved", 2.0);
        push(&mut toasts, Level::Error, "Saved", 3.0);

        assert_eq!(toasts.len(), 2);
        assert_eq!((toasts[0].m_count, toasts[0].m_since), (2, 2.0));
    }
}
