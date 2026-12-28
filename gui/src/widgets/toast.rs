use crate::context::{Exit, Id, Ui};
use crate::motion::{Part, Profile};
use crate::paint::{BoxMetrics, Layer, Painter};
use crate::response::{ItemState, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::{Slot, Theme};
use std::collections::VecDeque;
use std::time::Duration;
use trellis_core::Vec2;
use trellis_core::math::easing::cubicFalloff;
use trellis_core::math::{Color, Rect, lerp, spring};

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

mod queue {
    pub const VISIBLE: usize = 5;
    pub const PENDING: usize = 64;
    // least seconds a notice stays before another takes its place
    pub const READ: f32 = 1.5;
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

// one short notice in the corner stack
#[derive(Clone, Debug, PartialEq)]
struct Toast {
    m_level: Level,
    m_text: String,
    m_since: f64,
    m_life: f32,
    m_count: u32,
    m_serial: u64,
    m_leaving: bool,
    m_settled: bool,
}

// the notices on screen oldest first and the ones waiting for room
#[derive(Clone, Debug, Default)]
pub(crate) struct Toasts {
    m_live: Vec<Toast>,
    m_waiting: VecDeque<(Level, String)>,
    m_serial: u64,
    // size of the last card drawn
    m_extent: f32,
}

impl Toasts {
    fn push(&mut self, level: Level, text: &str) {
        if self.m_waiting.len() >= queue::PENDING {
            self.m_waiting.pop_front();
        }
        self.m_waiting.push_back((level, text.to_string()));
    }

    // moves waiting notices on screen while there is room, floor is the shortest a notice stays
    fn drain(&mut self, now: f64, life: f32, floor: f32) {
        while !self.m_waiting.is_empty() {
            if !self.room(now) {
                break;
            }

            let Some((level, text)) = self.m_waiting.pop_front() else {
                break;
            };

            let load: f32 = pressure(self.m_live.len() + self.m_waiting.len());
            self.show(level, text, now, lerp(life, floor.min(life), load));
        }
    }

    // true when another notice may show, sending off the oldest one once it was read
    fn room(&mut self, now: f64) -> bool {
        if self.m_live.iter().filter(|toast| !toast.m_leaving).count() < queue::VISIBLE {
            return true;
        }

        let Some(oldest) = self.m_live.iter_mut().find(|toast| !toast.m_leaving) else {
            return false;
        };

        let read: bool = oldest.m_settled && now - oldest.m_since >= f64::from(queue::READ);
        oldest.m_leaving = read;
        read
    }

    // a repeat counts up and moves to the top
    fn show(&mut self, level: Level, text: String, now: f64, life: f32) {
        let same = |toast: &Toast| toast.m_level == level && toast.m_text == text;
        let index: Option<usize> = self.m_live.iter().rposition(same);
        if let Some(index) = index.filter(|index| !self.m_live[*index].m_leaving) {
            let mut toast: Toast = self.m_live.remove(index);
            toast.m_since = now;
            toast.m_life = life;
            toast.m_count += 1;

            self.m_live.push(toast);
            return;
        }

        self.m_serial += 1;
        self.m_live.push(Toast {
            m_level: level,
            m_text: text,
            m_since: now,
            m_life: life,
            m_count: 1,
            m_serial: self.m_serial,
            m_leaving: false,
            m_settled: false,
        });
    }
}

// how far past the visible limit the notices run, 1 at twice the limit
fn pressure(count: usize) -> f32 {
    let visible: f32 = queue::VISIBLE as f32;
    ((count as f32 + 1.0 - visible) / visible).clamp(0.0, 1.0)
}

impl Ui<'_> {
    // shows a notice in the top right corner for the theme's toast seconds, click to dismiss
    pub fn toast(&mut self, level: Level, text: &str) {
        if text.is_empty() {
            return;
        }

        self.m_gui.m_toasts.push(level, text);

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
    if ui.m_gui.m_toasts.m_live.is_empty() && ui.m_gui.m_toasts.m_waiting.is_empty() {
        return;
    }

    let now: f64 = ui.time();
    let screen: Rect = ui.screen();
    let width: f32 = ui.theme().sizes.toast_width.min(screen.w - card::MARGIN * 2.0);
    let travel: f32 = width + card::MARGIN + card::CLEARANCE;
    let last: f32 = ui.m_gui.m_toasts.m_extent.max(spring::extent(width, card::PAD_Y * 2.0));
    let body: Profile = ui.clock().body(last, travel);
    let floor: f32 = spring::settleSeconds(body.m_omega, body.m_damping) + queue::READ;
    let life: f32 = ui.theme().motion.toast;
    ui.m_gui.m_toasts.drain(now, life, floor);

    let previous: Layer = ui.m_gui.m_painter.setLayer(Layer::Tooltips);
    let mut top: f32 = screen.y + card::MARGIN;
    let waiting: bool = !ui.m_gui.m_toasts.m_waiting.is_empty();
    let mut toasts: Vec<Toast> = std::mem::take(&mut ui.m_gui.m_toasts.m_live);
    let mut gone: Vec<u64> = Vec::new();
    for toast in toasts.iter_mut().rev() {
        let id: Id = Id::new(("toast", toast.m_serial));
        let mut shown: Card = measure(ui, toast, width);
        let extent: f32 = spring::extent(width, shown.m_rect.h);
        ui.m_gui.m_toasts.m_extent = extent;

        let age: f64 = now - toast.m_since;
        toast.m_leaving |= age >= f64::from(toast.m_life);

        let (slide, rests): (f32, bool) = ui.slide(id.with("slide"), toast.m_leaving, extent, travel);
        toast.m_settled = rests;
        if toast.m_leaving && rests {
            gone.push(toast.m_serial);
            continue;
        }

        if !toast.m_leaving {
            ui.repaintAfter(Duration::from_secs_f64((f64::from(toast.m_life) - age).max(0.0)));
        }

        if waiting && age < f64::from(queue::READ) {
            ui.repaintAfter(Duration::from_secs_f64(f64::from(queue::READ) - age));
        }

        let light: f32 = ui.motionOf(Part::Toasts, id.with("light"), 0.0, |light, clock| {
            light.reel(1.0, clock.light(), clock);
            light.light(clock)
        });
        let y: f32 = ui.motionOf(Part::Toasts, id.with("top"), top, |place, clock| {
            place.reel(top, clock.body(extent, 1.0), clock);
            place.sample(clock)
        });
        let height: f32 = shown.m_rect.h;
        shown.m_rect = Rect::new(screen.right() - card::MARGIN - width + slide * travel, y, width, height);

        let state: ItemState = ui.interact(id, shown.m_rect, Sense::click());
        if state.m_clicked {
            gone.push(toast.m_serial);
        }

        let glows: bool = toast.m_count > 1 && ui.prefs().allows(Part::Toasts);
        let glow: f32 = if glows {
            ui.spawn(id.with(("glow", toast.m_since.to_bits())), 0.0, extent)
        } else {
            0.0
        };
        ui.surface(id, ui.exit(Part::Toasts, Exit::Cut), |ui| ui.faded(light, |ui| paint(ui, toast, &shown, glow)));
        ui.block(shown.m_rect);

        top += height + card::GAP;
    }

    toasts.retain(|toast| !gone.contains(&toast.m_serial));

    ui.m_gui.m_toasts.m_live = toasts;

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
    let metrics: BoxMetrics = painter.metrics(rect, radius, border);

    painter.framed(rect, radius, border, theme.palette.get(Slot::Window), theme.palette.get(Slot::Border));
    painter.halo(rect, radius, border, accent.withAlpha(card::HALO * glow));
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
    painter.part(&metrics, Rect::new(inner.x, inner.y, card::BAR, inner.h), accent);

    let at: Vec2 = Vec2::new(washed.x + card::PAD_X, rect.y + card::PAD_Y - super::touch::LIFT);
    painter.textShadowed(at, Face::Bold, size, toast.m_level.tag(), ink, shadow);

    let line: Vec2 = Vec2::new(at.x, at.y + shown.m_header.y + card::HEADER_GAP);
    let room: f32 = wrap(rect.w);
    painter.textWrapped(line + painter.shadowOffset(), Face::Sans, size, room, &shown.m_text, shadow);
    painter.textWrapped(line, Face::Sans, size, room, &shown.m_text, body);
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIFE: f32 = 5.0;
    const FLOOR: f32 = 2.0;

    #[test]
    fn repeatsCountUpInsteadOfStacking() {
        let mut toasts: Toasts = Toasts::default();
        for (level, now) in [(Level::Info, 1.0), (Level::Info, 2.0), (Level::Error, 3.0)] {
            toasts.push(level, "Saved");
            toasts.drain(now, LIFE, FLOOR);
        }

        assert_eq!(toasts.m_live.len(), 2);
        assert_eq!((toasts.m_live[0].m_count, toasts.m_live[0].m_since), (2, 2.0));
    }

    #[test]
    fn aFullStackWaitsUntilTheOldestWasRead() {
        let mut toasts: Toasts = Toasts::default();
        for index in 0..=queue::VISIBLE {
            toasts.push(Level::Info, &index.to_string());
        }
        toasts.drain(0.0, LIFE, FLOOR);

        assert_eq!((toasts.m_live.len(), toasts.m_waiting.len()), (queue::VISIBLE, 1));

        toasts.m_live[0].m_settled = true;

        toasts.drain(1.0, LIFE, FLOOR);

        assert_eq!(toasts.m_waiting.len(), 1);

        toasts.drain(2.0, LIFE, FLOOR);

        assert!(toasts.m_live[0].m_leaving);

        assert_eq!((toasts.m_live.len(), toasts.m_waiting.len()), (queue::VISIBLE + 1, 0));
    }

    #[test]
    fn aCrowdShortensHowLongANoticeStays() {
        assert_eq!(pressure(1), 0.0);
        assert_eq!(pressure(queue::VISIBLE * 2), 1.0);
    }
}
