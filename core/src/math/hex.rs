use super::Color;

const PREFIX: char = '#';
const QUOTE: char = '"';
const RADIX: u32 = 16;

mod digits {
    pub const SHORT_RGB: usize = 3;
    pub const SHORT_RGBA: usize = 4;
    pub const RGB: usize = 6;
    pub const RGBA: usize = 8;
}

// the names rich text knows
const NAMED: [(&str, u32); 22] = [
    ("aqua", 0x00FFFF),
    ("black", 0x000000),
    ("blue", 0x0000FF),
    ("brown", 0xA52A2A),
    ("cyan", 0x00FFFF),
    ("darkblue", 0x0000A0),
    ("fuchsia", 0xFF00FF),
    ("green", 0x008000),
    ("grey", 0x808080),
    ("lightblue", 0xADD8E6),
    ("lime", 0x00FF00),
    ("magenta", 0xFF00FF),
    ("maroon", 0x800000),
    ("navy", 0x000080),
    ("olive", 0x808000),
    ("orange", 0xFFA500),
    ("purple", 0x800080),
    ("red", 0xFF0000),
    ("silver", 0xC0C0C0),
    ("teal", 0x008080),
    ("white", 0xFFFFFF),
    ("yellow", 0xFFFF00),
];

impl Color {
    // hex with or without its prefix in 3 4 6 or 8 digits or a name
    pub fn parseHex(text: &str) -> Option<Self> {
        let text: &str = text.trim().trim_matches(QUOTE);
        let Some(digits) = text.strip_prefix(PREFIX) else {
            return named(text).or_else(|| read(text));
        };

        read(digits)
    }

    // uppercase digits with no prefix and alpha only when not opaque
    pub fn toHex(self) -> String {
        let [r, g, b, a]: [u8; 4] = self.toRgba8();
        if a == u8::MAX {
            return format!("{r:02X}{g:02X}{b:02X}");
        }
        format!("{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

fn named(text: &str) -> Option<Color> {
    NAMED.iter().find(|(name, _)| name.eq_ignore_ascii_case(text)).map(|(_, rgb)| Color::hex(*rgb))
}

fn read(digits: &str) -> Option<Color> {
    if !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }

    let wide: String = match digits.len() {
        digits::SHORT_RGB | digits::SHORT_RGBA => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        digits::RGB | digits::RGBA => digits.to_string(),
        _ => return None,
    };
    let rgb: u32 = u32::from_str_radix(&wide[..digits::RGB], RADIX).ok()?;
    let color: Color = Color::hex(rgb);
    let Some(alpha) = wide.get(digits::RGB..).filter(|alpha| !alpha.is_empty()) else {
        return Some(color);
    };

    let alpha: u8 = u8::from_str_radix(alpha, RADIX).ok()?;
    Some(color.withAlpha(f32::from(alpha) / f32::from(u8::MAX)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(text: &str) -> Option<[u8; 4]> { Color::parseHex(text).map(Color::toRgba8) }

    #[test]
    fn hexReadsShortLongAndNamedColours() {
        assert_eq!(bytes("#ff000080"), Some([255, 0, 0, 128]));
        assert_eq!(bytes("00ff00"), Some([0, 255, 0, 255]));
        assert_eq!(bytes(" \"#0af\" "), Some([0, 170, 255, 255]));
        assert_eq!(bytes("0af8"), Some([0, 170, 255, 136]));
        assert_eq!(bytes("Orange"), Some([255, 165, 0, 255]));
    }

    #[test]
    fn hexTurnsAwayAnythingElse() {
        for text in ["", "#", "#12", "#orange", "+12345", "#12345", "é12"] {
            assert!(Color::parseHex(text).is_none(), "{text}");
        }
    }

    #[test]
    fn hexKeepsAlphaOnlyWhenSeeThrough() {
        let sky: Color = Color::hex(0x00AAFF);
        assert_eq!(sky.toHex(), "00AAFF");
        assert_eq!(sky.withAlpha(0.0).toHex(), "00AAFF00");
        assert_eq!(bytes(&sky.toHex()), Some(sky.toRgba8()));
    }
}
