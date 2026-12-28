use crate::context::{Exit, Id, Ui};
use crate::paint::{Layer, Painter};
use crate::response::{ItemState, Sense};
use crate::text::Face;
use crate::theme::{Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Rect, spring};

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
}

// one short notice in the corner stack, a repeat of the same text counts up instead of stacking
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Toast {
    m_level: Level,
    m_text: String,
    m_since: f64,
    m_count: u32,
}

// adds a notice or refreshes the one with the same level and text
fn push(toasts: &mut Vec<Toast>, level: Level, text: &str, now: f64) {
    if let Some(same) = toasts.iter_mut().find(|toast| toast.m_level == level && toast.m_text == text) {
        same.m_since = now;
        same.m_count += 1;
        return;
    }

    toasts.push(Toast { m_level: level, m_text: text.to_string(), m_since: now, m_count: 1 });
}

impl Ui<'_> {
    // shows a short notice in the bottom right corner for the theme's toast seconds, click to dismiss
    pub fn toast(&mut self, level: Level, text: &str) {
        let now: f64 = self.time();
        push(&mut self.m_gui.m_toasts, level, text, now);

        self.repaint();
    }
}

// drops toasts whose light went out and draws the rest stacked up from the bottom right corner, each sliding in,
// moving up as a body when one below leaves and releasing out once its time is up
pub(crate) fn drawToasts(ui: &mut Ui<'_>) {
    let theme: Theme = *ui.theme();
    let now: f64 = ui.time();
    let life: f32 = theme.motion.toast;
    let width: f32 = theme.sizes.toast_width;
    let tail: f64 = f64::from(life + ui.clock().releaseSeconds(width));
    ui.m_gui.m_toasts.retain(|toast| now - toast.m_since < tail);
    if ui.m_gui.m_toasts.is_empty() {
        return;
    }

    let screen: Rect = ui.screen();
    let pad: f32 = theme.spacing.sm;
    let wrap: f32 = width - pad * 2.0 - theme.sizes.bar;
    let size: f32 = theme.fonts.body;
    let previous: Layer = ui.m_gui.m_painter.setLayer(Layer::Tooltips);
    let mut bottom: f32 = screen.bottom() - theme.spacing.lg;
    let mut dismissed: Option<usize> = None;
    let toasts: Vec<Toast> = ui.m_gui.m_toasts.clone();
    for (index, toast) in toasts.iter().enumerate().rev() {
        let text: String = if toast.m_count > 1 {
            format!("{} ({})", toast.m_text, toast.m_count)
        } else {
            toast.m_text.clone()
        };
        let measured: Vec2 = ui.fonts().measureWrapped(Face::Sans, size, &text, wrap);
        let height: f32 = measured.y + pad * 2.0;
        let id: Id = Id::new(("toast", toast.m_level, &toast.m_text));
        let extent: f32 = spring::extent(width, height);
        let top: f32 = ui.body(id.with("top"), bottom - height, extent);
        let slide: f32 = ui.motion(id.with("slide"), width, |slide, clock| {
            slide.reel(0.0, clock.body(extent, 1.0), clock);
            slide.sample(clock)
        });
        let since: u64 = toast.m_since.to_bits();
        let light: f32 = ui.spawn(id.with(("light", since)), life, extent);
        let rect: Rect = Rect::new(screen.right() - theme.spacing.lg - width + slide, top, width, height);
        let state: ItemState = ui.interact(id, rect, Sense::click());
        if state.m_clicked {
            dismissed = Some(index);
        }

        // a click takes it away so it cuts out from its last look
        ui.surface(id, Exit::Cut, |ui| {
            let alpha: f32 = ui.m_gui.m_painter.setAlpha(light);
            let painter: &mut Painter = ui.painter();
            let radius: f32 = theme.rounding.popup;
            painter.roundRect(rect, radius, theme.palette.get(Slot::Container));

            let accent: Rect = Rect::new(rect.x, rect.y, theme.sizes.bar, rect.h);
            painter.stroke(accent, theme.palette.get(toast.m_level.slot()));
            painter.border(rect, radius, theme.sizes.border, theme.palette.get(Slot::Border));

            let origin: Vec2 = Vec2::new(rect.x + theme.sizes.bar + pad, rect.y + pad);
            painter.textWrapped(origin, Face::Sans, size, wrap, &text, theme.palette.get(Slot::Text));

            ui.m_gui.m_painter.setAlpha(alpha);
        });
        ui.block(rect);

        bottom = bottom - height - pad;
    }

    if let Some(index) = dismissed {
        ui.m_gui.m_toasts.remove(index);
    }
    ui.m_gui.m_painter.setLayer(previous);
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
