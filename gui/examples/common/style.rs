use std::path::Path;
use trellis_gui::{GuiError, Preset, Theme};

const FLAG: &str = "--style";

// takes --style <name or toml file> out of the words
pub fn chosen(words: &mut Vec<String>) -> Result<Theme, GuiError> {
    let Some(index) = words.iter().position(|word| word == FLAG) else {
        return Ok(Theme::default());
    };

    words.remove(index);
    if index == words.len() {
        return Err(GuiError::Script(format!("{FLAG} takes a style name or a theme file")));
    }

    let name: String = words.remove(index);
    match Preset::parse(&name) {
        Some(preset) => preset.theme(),
        None => Theme::load(Path::new(&name)),
    }
}
