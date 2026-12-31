// c interface for a host that brings its own window and renderer, such as a game engine
#![allow(unsafe_code)]
// only the host calls exports and it keeps every pointer it passes alive
#![allow(clippy::not_unsafe_ptr_arg_deref)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod abi;
mod array;
mod error;
mod guard;
#[cfg(windows)]
mod heap;
mod host;
mod keys;
mod live;
mod output;
mod session;
#[cfg(windows)]
mod slots;
mod store;
mod text;
#[cfg(windows)]
mod unload;

pub use abi::*;
pub use host::Host;
pub use output::{FrameOutput, TextureChange};
pub use session::{FrameInput, Session};
pub use text::Text;
