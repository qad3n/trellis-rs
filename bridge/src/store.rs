use crate::output::TextureChange;
use std::collections::BTreeMap;
use trellis_core::Vec2;
use trellis_core::math::Rect;
use trellis_render::{PixelCanvas, RenderError, Sprite, TextureId, Textures};

const WHITE: [u8; 4] = [255; 4];

struct Entry {
    m_width: u32,
    m_height: u32,
    // the host copies them during the frame call that reports a change
    m_pixels: Vec<u8>,
    m_changed: bool,
}

impl Entry {
    fn new(canvas: &PixelCanvas) -> Self {
        Self {
            m_width: canvas.width(),
            m_height: canvas.height(),
            m_pixels: canvas.asBytes().to_vec(),
            m_changed: true,
        }
    }
}

// textures kept as pixels until the host uploads them
pub(crate) struct Store {
    m_entries: BTreeMap<u32, Entry>,
    m_next: u32,
    m_freed: Vec<u32>,
}

impl Store {
    pub(crate) fn new() -> Self {
        let white: Entry = Entry { m_width: 1, m_height: 1, m_pixels: WHITE.to_vec(), m_changed: true };
        Self { m_entries: BTreeMap::from([(TextureId::WHITE.index(), white)]), m_next: 1, m_freed: Vec::new() }
    }

    // every texture again, for a host that lost its own
    pub(crate) fn renew(&mut self) {
        for entry in self.m_entries.values_mut() {
            entry.m_changed = true;
        }
    }

    // what the host has to upload or drop, a dropped one has no size
    pub(crate) fn changes(&mut self, out: &mut Vec<TextureChange>) {
        out.clear();
        out.extend(self.m_freed.drain(..).map(TextureChange::gone));

        for (id, entry) in &mut self.m_entries {
            if !std::mem::take(&mut entry.m_changed) {
                continue;
            }

            out.push(TextureChange {
                m_id: *id,
                m_width: entry.m_width,
                m_height: entry.m_height,
                m_pixels: entry.m_pixels.as_ptr(),
            });
        }
    }

    fn entry(&mut self, id: TextureId) -> Result<&mut Entry, RenderError> {
        self.m_entries
            .get_mut(&id.index())
            .ok_or_else(|| RenderError::Texture(format!("texture {} does not exist", id.index())))
    }
}

impl Textures for Store {
    fn white(&self) -> Sprite {
        Sprite { m_texture: TextureId::WHITE, m_uv: Rect::new(0.0, 0.0, 1.0, 1.0), m_size: Vec2::ONE }
    }

    fn create(&mut self, canvas: &PixelCanvas) -> TextureId {
        let id: u32 = self.m_next;

        self.m_next += 1;

        self.m_entries.insert(id, Entry::new(canvas));
        TextureId::new(id)
    }

    fn free(&mut self, id: TextureId) {
        if self.m_entries.remove(&id.index()).is_some() {
            self.m_freed.push(id.index());
        }
    }

    fn replace(&mut self, id: TextureId, canvas: &PixelCanvas) -> Result<(), RenderError> {
        *self.entry(id)? = Entry::new(canvas);
        Ok(())
    }

    fn patch(&mut self, id: TextureId, canvas: &PixelCanvas, area: [u32; 4]) -> Result<(), RenderError> {
        let entry: &mut Entry = self.entry(id)?;
        let [x, y, width, height]: [u32; 4] = area;
        let sized: bool = (entry.m_width, entry.m_height) == (canvas.width(), canvas.height());
        if !sized || x + width > entry.m_width || y + height > entry.m_height {
            return Err(RenderError::Texture(format!("patch outside texture {}", id.index())));
        }

        let stride: usize = entry.m_width as usize * WHITE.len();
        let from: usize = x as usize * WHITE.len();
        let span: usize = width as usize * WHITE.len();
        for row in y as usize..(y + height) as usize {
            let start: usize = row * stride + from;
            entry.m_pixels[start..start + span].copy_from_slice(&canvas.asBytes()[start..start + span]);
        }
        entry.m_changed = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trellis_core::math::Color;

    #[test]
    fn changesAreReportedOnce() {
        let mut store: Store = Store::new();
        let mut found: Vec<TextureChange> = Vec::new();
        let id: TextureId = store.create(&PixelCanvas::new(4, 2));

        store.changes(&mut found);

        assert_eq!(found.iter().map(|change| change.m_id).collect::<Vec<u32>>(), vec![0, id.index()]);

        store.changes(&mut found);

        assert!(found.is_empty());

        store.free(id);
        store.changes(&mut found);

        assert_eq!((found.len(), found[0].m_id, found[0].m_width), (1, id.index(), 0));
    }

    #[test]
    fn aPatchWritesOnlyItsArea() {
        let mut store: Store = Store::new();
        let id: TextureId = store.create(&PixelCanvas::new(4, 4));
        let mut canvas: PixelCanvas = PixelCanvas::new(4, 4);
        canvas.fill(Color::WHITE);

        store.patch(id, &canvas, [1, 1, 2, 2]).unwrap();

        let lit: usize = store.m_entries[&id.index()].m_pixels.iter().filter(|value| **value == 255).count();
        assert_eq!(lit, 16);

        assert!(store.patch(id, &canvas, [3, 3, 2, 2]).is_err());
    }
}
