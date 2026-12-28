pub mod disk;
pub mod math;

pub use glam::{IVec2, Vec2};
// fast hashing for trusted keys only
pub use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};

// most params one post shader takes
pub const POST_PARAM_LIMIT: usize = 16;
