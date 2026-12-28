pub use trellis_core::{FxBuildHasher, FxHashMap, FxHashSet, IVec2, Vec2, disk, math};
pub use trellis_gui::*;
pub use trellis_render as render;

// compiles the readme sample
#[cfg(doctest)]
#[doc = include_str!("../../README.md")]
struct Readme;
