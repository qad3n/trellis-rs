use std::borrow::Cow;
use std::path::PathBuf;

const SANS: &[u8] = include_bytes!("../../fonts/DejaVuSans.ttf");
const BOLD: &[u8] = include_bytes!("../../fonts/DejaVuSans-Bold.ttf");
const MONO: &[u8] = include_bytes!("../../fonts/LiberationMono.ttf");

const FOLDERS: [&str; 4] = [
    "/usr/share/fonts/TTF",
    "/usr/share/fonts/truetype/msttcorefonts",
    "/usr/local/share/fonts",
    "/Library/Fonts/Supplemental",
];
// the regular and bold file names in use across systems
const NAMES: [(&str, &str); 3] =
    [("verdana.ttf", "verdanab.ttf"), ("Verdana.ttf", "Verdana_Bold.ttf"), ("Verdana.ttf", "Verdana Bold.ttf")];

// the font files a set draws with
#[derive(Clone, Debug)]
pub struct Faces {
    pub m_sans: Cow<'static, [u8]>,
    pub m_bold: Cow<'static, [u8]>,
    pub m_mono: Cow<'static, [u8]>,
}

impl Faces {
    // the bundled fonts, the same on every system
    pub fn bundled() -> Self {
        Self { m_sans: Cow::Borrowed(SANS), m_bold: Cow::Borrowed(BOLD), m_mono: Cow::Borrowed(MONO) }
    }

    // verdana where the system has it
    pub fn system() -> Self {
        let Some((sans, bold)) = verdana() else {
            return Self::bundled();
        };

        Self { m_sans: Cow::Owned(sans), m_bold: Cow::Owned(bold), ..Self::bundled() }
    }
}

fn folders() -> impl Iterator<Item = PathBuf> {
    let windows: Option<PathBuf> = std::env::var_os("WINDIR").map(|root| PathBuf::from(root).join("Fonts"));
    let home: Option<PathBuf> =
        directories::UserDirs::new().and_then(|dirs| dirs.font_dir().map(std::path::Path::to_path_buf));
    windows.into_iter().chain(home).chain(FOLDERS.iter().map(PathBuf::from))
}

fn verdana() -> Option<(Vec<u8>, Vec<u8>)> {
    for folder in folders() {
        for (sans, bold) in NAMES {
            let (sans, bold): (PathBuf, PathBuf) = (folder.join(sans), folder.join(bold));
            if !sans.is_file() || !bold.is_file() {
                continue;
            }

            match std::fs::read(&sans).and_then(|sans| Ok((sans, std::fs::read(&bold)?))) {
                Ok(pair) => return Some(pair),
                Err(error) => tracing::warn!(path = %folder.display(), %error, "verdana does not read"),
            }
        }
    }
    None
}
