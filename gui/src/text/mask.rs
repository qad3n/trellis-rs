use super::motion::floor;

pub(crate) const GLYPH: &str = "\u{2022}";

pub(crate) fn hide(text: &str) -> String { GLYPH.repeat(text.chars().count()) }

// byte index in the mask for one in the text
pub(crate) fn masked(text: &str, index: usize) -> usize { text[..floor(text, index)].chars().count() * GLYPH.len() }

// byte index in the text for one in the mask
pub(crate) fn plain(text: &str, index: usize) -> usize {
    text.char_indices().nth(index / GLYPH.len()).map_or(text.len(), |(at, _)| at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indicesMapBothWaysOverWideCharacters() {
        let text: &str = "a\u{e9}\u{1f511}b";
        assert_eq!(hide(text), GLYPH.repeat(4));
        for (at, _) in text.char_indices() {
            assert_eq!(plain(text, masked(text, at)), at);
        }
        assert_eq!(masked(text, text.len()), hide(text).len());
        assert_eq!(plain(text, hide(text).len()), text.len());
    }
}
