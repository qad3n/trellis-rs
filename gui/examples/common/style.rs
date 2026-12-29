use std::path::Path;
use trellis_gui::{GuiError, Preset, Theme};

const FLAG: &str = "--style";
const FILE: &str = ".toml";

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
        None if name.ends_with(FILE) => Theme::load(Path::new(&name)),
        None => {
            let known: Vec<&str> = Preset::all().map(Preset::key).collect();
            Err(GuiError::Script(format!("no style named {name} among {}", known.join(" "))))
        }
    }
}
