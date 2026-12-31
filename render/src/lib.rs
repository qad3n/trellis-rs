mod atlas;
mod batch;
mod canvas;
mod error;
mod face;
mod fallback;
mod flat;
#[cfg(feature = "gpu")]
mod gpu;
mod live;
#[cfg(feature = "gpu")]
mod post;
#[cfg(feature = "gpu")]
mod renderer;
mod shape;
#[cfg(feature = "gpu")]
mod surface;
mod text;
mod textures;

pub use atlas::{AtlasBuilder, ShelfPacker};
pub use batch::{BlendMode, DrawList, Sprite, TextureId};
pub use canvas::PixelCanvas;
pub use error::RenderError;
pub use flat::{FLAT_SLOTS, Flat, FlatBatch};
#[cfg(feature = "gpu")]
pub use gpu::Gpu;
pub use live::LiveTexture;
#[cfg(feature = "gpu")]
pub use post::PostPass;
#[cfg(feature = "gpu")]
pub use renderer::{Renderer, SurfaceSettings};
#[cfg(feature = "gpu")]
pub use surface::Surface;
pub use text::{Font, Form, Icons};
pub use textures::Textures;
pub use trellis_core::POST_PARAM_LIMIT;
