use std::ffi::OsString;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use thiserror::Error;

const TEMP_MARK: &str = ".tmp-";

// one step of a save, named in errors
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Prepare,
    Create,
    Write,
    Sync,
    Rename,
}

impl std::fmt::Display for Step {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let verb: &str = match self {
            Self::Prepare => "make the folder for",
            Self::Create => "create a temp file for",
            Self::Write => "write",
            Self::Sync => "flush",
            Self::Rename => "replace",
        };
        formatter.write_str(verb)
    }
}

#[derive(Debug, Error)]
#[error("cannot {step} {path}: {source}")]
pub struct DiskError {
    pub step: Step,
    pub path: PathBuf,
    pub source: std::io::Error,
}

// replaces a file whole through a temp file
pub fn saveText(path: &Path, text: &str) -> Result<(), DiskError> {
    let fault = |step: Step| move |source: std::io::Error| DiskError { step, path: path.to_path_buf(), source };
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(fault(Step::Prepare))?;
    }

    let temp: PathBuf = temp(path);
    let placed: Result<(), DiskError> = stage(&temp, text)
        .map_err(|(step, source)| fault(step)(source))
        .and_then(|()| std::fs::rename(&temp, path).map_err(fault(Step::Rename)));
    if placed.is_err() {
        discard(&temp);
    }

    placed
}

fn stage(temp: &Path, text: &str) -> Result<(), (Step, std::io::Error)> {
    let mut file: File = File::create(temp).map_err(|source| (Step::Create, source))?;
    file.write_all(text.as_bytes()).map_err(|source| (Step::Write, source))?;
    file.sync_all().map_err(|source| (Step::Sync, source))
}

fn discard(temp: &Path) {
    if let Err(error) = std::fs::remove_file(temp)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(path = %temp.display(), %error, "temp file left behind");
    }
}

fn temp(path: &Path) -> PathBuf {
    let mut name: OsString = path.file_name().map(ToOwned::to_owned).unwrap_or_default();
    name.push(format!("{TEMP_MARK}{}", std::process::id()));
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("trellis-disk-{name}-{}", std::process::id()))
    }

    #[test]
    fn aSaveMakesItsFolderAndReplacesTheOldText() {
        let root: PathBuf = scratch("replace");
        let path: PathBuf = root.join("nested/theme.toml");
        saveText(&path, "first").unwrap();
        saveText(&path, "second").unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        assert_eq!(std::fs::read_dir(root.join("nested")).unwrap().count(), 1);

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn aFailedSaveNamesItsStepAndLeavesNoTemp() {
        let root: PathBuf = scratch("failed");
        let path: PathBuf = root.join("taken");
        std::fs::create_dir_all(path.join("child")).unwrap();

        assert_eq!(saveText(&path, "text").unwrap_err().step, Step::Rename);
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);

        std::fs::remove_dir_all(&root).unwrap();
    }
}
