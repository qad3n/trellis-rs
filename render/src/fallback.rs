use ab_glyph::{Font, FontRef, Glyph, OutlinedGlyph, Rect};
use fontdb::{Database, FaceInfo, ID, Style, Weight};
use std::sync::{LazyLock, Mutex, PoisonError};
use trellis_core::{FxHashMap, Vec2};

const FAMILY: &str = "Sans";
const OPAQUE: f32 = 255.0;

// one glyph ready for atlas
#[derive(Clone, Debug)]
pub(crate) struct Drawn {
    pub(crate) m_width: u32,
    pub(crate) m_height: u32,
    // top left from pen on baseline
    pub(crate) m_offset: Vec2,
    pub(crate) m_advance: f32,
    pub(crate) m_coverage: Vec<u8>,
}

// installed fonts and which one holds each character
struct Fallback {
    m_fonts: Database,
    m_order: Vec<ID>,
    m_found: FxHashMap<char, Option<ID>>,
}

// loaded on first missing character
static FALLBACK: LazyLock<Mutex<Fallback>> = LazyLock::new(|| Mutex::new(Fallback::load()));

impl Fallback {
    fn load() -> Self {
        let mut fonts: Database = Database::new();
        fonts.load_system_fonts();

        let mut faces: Vec<&FaceInfo> = fonts.faces().collect();
        faces.sort_by_key(|face| rank(face));

        let order: Vec<ID> = faces.iter().map(|face| face.id).collect();
        tracing::debug!(faces = order.len(), "system fonts loaded");

        Self { m_fonts: fonts, m_order: order, m_found: FxHashMap::default() }
    }

    fn draw(&mut self, character: char, size: f32) -> Option<Drawn> {
        if let Some(found) = self.m_found.get(&character) {
            return found.and_then(|id| self.drawWith(id, character, size));
        }

        let found: Option<(ID, Drawn)> =
            self.m_order.iter().find_map(|id| Some((*id, self.drawWith(*id, character, size)?)));
        self.m_found.insert(character, found.as_ref().map(|(id, _)| *id));

        found.map(|(_, drawn)| drawn)
    }

    fn drawWith(&self, id: ID, character: char, size: f32) -> Option<Drawn> {
        self.m_fonts.with_face_data(id, |bytes, index| rasterize(bytes, index, character, size))?
    }
}

// regular upright sans first
fn rank(face: &FaceInfo) -> (bool, bool, bool, u16) {
    let sans: bool = face.families.iter().any(|(family, _)| family.contains(FAMILY));
    (face.style != Style::Normal, !sans, face.monospaced, face.weight.0.abs_diff(Weight::NORMAL.0))
}

// none when font lacks an outline for it
fn rasterize(bytes: &[u8], index: u32, character: char, size: f32) -> Option<Drawn> {
    let font: FontRef<'_> = FontRef::try_from_slice_and_index(bytes, index).ok()?;
    let glyph: ab_glyph::GlyphId = font.glyph_id(character);
    if glyph.0 == 0 {
        return None;
    }

    let em: f32 = font.units_per_em()?;
    let advance: f32 = font.h_advance_unscaled(glyph) * size / em;
    let placed: Glyph = glyph.with_scale(size * font.height_unscaled() / em);
    let Some(outline) = font.outline_glyph(placed) else {
        let blank: Drawn =
            Drawn { m_width: 0, m_height: 0, m_offset: Vec2::ZERO, m_advance: advance, m_coverage: Vec::new() };
        return character.is_whitespace().then_some(blank);
    };

    Some(cover(&outline, advance))
}

fn cover(outline: &OutlinedGlyph, advance: f32) -> Drawn {
    let bounds: Rect = outline.px_bounds();
    let (width, height): (u32, u32) = (bounds.width() as u32, bounds.height() as u32);
    let mut coverage: Vec<u8> = vec![0; (width * height) as usize];
    outline.draw(|x, y, share| {
        if let Some(texel) = coverage.get_mut((y * width + x) as usize) {
            *texel = (share.clamp(0.0, 1.0) * OPAQUE).round() as u8;
        }
    });
    Drawn {
        m_width: width,
        m_height: height,
        m_offset: Vec2::new(bounds.min.x, bounds.min.y),
        m_advance: advance,
        m_coverage: coverage,
    }
}

pub(crate) fn draw(character: char, size: f32) -> Option<Drawn> {
    FALLBACK.lock().unwrap_or_else(PoisonError::into_inner).draw(character, size)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn outlinesSitOnTheBaseline() {
        let mut fallback: Fallback = Fallback::load();
        // machine without fonts has nothing to borrow
        let Some(drawn) = fallback.draw('H', 20.0) else {
            return;
        };

        assert_eq!(drawn.m_offset.y + drawn.m_height as f32, 0.0);

        assert!(drawn.m_height >= 13 && drawn.m_height <= 16 && drawn.m_advance > 10.0);

        assert_eq!(drawn.m_coverage.len(), (drawn.m_width * drawn.m_height) as usize);

        assert!(fallback.draw('\u{10ffff}', 20.0).is_none() && fallback.m_found[&'\u{10ffff}'].is_none());
    }
}
