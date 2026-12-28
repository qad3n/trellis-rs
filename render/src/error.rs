use thiserror::Error;

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("no usable gpu adapter: {0}")]
    Adapter(String),
    #[error("gpu device request failed: {0}")]
    Device(String),
    #[error("surface error: {0}")]
    Surface(String),
    #[error("frame capture failed: {0}")]
    Capture(String),
    #[error("texture error: {0}")]
    Texture(String),
    #[error("image error: {0}")]
    Image(String),
    #[error("atlas error: {0}")]
    Atlas(String),
    #[error("font error: {0}")]
    Font(String),
    #[error("shader error: {0}")]
    Shader(String),
}
