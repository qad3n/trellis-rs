use std::path::PathBuf;
use trellis_gui::headless::{self, Capture, Script, Shot};
use trellis_gui::{GuiError, Theme};

#[path = "common/gallery.rs"]
mod gallery;
#[path = "common/style.rs"]
mod style;

mod flags {
    pub const OUT: &str = "--out";
    pub const TREE: &str = "--tree";
    pub const SCALE: &str = "--scale";
}

mod defaults {
    pub const WIDTH: u32 = 1180;
    pub const HEIGHT: u32 = 780;
    pub const OUT: &str = "gallery-shot.png";
}

// drives the gallery offscreen: shot [steps] [--tree] [--scale <n>] [--style <name>] [--out <png>], the tree also lands beside the png
fn main() -> Result<(), GuiError> {
    let mut steps: Vec<String> = Vec::new();
    let mut out: PathBuf = PathBuf::from(defaults::OUT);
    let mut tree: bool = false;
    let mut scale: f32 = 1.0;
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let theme: Theme = style::chosen(&mut words)?;
    let mut args: std::vec::IntoIter<String> = words.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            flags::OUT => {
                out =
                    args.next().map(PathBuf::from).ok_or_else(|| GuiError::Script("--out takes a path".to_string()))?
            }
            flags::TREE => tree = true,
            flags::SCALE => {
                let text: String = args.next().unwrap_or_default();
                scale = text.parse().map_err(|_| GuiError::Script(format!("--scale takes a number, got {text}")))?;
            }

            _ => steps.push(arg),
        }
    }

    let script: Script = Script::parse(&steps)?;
    let mut app: gallery::Gallery = gallery::Gallery::new(theme);
    let shot: Shot = Shot::new(defaults::WIDTH, defaults::HEIGHT).withScale(scale);
    let capture: Capture = headless::run(&mut app, shot, &script)?;
    capture.savePng(&out)?;
    capture.saveTree(&out.with_extension("txt"))?;
    if tree {
        print!("{}", capture.m_tree.text());
    }
    println!("{}", out.display());
    Ok(())
}
