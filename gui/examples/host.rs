use std::time::Duration;
use trellis_core::Vec2;
use trellis_core::math::Rect;
use trellis_gui::GuiError;
use trellis_gui::host::{self, App, Commands, Frame, WindowKey, WindowSpec};
use trellis_render::{Font, Gpu};

const FONT: &[u8] = include_bytes!("../fonts/DejaVuSans.ttf");
const TITLES: [&str; 2] = ["Host demo one", "Host demo two"];
const PULSE: Duration = Duration::from_millis(500);

mod colors {
    use trellis_core::math::Color;

    pub const BACKDROP: Color = Color::hex(0x1C1F24);
    pub const PANEL: Color = Color::hex(0x303540);
    pub const ACCENT: Color = Color::hex(0x5A9EF2);
    pub const TEXT: Color = Color::hex(0xEBEDF2);
}

// logical pixels the frame scales by the window dpi
mod layout {
    pub const WINDOW_WIDTH: u32 = 480;
    pub const WINDOW_HEIGHT: u32 = 320;
    pub const MARGIN: f32 = 24.0;
    pub const RADIUS: f32 = 12.0;
    pub const BORDER: f32 = 2.0;
    pub const TEXT_INSET: f32 = 32.0;
    pub const TEXT_SIZE: u32 = 18;
    pub const SPOKES: u32 = 12;
    pub const SPOKE_REACH: f32 = 0.35;
    pub const SPOKE_GROWTH: f32 = 0.25;
}

struct Demo {
    m_font: Option<Font>,
    m_windows: Vec<WindowKey>,
    m_frames: u32,
}

impl Demo {
    fn panel(frame: &mut Frame<'_>, index: usize) {
        let scale: f32 = frame.m_scale;
        let margin: f32 = layout::MARGIN * scale;
        let size: Vec2 = Vec2::new(frame.m_width as f32, frame.m_height as f32) - Vec2::splat(margin * 2.0);
        let area: Rect = Rect::fromPosSize(Vec2::splat(margin), size);
        let radius: f32 = layout::RADIUS * scale * (index + 1) as f32;
        frame.m_draw.roundRect(area, radius, colors::PANEL);
        frame.m_draw.roundBorder(area, radius, layout::BORDER * scale, colors::ACCENT);

        let center: Vec2 = area.center();
        let reach: f32 = area.w.min(area.h) * layout::SPOKE_REACH;
        for spoke in 0..layout::SPOKES {
            let angle: f32 = std::f32::consts::TAU * spoke as f32 / layout::SPOKES as f32;
            let tip: Vec2 = center + Vec2::from_angle(angle) * reach;
            let thickness: f32 = (1.0 + spoke as f32 * layout::SPOKE_GROWTH) * scale;
            frame.m_draw.line(center, tip, thickness, colors::ACCENT);
        }
    }
}

impl App for Demo {
    fn start(&mut self, commands: &mut Commands) {
        for title in TITLES {
            let spec: WindowSpec = WindowSpec {
                m_title: title.to_string(),
                m_width: layout::WINDOW_WIDTH,
                m_height: layout::WINDOW_HEIGHT,
                ..WindowSpec::default()
            };
            self.m_windows.push(commands.open(spec));
        }
    }

    fn load(&mut self, gpu: &mut Gpu) -> Result<(), GuiError> {
        self.m_font = Some(Font::load(FONT, gpu)?);
        Ok(())
    }

    fn frame(&mut self, window: WindowKey, frame: &mut Frame<'_>) {
        frame.m_clear = colors::BACKDROP;

        let index: usize = self.m_windows.iter().position(|key| *key == window).unwrap_or_default();
        Self::panel(frame, index);

        self.m_frames += 1;

        frame.m_commands.wake(window, PULSE);

        let Some(font) = &mut self.m_font else {
            return;
        };

        let pointer: String = match frame.m_input.m_pointer {
            Some(position) => format!("pointer {:.0} {:.0}", position.x, position.y),
            None => "pointer outside".to_string(),
        };
        let label: String = format!("window {index}  frames {}  {pointer}", self.m_frames);
        let position: Vec2 = Vec2::splat(layout::TEXT_INSET * frame.m_scale);
        font.draw(frame.m_draw, &label, position, layout::TEXT_SIZE, colors::TEXT);
        if let Err(error) = font.flush(frame.m_gpu) {
            tracing::error!(%error, "font upload failed");
        }
    }
}

fn main() -> Result<(), GuiError> { host::run(Demo { m_font: None, m_windows: Vec::new(), m_frames: 0 }) }
