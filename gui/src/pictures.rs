use crate::context::Id;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};
use trellis_core::math::Rect;
use trellis_core::{FxHashMap, Vec2};
use trellis_render::{PixelCanvas, Sprite, TextureId, Textures};

mod limits {
    use std::time::Duration;

    // how long a picture may go undrawn before its texture is freed
    pub const IDLE: Duration = Duration::from_secs(10);
    // how often a drawn picture looks at its file for changes
    pub const RECHECK: Duration = Duration::from_secs(1);
}

// which part of a picture file draws
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Cut {
    #[default]
    Whole,
    // a rect in the file's pixels
    Region(Rect),
    // one cell of a sheet of equal frames counted left to right then down
    Frame {
        size: Vec2,
        index: u32,
    },
}

// a png file, relative paths start at the project root
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub m_path: PathBuf,
    pub m_cut: Cut,
    // drawn flipped left to right
    pub m_mirror: bool,
}

impl Picture {
    pub fn new(path: impl Into<PathBuf>) -> Self { Self { m_path: path.into(), m_cut: Cut::Whole, m_mirror: false } }

    pub fn withRegion(mut self, region: Rect) -> Self {
        self.m_cut = Cut::Region(region);
        self
    }

    pub fn withFrame(mut self, size: Vec2, index: u32) -> Self {
        self.m_cut = Cut::Frame { size, index };
        self
    }

    pub fn withMirror(mut self, mirror: bool) -> Self {
        self.m_mirror = mirror;
        self
    }
}

// what an image widget or the painter draws, a loaded sprite or a picture file
#[derive(Clone, Debug)]
pub enum Source {
    Sprite(Sprite),
    Picture(Picture),
}

impl From<Sprite> for Source {
    fn from(sprite: Sprite) -> Self { Self::Sprite(sprite) }
}

impl From<&Sprite> for Source {
    fn from(sprite: &Sprite) -> Self { Self::Sprite(*sprite) }
}

impl From<Picture> for Source {
    fn from(picture: Picture) -> Self { Self::Picture(picture) }
}

impl From<&Picture> for Source {
    fn from(picture: &Picture) -> Self { Self::Picture(picture.clone()) }
}

impl From<&str> for Source {
    fn from(path: &str) -> Self { Self::Picture(Picture::new(path)) }
}

impl From<&String> for Source {
    fn from(path: &String) -> Self { Self::Picture(Picture::new(path)) }
}

impl From<String> for Source {
    fn from(path: String) -> Self { Self::Picture(Picture::new(path)) }
}

impl From<&Path> for Source {
    fn from(path: &Path) -> Self { Self::Picture(Picture::new(path)) }
}

impl From<PathBuf> for Source {
    fn from(path: PathBuf) -> Self { Self::Picture(Picture::new(path)) }
}

struct Entry {
    // the file on disk, the key is the path as asked for
    m_full: PathBuf,
    // none after a failed load
    m_sprite: Option<Sprite>,
    m_modified: Option<SystemTime>,
    m_checked: Option<Instant>,
    m_used: Instant,
}

// a texture of pixels a caller made, kept while its stamp holds
struct Made {
    m_stamp: u64,
    m_sprite: Option<Sprite>,
    m_used: Instant,
}

// picture textures keyed by the path as asked for, reloaded when the file changes and freed when idle
#[derive(Default)]
pub struct Pictures {
    m_root: Option<PathBuf>,
    m_entries: FxHashMap<PathBuf, Entry>,
    m_made: FxHashMap<Id, Made>,
}

impl Pictures {
    pub fn root(&self) -> Option<&Path> { self.m_root.as_deref() }

    pub fn setRoot(&mut self, root: Option<PathBuf>) {
        if self.m_root == root {
            return;
        }

        self.m_root = root;

        // relative keys now name other files so every entry looks again on its next draw
        for entry in self.m_entries.values_mut() {
            entry.m_checked = None;
        }
    }

    // the path with the project root in front unless it is absolute or no root is set
    pub fn resolve(&self, path: &Path) -> PathBuf {
        match &self.m_root {
            Some(root) if path.is_relative() => root.join(path),
            _ => path.to_path_buf(),
        }
    }

    // the sprite to draw this frame, never kept across frames since idle textures are freed
    pub fn sprite(&mut self, gpu: &mut dyn Textures, picture: &Picture) -> Option<Sprite> {
        let whole: Sprite = self.whole(gpu, &picture.m_path)?;
        let region: Rect = cut(whole.m_size, picture.m_cut)?;
        let part: Sprite = whole.sub(region);
        if !picture.m_mirror {
            return Some(part);
        }

        let uv: Rect = part.m_uv;
        Some(Sprite { m_uv: Rect::new(uv.right(), uv.y, -uv.w, uv.h), ..part })
    }

    // the texture of pixels the caller makes, made again only when the stamp changes
    pub(crate) fn made(
        &mut self,
        gpu: &mut dyn Textures,
        id: Id,
        stamp: u64,
        make: impl FnOnce() -> PixelCanvas,
    ) -> Option<Sprite> {
        let now: Instant = Instant::now();
        let Some(made) = self.m_made.get_mut(&id) else {
            let sprite: Option<Sprite> = place(gpu, &make(), None);
            self.m_made.insert(id, Made { m_stamp: stamp, m_sprite: sprite, m_used: now });
            return sprite;
        };

        made.m_used = now;
        if made.m_stamp != stamp {
            made.m_stamp = stamp;
            made.m_sprite = place(gpu, &make(), made.m_sprite);
        }

        made.m_sprite
    }

    // frees the textures of pictures no window drew for a while
    pub(crate) fn sweep(&mut self, gpu: &mut dyn Textures) {
        let now: Instant = Instant::now();
        let mut keep = |used: Instant, sprite: Option<Sprite>| {
            let idle: bool = now.duration_since(used) >= limits::IDLE;
            if idle && let Some(sprite) = sprite {
                gpu.free(sprite.m_texture);
            }
            !idle
        };
        self.m_entries.retain(|_, entry| keep(entry.m_used, entry.m_sprite));

        self.m_made.retain(|_, made| keep(made.m_used, made.m_sprite));
    }

    // a hit borrows the asked path and allocates nothing, only a new or due entry resolves and stats its file
    fn whole(&mut self, gpu: &mut dyn Textures, path: &Path) -> Option<Sprite> {
        let now: Instant = Instant::now();
        if !self.m_entries.contains_key(path) {
            let entry: Entry =
                Entry { m_full: self.resolve(path), m_sprite: None, m_modified: None, m_checked: None, m_used: now };
            self.m_entries.insert(path.to_path_buf(), entry);
        }

        let root: Option<&Path> = self.m_root.as_deref();
        let entry: &mut Entry = self.m_entries.get_mut(path)?;
        entry.m_used = now;

        let due: bool = entry.m_checked.is_none_or(|checked| now.duration_since(checked) >= limits::RECHECK);
        if !due {
            return entry.m_sprite;
        }

        let full: PathBuf = match root {
            Some(root) if path.is_relative() => root.join(path),
            _ => path.to_path_buf(),
        };
        let moved: bool = full != entry.m_full;
        let first: bool = entry.m_checked.is_none();

        entry.m_checked = Some(now);
        entry.m_full = full;

        let modified: Option<SystemTime> = modifiedAt(&entry.m_full);
        let same: bool = !first && !moved && modified == entry.m_modified;
        if same {
            return entry.m_sprite;
        }

        entry.m_modified = modified;
        entry.m_sprite = upload(gpu, &entry.m_full, entry.m_sprite);
        entry.m_sprite
    }
}

fn modifiedAt(path: &Path) -> Option<SystemTime> { std::fs::metadata(path).and_then(|meta| meta.modified()).ok() }

// loads the file into the previous texture when there is one, a failed load frees it
fn upload(gpu: &mut dyn Textures, path: &Path, previous: Option<Sprite>) -> Option<Sprite> {
    let canvas: PixelCanvas = match PixelCanvas::loadPng(path) {
        Ok(canvas) => canvas,
        Err(error) => {
            tracing::warn!(%error, "picture failed to load");

            if let Some(sprite) = previous {
                gpu.free(sprite.m_texture);
            }
            return None;
        }
    };

    place(gpu, &canvas, previous)
}

// puts the pixels into the previous texture when it takes them, else into a new one, none for an empty canvas
fn place(gpu: &mut dyn Textures, canvas: &PixelCanvas, previous: Option<Sprite>) -> Option<Sprite> {
    let empty: bool = canvas.width() == 0 || canvas.height() == 0;
    if empty {
        if let Some(sprite) = previous {
            gpu.free(sprite.m_texture);
        }
        return None;
    }

    let texture: TextureId = match previous {
        Some(sprite) => match gpu.replace(sprite.m_texture, canvas) {
            Ok(()) => sprite.m_texture,
            Err(error) => {
                tracing::warn!(%error, "texture refill failed, uploading anew");

                gpu.free(sprite.m_texture);
                gpu.create(canvas)
            }
        },
        None => gpu.create(canvas),
    };
    let size: Vec2 = Vec2::new(canvas.width() as f32, canvas.height() as f32);
    Some(Sprite { m_texture: texture, m_uv: Rect::new(0.0, 0.0, 1.0, 1.0), m_size: size })
}

// the pixel rect a cut takes from a picture of the given size, none when it falls outside
fn cut(sheet: Vec2, cut: Cut) -> Option<Rect> {
    match cut {
        Cut::Whole => Some(Rect::new(0.0, 0.0, sheet.x, sheet.y)),
        Cut::Region(region) => Rect::new(0.0, 0.0, sheet.x, sheet.y).encloses(&region).then_some(region),
        Cut::Frame { size, index } => frame(sheet, size, index),
    }
}

fn frame(sheet: Vec2, size: Vec2, index: u32) -> Option<Rect> {
    if size.x <= 0.0 || size.y <= 0.0 {
        return None;
    }

    let columns: u32 = (sheet.x / size.x).floor() as u32;
    let rows: u32 = (sheet.y / size.y).floor() as u32;
    if columns == 0 || index >= columns * rows {
        return None;
    }

    let (column, row): (u32, u32) = (index % columns, index / columns);
    Some(Rect::new(column as f32 * size.x, row as f32 * size.y, size.x, size.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: Vec2 = Vec2::new(48.0, 32.0);
    const CELL: Vec2 = Vec2::new(16.0, 16.0);

    #[test]
    fn framesCountAcrossThenDown() {
        assert_eq!(frame(SHEET, CELL, 0), Some(Rect::new(0.0, 0.0, 16.0, 16.0)));
        assert_eq!(frame(SHEET, CELL, 4), Some(Rect::new(16.0, 16.0, 16.0, 16.0)));
        assert_eq!(frame(SHEET, CELL, 6), None);
        assert_eq!(frame(SHEET, Vec2::ZERO, 0), None);
    }

    #[test]
    fn regionsOutsideThePictureAreRefused() {
        assert!(cut(SHEET, Cut::Region(Rect::new(32.0, 16.0, 16.0, 16.0))).is_some());
        assert!(cut(SHEET, Cut::Region(Rect::new(40.0, 0.0, 16.0, 16.0))).is_none());

        assert_eq!(cut(SHEET, Cut::Whole), Some(Rect::new(0.0, 0.0, 48.0, 32.0)));
    }

    #[test]
    fn relativePathsStartAtTheRoot() {
        let mut pictures: Pictures = Pictures::default();
        assert_eq!(pictures.resolve(Path::new("art/a.png")), PathBuf::from("art/a.png"));

        pictures.setRoot(Some(PathBuf::from("/game")));

        assert_eq!(pictures.resolve(Path::new("art/a.png")), PathBuf::from("/game/art/a.png"));
        assert_eq!(pictures.resolve(Path::new("/abs/b.png")), PathBuf::from("/abs/b.png"));
    }
}
