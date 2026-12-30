#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use trellis_core::math::{Color, Rect};
use trellis_gui::headless::{Capture, Script, Shot, run, runUi};
use trellis_gui::host::{App, Commands, Frame, WindowKey};
use trellis_gui::{Backdrop, Backing, Gui, GuiError, Menu, MenuTab, MenuView, Preset, Theme, Ui};
use trellis_render::Gpu;

const SCALES: [f32; 4] = [1.0, 1.1, 1.25, 1.5];
const PANE: Rect = Rect { x: 20.0, y: 20.0, w: 200.0, h: 140.0 };
const BAND: f32 = 26.0;
const RED: Color = Color::rgba(1.0, 0.0, 0.0, 1.0);
// red left under page fill
const SHOWN: u8 = 10;

// red picture on disk
struct Red(PathBuf);

impl Red {
    fn new(name: &str) -> Self {
        let path: PathBuf = std::env::temp_dir().join(format!("trellis-{name}-{}.png", std::process::id()));
        let paint: Capture = runUi(Shot::new(64, 64), &Script::default(), |ui| {
            let screen: Rect = ui.screen();
            ui.painter().rect(screen, RED);
        })
        .unwrap();

        paint.savePng(&path).unwrap();
        Self(path)
    }
}

impl Drop for Red {
    fn drop(&mut self) { drop(std::fs::remove_file(&self.0)); }
}

struct Themed<F> {
    m_theme: Theme,
    m_draw: F,
    m_gui: Option<Gui>,
}

impl<F: FnMut(&mut Ui<'_>)> App for Themed<F> {
    fn start(&mut self, _commands: &mut Commands) {}

    fn load(&mut self, gpu: &mut Gpu) -> Result<(), GuiError> {
        self.m_gui = Some(Gui::new(gpu, self.m_theme)?);
        Ok(())
    }

    fn frame(&mut self, window: WindowKey, frame: &mut Frame<'_>) {
        let mut gui: Gui = self.m_gui.take().unwrap();
        gui.frame(window, frame, |ui| (self.m_draw)(ui));

        self.m_gui = Some(gui);
    }
}

fn themed(theme: Theme, shot: Shot, draw: impl FnMut(&mut Ui<'_>)) -> Capture {
    let mut app: Themed<_> = Themed { m_theme: theme, m_draw: draw, m_gui: None };
    run(&mut app, shot, &Script::parse(["wait:20"]).unwrap()).unwrap()
}

fn small(scale: f32) -> Shot { Shot::new(260, 200).withScale(scale) }

fn reddish([red, green, _, _]: [u8; 4]) -> bool { red > green.saturating_add(SHOWN) }

#[test]
fn aPictureFillsAWindowUpToItsFrameAndLeavesTheTitleBand() {
    let picture: Red = Red::new("window");
    let back: Backdrop = Backdrop::new(picture.0.as_path()).withDim(0.0);
    for (preset, scale) in Preset::all().flat_map(|preset| SCALES.map(|scale| (preset, scale))) {
        // page fill lets picture through
        let mut theme: Theme = preset.theme().unwrap();
        theme.look.panel_opacity = 0.6;

        let mut room: (Rect, Rect) = (Rect::default(), Rect::default());
        let capture: Capture = themed(theme, small(scale), |ui| {
            room = ui.paneRoom(PANE, BAND);

            ui.paneAt(PANE, BAND, Some(&back));
        });

        let key: &str = preset.key();
        let (band, body): (Rect, Rect) = room;
        // border pixels over body
        let edge: i32 = if theme.style.frame.rings.is_empty() {
            ((theme.sizes.border * scale + 0.5).floor() as i32).max(1)
        } else {
            0
        };
        let row: i32 = (body.center().y * scale) as i32;
        let left: i32 = (body.x * scale).round() as i32 + edge;
        let right: i32 = (body.right() * scale).round() as i32 - edge;
        let gap: Option<i32> = (left..right).find(|column| !reddish(capture.m_image.get(*column, row)));
        assert_eq!(gap, None, "{key} {scale}");

        let title: [u8; 4] = capture.m_image.get(left + 1, (band.center().y * scale) as i32);
        assert_ne!(title, capture.m_image.get(left + 1, row), "{key} {scale}");
    }
}

#[test]
fn statusLinesKeepOneThickness() {
    const ROWS: i32 = 6;
    const HEIGHT: f32 = 26.0;

    let theme: Theme = Preset::Skoot.theme().unwrap();
    for scale in SCALES {
        let capture: Capture = themed(theme, small(scale), |ui| {
            for row in 0..ROWS {
                ui.backingAt(Rect::new(10.0, 10.0 + HEIGHT * row as f32, 180.0, HEIGHT), Backing::Status, RED);
            }
        });

        let column: i32 = (100.0 * scale) as i32;
        let lit = |y: &i32| capture.m_image.get(column, *y) == [u8::MAX, 0, 0, u8::MAX];
        let count: i32 = (0..(200.0 * scale) as i32).filter(lit).count() as i32;
        assert_eq!(count, ROWS * scale.round() as i32, "{scale}");
    }
}

// a menu with two blocks longer than it
fn tall(menu: &mut Menu, theme: Theme, scale: f32) -> Capture {
    const TABS: [MenuTab<'static>; 1] = [MenuTab::new("Main")];
    const ROWS: usize = 60;

    themed(theme, Shot::new(900, 700).withScale(scale), |ui| {
        menu.show(ui, &TABS, |ui, view: &mut MenuView<'_>| {
            view.page(ui, &[0, 1], |ui, block: usize| {
                ui.header(&format!("Block {block}"));
                for row in 0..ROWS {
                    ui.button(&format!("{block} {row}"));
                }
            });
        });
    })
}

#[test]
fn aScrolledPageFadesToItsPictureBetweenBlocks() {
    let picture: Red = Red::new("fade");
    let mut menu: Menu = Menu::new("TEST");
    menu.setOpen(true);
    menu.setBackdrop(Some(Backdrop::new(picture.0.as_path())));

    let theme: Theme = Preset::Skoot.theme().unwrap();
    for scale in SCALES {
        let capture: Capture = tall(&mut menu, theme, scale);
        let button = |label: &str| -> Rect { capture.m_tree.find(label, 0).unwrap().m_rect };
        let (left, right): (Rect, Rect) = (button("0 0"), button("1 0"));
        let window: Rect = menu.rect();
        let rows = |x: f32| {
            let [from, to]: [i32; 2] = [window.center().y, window.bottom() - 8.0].map(|y| (y * scale) as i32);
            (from..to).map(move |y| ((x * scale) as i32, y))
        };
        let gutter: f32 = left.right() + theme.style.card.pad_x.unwrap() + theme.style.blocks.gap * 0.5;
        assert!(gutter < right.x);

        let shown: Vec<[u8; 4]> = rows(gutter).map(|(x, y)| capture.m_image.get(x, y)).collect();
        let same = |color: &[u8; 4]| color.iter().zip(&shown[0]).all(|(one, other)| one.abs_diff(*other) <= 1);
        assert!(reddish(shown[0]) && shown.iter().all(same), "{scale}");

        // no row of block past its fade
        let block: Vec<[u8; 4]> = rows(left.center().x).map(|(x, y)| capture.m_image.get(x, y)).collect();
        let faded: usize = block.iter().position(same).unwrap();
        assert!(block[faded..].iter().all(same), "{scale}");
    }
}

#[test]
fn aPageStillFadesWhileItsPictureIsMissing() {
    // where the fill of a block stops
    let end = |backdrop: Option<Backdrop>| {
        let mut menu: Menu = Menu::new("TEST");
        menu.setOpen(true);
        menu.setBackdrop(backdrop);

        let capture: Capture = tall(&mut menu, Preset::Skoot.theme().unwrap(), 1.0);
        let button: Rect = capture.m_tree.find("0 0", 0).unwrap().m_rect;
        let [middle, foot]: [i32; 2] = [menu.rect().center().y, menu.rect().bottom()].map(|y| y as i32);
        let shade = |y: i32| capture.m_image.get(button.right() as i32 + 4, y);
        (middle..foot).find(|y| shade(*y) != shade(middle)).unwrap()
    };
    let (missing, plain): (i32, i32) = (end(Some(Backdrop::new("missing.png"))), end(None));
    assert!((missing - plain).abs() <= 2, "{missing} {plain}");
}
