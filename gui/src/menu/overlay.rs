use crate::context::{Id, Ui};
use crate::layout::Align;
use crate::motion::{Fade, Part};
use crate::paint::{BoxMetrics, Layer, Painter};
use crate::text::TextStyle;
use crate::theme::{Slot, Style, Theme};
use crate::widgets::{floatLine, titleBand};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, spring};

impl Ui<'_> {
    // none while shut
    pub fn overlay<R>(&mut self, title: &str, open: bool, body: Vec2, add: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let id: Id = self.makeId(("overlay", title));
        let screen: Rect = self.screen();
        let rect: Rect = self.painter().snap(centred(screen, outer(&theme, body), &skin));
        let extent: f32 = spring::extent(rect.w, rect.h);
        let light: f32 = self.motionOf(Part::Window, id, 0.0, |light, clock| Fade::frame(light, open, extent, clock));
        if light <= 0.0 && !open {
            return None;
        }

        let band: Rect = Rect::new(rect.x, rect.y, rect.w, theme.sizes.title_band);
        let content: Rect = Rect::new(rect.x, band.bottom(), rect.w, rect.h - band.h);
        let result: R = self.layer(Layer::Modals, |ui| {
            if open {
                ui.block(screen);
            }

            let dim: f32 = (skin.overlay.scrim * ui.prefs().m_dim).clamp(0.0, 1.0);
            ui.painter().rect(screen, theme.palette.get(Slot::Veil).withAlpha(dim * light));
            ui.sealed(!open, |ui| {
                ui.faded(light, |ui| {
                    drawFrame(ui.painter(), &theme, rect, band, content);

                    let ink: Color = theme.palette.get(Slot::Text);
                    ui.caption(band, title, TextStyle::Heading, Align::Center, ink);
                    ui.id(id, |ui| ui.inside("overlay", content.inset(skin.overlay.pad), add)).0
                })
            })
        });
        Some(result)
    }
}

fn drawFrame(painter: &mut Painter, theme: &Theme, rect: Rect, band: Rect, content: Rect) {
    let radius: f32 = theme.rounding.panel;
    painter.roundRect(rect, radius, theme.palette.get(Slot::Window));
    painter.roundRect(content, radius, theme.panelFill());

    titleBand(painter, theme, band, radius, theme.glow());

    painter.border(rect, radius, theme.sizes.border, theme.tinted(theme.style.float.edge, Slot::Border));

    floatLine(painter, theme, rect);

    let metrics: BoxMetrics = painter.metrics(rect, radius, theme.sizes.border);
    painter.footShade(&metrics, theme.panelFill());
}

fn outer(theme: &Theme, body: Vec2) -> Vec2 {
    let skin: Style = theme.style;
    let border: f32 = theme.sizes.border;
    body + Vec2::splat(skin.overlay.pad * 2.0) + Vec2::new(border * 2.0, theme.sizes.title_band + border)
}

fn centred(screen: Rect, size: Vec2, skin: &Style) -> Rect {
    let most: Vec2 = (screen.size() - Vec2::splat(skin.overlay.margin * 2.0)).max(Vec2::ZERO);
    Rect::centered(screen.center(), size.min(most))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheetsKeepAMarginToTheScreen() {
        let screen: Rect = Rect::new(0.0, 0.0, 800.0, 600.0);
        assert_eq!(centred(screen, Vec2::new(400.0, 5000.0), &Style::default()), Rect::new(200.0, 24.0, 400.0, 552.0));
    }

    #[test]
    fn theWindowGrowsByItsBandAndPads() {
        assert_eq!(outer(&Theme::default(), Vec2::new(300.0, 200.0)), Vec2::new(338.0, 269.0));
    }
}
