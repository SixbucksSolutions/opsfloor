//! The guard's two files, which this user alone can read: the secret, and the page that takes it to the browser.

use std::{
    fs::{self, File},
    io::{self, ErrorKind, Write as _},
    path::{Path, PathBuf},
};

use crate::{GuardError, new_secret, secret::Secret};

const SECRET: &str = "secret";
const DOOR: &str = "open.html";

/// The secret that is kept in the folder. A new one, when there is none, or when somebody else could have read or written it.
pub(crate) fn secret(folder: &Path) -> Result<Secret, GuardError> {
    let failed = |source| GuardError::Files {
        folder: folder.to_owned(),
        source,
    };
    let path = folder.join(SECRET);
    let trusted =
        system::is_private(folder).map_err(failed)? && system::is_private(&path).map_err(failed)?;
    system::make_private(folder).map_err(failed)?;

    let kept = match fs::read(&path) {
        Ok(bytes) if trusted => str::from_utf8(&bytes).ok().and_then(Secret::from_text),
        Ok(_) => None,
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(failed(error)),
    };
    let secret = if let Some(secret) = kept {
        secret
    } else {
        tracing::info!("Made a new secret. A browser that had the old one has to be let in again");
        new_secret()?
    };
    // A kept one is written again too. So its file has the folder's rights, whatever it had before.
    write(&path, secret.reveal()).map_err(failed)?;
    Ok(secret)
}

/// Writes the page that takes the secret to the browser, and says where it is.
pub(crate) fn door(folder: &Path, page: &str) -> Result<PathBuf, GuardError> {
    let path = folder.join(DOOR);
    write(&path, page).map_err(|source| GuardError::Files {
        folder: folder.to_owned(),
        source,
    })?;
    Ok(path)
}

/// Writes a new file and puts it in the place of the old one. So nobody reads half of it, and nobody who had the old one open reads it.
fn write(path: &Path, text: &str) -> io::Result<()> {
    let new = path.with_extension("new");
    match fs::remove_file(&new) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        Ok(()) | Err(_) => {}
    }
    let mut file: File = system::create(&new)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(&new, path)
}

#[cfg(unix)]
mod system {
    use std::{
        fs::{self, DirBuilder, File, OpenOptions, Permissions},
        io::{self, ErrorKind},
        os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _},
        path::Path,
    };

    const THIS_USER: u32 = 0o700;
    const READ_AND_WRITE: u32 = 0o600;
    const EVERYBODY_ELSE: u32 = 0o077;

    /// Whether nobody else can use it. What is not there is private, and what is a link is not.
    pub(super) fn is_private(path: &Path) -> io::Result<bool> {
        match fs::symlink_metadata(path) {
            Ok(found) => {
                Ok(!found.is_symlink() && found.permissions().mode() & EVERYBODY_ELSE == 0)
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
            Err(error) => Err(error),
        }
    }

    pub(super) fn make_private(folder: &Path) -> io::Result<()> {
        DirBuilder::new()
            .recursive(true)
            .mode(THIS_USER)
            .create(folder)?;
        fs::set_permissions(folder, Permissions::from_mode(THIS_USER))
    }

    pub(super) fn create(path: &Path) -> io::Result<File> {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(READ_AND_WRITE)
            .open(path)
    }
}

/// Rust's library cannot set who may read a file on Windows, and calling the system for it is `unsafe`, which this workspace forbids. So
/// two programs of Windows do it. The files get the rights of their folder, since they are made in it.
#[cfg(windows)]
mod system {
    use std::{
        env,
        ffi::OsStr,
        fs::{self, File, OpenOptions},
        io,
        os::windows::process::CommandExt as _,
        path::{Path, PathBuf},
        process::Command,
    };

    /// Shows no window while the program runs.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    /// Not looked at here: a new folder in the user's own is closed to other users from the start.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "It has the shape of the one for the other systems"
    )]
    pub(super) const fn is_private(_path: &Path) -> io::Result<bool> {
        Ok(true)
    }

    pub(super) fn make_private(folder: &Path) -> io::Result<()> {
        fs::create_dir_all(folder)?;
        let user = run(
            "whoami.exe",
            &["/user", "/fo", "csv", "/nh"].map(OsStr::new),
        )?;
        // It answers "<computer>\<name>","S-1-5-21-…". The number is used, since a name can be that of two users.
        let number = user
            .trim()
            .trim_end_matches('"')
            .rsplit('"')
            .next()
            .filter(|number| number.starts_with("S-1-"))
            .ok_or_else(|| io::Error::other("Windows did not say which user this is"))?;
        // First what was given to anybody by hand goes, and then what the folder has from the one above.
        run("icacls.exe", &[folder.as_os_str(), OsStr::new("/reset")])?;
        let grant = format!("*{number}:(OI)(CI)F");
        run(
            "icacls.exe",
            &[
                folder.as_os_str(),
                OsStr::new("/inheritance:r"),
                OsStr::new("/grant:r"),
                OsStr::new(&grant),
            ],
        )?;
        Ok(())
    }

    pub(super) fn create(path: &Path) -> io::Result<File> {
        OpenOptions::new().write(true).create_new(true).open(path)
    }

    /// Runs a program of Windows by its full path, so that no other of its name is taken.
    fn run(program: &str, arguments: &[&OsStr]) -> io::Result<String> {
        let windows = env::var_os("SystemRoot").map_or_else(|| "C:\\Windows".into(), PathBuf::from);
        let output = Command::new(windows.join("System32").join(program))
            .args(arguments)
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(io::Error::other(format!(
                "{program} ended with {}",
                output.status
            )))
        }
    }
}
