use thiserror::Error;
use trellis_gui::GuiError;

#[derive(Debug, Error)]
pub(crate) enum BridgeError {
    #[error(transparent)]
    Gui(#[from] GuiError),
    #[error("log sink: {0}")]
    Log(#[from] tracing::subscriber::SetGlobalDefaultError),
}
