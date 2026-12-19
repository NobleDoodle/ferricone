//! Which of the keyboard-driven Hyprland desktops Ferricone knows this is, if
//! any: Kaizian or Omarchy. Both manage windows themselves (src/chrome.rs
//! leaves out the window buttons), keep a current theme Ferricone can follow
//! (src/theme.rs), and Kaizian also updates the packages it ships
//! (src/update.rs).

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Desktop {
    Kaizian,
    Omarchy,
}

impl Desktop {
    /// The desktop's name, as its own interface writes it.
    pub fn name(self) -> &'static str {
        match self {
            Desktop::Kaizian => "Kaizian",
            Desktop::Omarchy => "Omarchy",
        }
    }

    /// Where its theme switcher keeps the current theme, `current/theme`
    /// inside. Both write $HOME/.local/state, not $XDG_STATE_HOME.
    pub fn state_dir(self, home: &Path) -> PathBuf {
        home.join(match self {
            Desktop::Kaizian => ".local/state/kaizian/current",
            Desktop::Omarchy => ".local/state/omarchy/current",
        })
    }
}

/// The desktop this runs on, as it was at start.
pub fn running() -> Option<Desktop> {
    static RUNNING: std::sync::OnceLock<Option<Desktop>> = std::sync::OnceLock::new();
    *RUNNING.get_or_init(|| {
        let os_release = ["/etc/os-release", "/usr/lib/os-release"]
            .iter()
            .find_map(|path| std::fs::read_to_string(path).ok());
        let home = std::env::var_os("HOME").map(PathBuf::from);
        detect(os_release.as_deref(), |name| std::env::var_os(name), home.as_deref())
    })
}

/// Kaizian first: it is a distribution of its own (os-release `ID=kaizian`)
/// and sets KAIZIAN_PATH in its sessions. Omarchy is one since 4.x
/// (`ID=omarchy`); before that it was set up on Arch, and only its install
/// folder told.
fn detect(
    os_release: Option<&str>,
    env: impl Fn(&str) -> Option<OsString>,
    home: Option<&Path>,
) -> Option<Desktop> {
    let names = |id| os_release.is_some_and(|text| os_release_names(text, id));
    let env_dir = |name| env(name).is_some_and(|dir| Path::new(&dir).is_dir());
    if names("kaizian") || env_dir("KAIZIAN_PATH") {
        return Some(Desktop::Kaizian);
    }
    if names("omarchy")
        || env_dir("OMARCHY_PATH")
        || home.is_some_and(|home| home.join(".local/share/omarchy/bin").is_dir())
    {
        return Some(Desktop::Omarchy);
    }
    None
}

/// os-release's `ID`, or `ID_LIKE` for a system built on it, is `id`.
fn os_release_names(os_release: &str, id: &str) -> bool {
    os_release.lines().any(|line| {
        line.strip_prefix("ID=")
            .or_else(|| line.strip_prefix("ID_LIKE="))
            .is_some_and(|ids| ids.trim_matches(['"', '\'']).split_whitespace().any(|i| i == id))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_env(_: &str) -> Option<OsString> {
        None
    }

    #[test]
    fn os_release_names_the_desktop() {
        assert!(os_release_names("NAME=\"Omarchy\"\nID=omarchy\nID_LIKE=arch\n", "omarchy"));
        assert!(os_release_names("ID=\"omarchy\"\n", "omarchy"));
        assert!(os_release_names("ID=someos\nID_LIKE=\"omarchy arch\"\n", "omarchy"));
        assert!(!os_release_names("NAME=\"Arch Linux\"\nID=arch\n", "omarchy"));
        assert!(!os_release_names("NAME=\"Omarchy\"\nID=fedora\nID_LIKE=\"rhel centos\"\n", "omarchy"));
        assert!(!os_release_names("", "omarchy"));
        assert!(os_release_names("NAME=\"Kaizian\"\nID=kaizian\nID_LIKE=debian\n", "kaizian"));
        assert!(!os_release_names("NAME=\"Debian GNU/Linux\"\nID=debian\n", "kaizian"));
    }

    #[test]
    fn kaizian_from_os_release_or_its_path() {
        let kaizian = "NAME=\"Kaizian\"\nID=kaizian\nID_LIKE=debian\n";
        assert_eq!(detect(Some(kaizian), no_env, None), Some(Desktop::Kaizian));
        let tmp = std::env::temp_dir();
        let path = |name: &str| (name == "KAIZIAN_PATH").then(|| tmp.clone().into_os_string());
        assert_eq!(detect(Some("ID=debian\n"), path, None), Some(Desktop::Kaizian));
        // A KAIZIAN_PATH that names no folder is not Kaizian.
        let gone = |name: &str| (name == "KAIZIAN_PATH").then(|| OsString::from("/nonexistent/kaizian"));
        assert_eq!(detect(Some("ID=debian\n"), gone, None), None);
    }

    #[test]
    fn omarchy_and_neither() {
        assert_eq!(detect(Some("ID=omarchy\n"), no_env, None), Some(Desktop::Omarchy));
        assert_eq!(detect(Some("ID=debian\n"), no_env, None), None);
        assert_eq!(detect(None, no_env, None), None);
    }

    #[test]
    fn state_dirs() {
        let home = Path::new("/home/u");
        assert_eq!(Desktop::Kaizian.state_dir(home), Path::new("/home/u/.local/state/kaizian/current"));
        assert_eq!(Desktop::Omarchy.state_dir(home), Path::new("/home/u/.local/state/omarchy/current"));
    }
}
