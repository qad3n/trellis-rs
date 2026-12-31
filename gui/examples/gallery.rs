use trellis_gui::{GuiError, Theme, host};

#[path = "common/gallery.rs"]
mod gallery;

fn main() -> Result<(), GuiError> { host::run(gallery::Gallery::new(Theme::default())) }
