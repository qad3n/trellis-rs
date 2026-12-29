// where copied text lives outside the app
pub trait Pasteboard {
    // none when it holds no text
    fn read(&mut self) -> Option<String>;

    fn write(&mut self, text: &str);
}

// the system clipboard, or a text kept in memory when there is none such as in headless runs
pub struct Clipboard {
    m_system: Option<Box<dyn Pasteboard>>,
    m_local: String,
}

impl Clipboard {
    #[cfg(feature = "desktop")]
    pub fn new() -> Self {
        match arboard::Clipboard::new() {
            Ok(system) => Self::over(system),

            Err(error) => {
                tracing::warn!(%error, "no system clipboard, copies stay inside the app");
                Self::local()
            }
        }
    }

    pub fn local() -> Self { Self { m_system: None, m_local: String::new() } }

    pub fn over(system: impl Pasteboard + 'static) -> Self {
        Self { m_system: Some(Box::new(system)), m_local: String::new() }
    }

    pub fn read(&mut self) -> String {
        match &mut self.m_system {
            Some(system) => system.read().unwrap_or_default(),
            None => self.m_local.clone(),
        }
    }

    pub fn write(&mut self, text: &str) {
        match &mut self.m_system {
            Some(system) => system.write(text),
            None => self.m_local = text.to_string(),
        }
    }
}

#[cfg(feature = "desktop")]
impl Default for Clipboard {
    fn default() -> Self { Self::new() }
}

#[cfg(feature = "desktop")]
impl Pasteboard for arboard::Clipboard {
    fn read(&mut self) -> Option<String> {
        match self.get_text() {
            Ok(text) => Some(text),

            Err(error) => {
                tracing::debug!(%error, "clipboard read gave no text");
                None
            }
        }
    }

    fn write(&mut self, text: &str) {
        if let Err(error) = self.set_text(text) {
            tracing::error!(%error, "clipboard write failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aLocalClipboardReadsBackWhatWasWritten() {
        let mut clipboard: Clipboard = Clipboard::local();
        assert_eq!(clipboard.read(), "");

        clipboard.write("seed");

        assert_eq!(clipboard.read(), "seed");
    }
}
