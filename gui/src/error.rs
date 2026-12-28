use std::path::PathBuf;
use thiserror::Error;
use trellis_render::RenderError;

#[derive(Debug, Error)]
pub enum GuiError {
    #[error(transparent)]
    Render(#[from] RenderError),
    #[error("window: {0}")]
    Window(#[from] winit::error::OsError),
    #[error("event loop: {0}")]
    EventLoop(#[from] winit::error::EventLoopError),
    #[error("app: {0}")]
    App(String),
    #[error("theme: {0}")]
    Theme(String),
    #[error("dock layout: {0}")]
    Layout(String),
    #[error("script: {0}")]
    Script(String),
    #[error(transparent)]
    Disk(#[from] trellis_core::disk::DiskError),
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
}
