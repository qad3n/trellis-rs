// the system clipboard, or a text kept in memory when there is none such as in headless runs
pub struct Clipboard {
    m_system: Option<arboard::Clipboard>,
    m_local: String,
}

impl Clipboard {
    pub fn new() -> Self {
        let system: Option<arboard::Clipboard> = match arboard::Clipboard::new() {
            Ok(system) => Some(system),

            Err(error) => {
                tracing::warn!(%error, "no system clipboard, copies stay inside the app");
                None
            }
        };
        Self { m_system: system, m_local: String::new() }
    }

    pub fn local() -> Self { Self { m_system: None, m_local: String::new() } }

    pub fn read(&mut self) -> String {
        let Some(system) = &mut self.m_system else {
            return self.m_local.clone();
        };

        match system.get_text() {
            Ok(text) => text,

            Err(error) => {
                tracing::debug!(%error, "clipboard read gave no text");
                String::new()
            }
        }
    }

    pub fn write(&mut self, text: &str) {
        let Some(system) = &mut self.m_system else {
            self.m_local = text.to_string();
            return;
        };

        if let Err(error) = system.set_text(text) {
            tracing::error!(%error, "clipboard write failed");
        }
    }
}

impl Default for Clipboard {
    fn default() -> Self { Self::new() }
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
