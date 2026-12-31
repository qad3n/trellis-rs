use crate::face::{self, Drawn};
use fontdb::{Database, FaceInfo, ID, Style, Weight};
use skrifa::FontRef;
use std::sync::{LazyLock, Mutex, PoisonError};
use trellis_core::FxHashMap;

const FAMILY: &str = "Sans";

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
        self.m_fonts.with_face_data(id, |bytes, index| {
            face::outlined(&FontRef::from_index(bytes, index).ok()?, character, size)
        })?
    }
}

// regular upright sans first
fn rank(face: &FaceInfo) -> (bool, bool, bool, u16) {
    let sans: bool = face.families.iter().any(|(family, _)| family.contains(FAMILY));
    (face.style != Style::Normal, !sans, face.monospaced, face.weight.0.abs_diff(Weight::NORMAL.0))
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
