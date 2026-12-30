//! Where the program finds and keeps its files.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

/// The system does not say where a folder is.
#[derive(Debug, thiserror::Error)]
#[error("The system does not say where this user's {0} is")]
pub(crate) struct NoFolder(&'static str);

/// Where the guard keeps its files. Each port has a folder of its own, and nothing else may be in it.
pub(crate) fn of_the_guard(port: u16) -> Result<PathBuf, NoFolder> {
    Ok(of_the_user()?
        .join("OpsFloor")
        .join(format!("guard-{port}")))
}

/// `AppData\Local`, which no other user can read. The guard counts on that.
#[cfg(windows)]
fn of_the_user() -> Result<PathBuf, NoFolder> {
    named("LOCALAPPDATA").ok_or(NoFolder("AppData\\Local"))
}

#[cfg(not(windows))]
fn of_the_user() -> Result<PathBuf, NoFolder> {
    named("XDG_STATE_HOME")
        // The rule of that name says that a relative path does not count.
        .filter(|folder| folder.is_absolute())
        .or_else(|| Some(env::home_dir()?.join(".local/state")))
        .ok_or(NoFolder("home folder"))
}

/// Where Claude Code writes, which the command `claude` finds in the same way.
pub(crate) fn of_claude() -> Result<PathBuf, NoFolder> {
    named("CLAUDE_CONFIG_DIR")
        .or_else(|| Some(env::home_dir()?.join(".claude")))
        .ok_or(NoFolder("home folder"))
}

/// Where Codex writes, which the command `codex` finds in the same way.
pub(crate) fn of_codex() -> Result<PathBuf, NoFolder> {
    named("CODEX_HOME")
        .or_else(|| Some(env::home_dir()?.join(".codex")))
        .ok_or(NoFolder("home folder"))
}

/// A folder that the environment names. An empty name is none.
fn named(variable: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .filter(|name| !name.is_empty())
        .map(PathBuf::from)
}

/// Where a file really is, so that a program outside of the app that started us finds it too.
pub(crate) fn real(path: &Path) -> io::Result<PathBuf> {
    Ok(plain(fs::canonicalize(path)?))
}

/// Windows gives the real path in a long form, `\\?\C:\…`, which not every program understands.
fn plain(path: PathBuf) -> PathBuf {
    path.to_str()
        .and_then(|text| text.strip_prefix(r"\\?\"))
        .filter(|text| text.as_bytes().get(1) == Some(&b':'))
        .map(PathBuf::from)
        .unwrap_or(path)
}

/// Whether Windows has put the file into the private place of an app, as it does for what the Claude app starts.
pub(crate) fn is_an_apps_own(real: &Path) -> bool {
    let path = real.to_string_lossy().to_lowercase();
    path.split_once(r"\appdata\local\packages\")
        .is_some_and(|(_, inside)| inside.contains(r"\localcache\"))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{is_an_apps_own, of_the_guard, plain};

    #[test]
    fn two_ports_never_share_a_folder() {
        let folder = of_the_guard(8822).unwrap();
        assert_ne!(folder, of_the_guard(8823).unwrap());
        assert!(folder.ends_with("OpsFloor/guard-8822"), "{folder:?}");
    }

    #[test]
    fn a_path_is_shown_as_people_know_it() {
        for (long, short) in [
            (r"\\?\C:\Users\me\open.html", r"C:\Users\me\open.html"),
            // Without its beginning it would be another place.
            (r"\\?\UNC\server\open.html", r"\\?\UNC\server\open.html"),
            ("/home/me/open.html", "/home/me/open.html"),
        ] {
            assert_eq!(plain(PathBuf::from(long)), Path::new(short));
        }
    }

    #[test]
    fn an_apps_private_place_is_known() {
        let own = r"C:\Users\me\AppData\Local\OpsFloor\guard-8822\open.html";
        let apps = r"C:\Users\me\AppData\Local\Packages\Some_App\LocalCache\Local\OpsFloor\guard-8822\open.html";
        assert!(!is_an_apps_own(Path::new(own)));
        assert!(is_an_apps_own(Path::new(apps)));
    }
}
