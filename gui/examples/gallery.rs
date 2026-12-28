use trellis_gui::{GuiError, Theme, host};

#[path = "common/gallery.rs"]
mod gallery;
#[path = "common/style.rs"]
mod style;

// gallery [--style <name or toml file>]
fn main() -> Result<(), GuiError> {
    let theme: Theme = style::chosen(&mut std::env::args().skip(1).collect())?;
    host::run(gallery::Gallery::new(theme))
}
