use std::path::{Component, Path, PathBuf};

// longest file name most file systems take
const NAME_LIMIT: usize = 255;
// characters no file name may hold on any desktop system
const FORBIDDEN: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
// names windows keeps for devices
const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];
const NUMBERED: [&str; 2] = ["com", "lpt"];

// none when a file or folder name is usable, otherwise a plain sentence saying why not
pub(crate) fn checkName(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Type a name".to_string());
    }

    if let Some(bad) = name.chars().find(|character| FORBIDDEN.contains(character) || character.is_control()) {
        return Err(format!("A name can not hold {bad:?}"));
    }

    if name == "." || name == ".." {
        return Err("That name is kept by the system".to_string());
    }

    if name.ends_with(' ') || name.ends_with('.') {
        return Err("A name can not end with a space or a dot".to_string());
    }

    if name.len() > NAME_LIMIT {
        return Err(format!("A name can be at most {NAME_LIMIT} bytes long"));
    }

    let stem: String = name.split('.').next().unwrap_or(name).to_lowercase();
    let numbered: bool = NUMBERED.iter().any(|prefix| {
        stem.strip_prefix(prefix)
            .is_some_and(|digit| digit.len() == 1 && digit.chars().all(|character| character.is_ascii_digit()))
    });
    if RESERVED.contains(&stem.as_str()) || numbered {
        return Err("That name is kept by the system".to_string());
    }
    Ok(())
}

// the name with the first filter extension added when it has none of them
pub(crate) fn withExtension(name: &str, filter: &[String]) -> String {
    match filter.first() {
        Some(extension) if !matches(Path::new(name), filter) => format!("{name}.{extension}"),
        _ => name.to_string(),
    }
}

// whether a path's extension or whole file name is one of the filter's, an empty filter takes everything
pub(crate) fn matches(path: &Path, filter: &[String]) -> bool {
    if filter.is_empty() {
        return true;
    }

    let lower = |part: Option<&std::ffi::OsStr>| part.and_then(|part| part.to_str()).map(str::to_lowercase);
    let extension: Option<String> = lower(path.extension());
    let name: Option<String> = lower(path.file_name());
    [extension, name].into_iter().flatten().any(|part| filter.contains(&part))
}

// each folder from the root down to the path with the label a breadcrumb shows
pub(crate) fn crumbs(path: &Path) -> Vec<(String, PathBuf)> {
    let mut walked: PathBuf = PathBuf::new();
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    for component in path.components() {
        walked.push(component.as_os_str());
        let label: String = match component {
            Component::RootDir => std::path::MAIN_SEPARATOR.to_string(),
            Component::Prefix(prefix) => prefix.as_os_str().to_string_lossy().into_owned(),
            other => other.as_os_str().to_string_lossy().into_owned(),
        };
        let joined: bool = matches!(component, Component::RootDir) && found.last().is_some();
        if joined {
            if let Some(last) = found.last_mut() {
                *last = (format!("{}{}", last.0, label), walked.clone());
            }
            continue;
        }
        found.push((label, walked.clone()));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namesRefuseWhatSystemsRefuse() {
        assert!(checkName("map.json").is_ok());
        assert!(checkName("").is_err());
        assert!(checkName("a/b").is_err());
        assert!(checkName("tab\there").is_err());
        assert!(checkName("..").is_err());
        assert!(checkName("name.").is_err());
        assert!(checkName("CON.txt").is_err());
        assert!(checkName("com3").is_err());
        assert!(checkName("compass").is_ok());
        assert!(checkName(&"x".repeat(NAME_LIMIT + 1)).is_err());
    }

    #[test]
    fn savedNamesGetTheFilterExtension() {
        let filter: Vec<String> = vec!["toml".to_string(), "json".to_string()];
        assert_eq!(withExtension("theme", &filter), "theme.toml");
        assert_eq!(withExtension("theme.JSON", &filter), "theme.JSON");
        assert_eq!(withExtension("theme", &[]), "theme");

        assert!(matches(Path::new("a/b.Toml"), &filter));
        assert!(!matches(Path::new("a/b"), &filter));
        assert!(matches(Path::new("game/Project.toml"), &["project.toml".to_string()]));
        assert!(!matches(Path::new("game/other.toml"), &["project.toml".to_string()]));
    }

    #[cfg(unix)]
    #[test]
    fn crumbsWalkFromTheRoot() {
        let found: Vec<(String, PathBuf)> = crumbs(Path::new("/home/user"));
        let labels: Vec<&str> = found.iter().map(|(label, _)| label.as_str()).collect();
        assert_eq!(labels, vec!["/", "home", "user"]);
        assert_eq!(found[1].1, PathBuf::from("/home"));
    }
}
