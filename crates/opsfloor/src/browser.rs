//! Opens a file in the browser of the person who started the program.

use std::{io, path::Path, process::Stdio};

use tokio::process::Command;

/// Asks the system to open it, and does not wait for that.
pub(crate) fn open(file: &Path) -> io::Result<()> {
    opener()
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
}

/// A program of Windows by its full path, so that no other of its name is taken. It gets the file as one word, and no shell reads it.
#[cfg(windows)]
fn opener() -> Command {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let mut command = Command::new(Path::new(&windows).join("System32").join("rundll32.exe"));
    command.arg("url.dll,FileProtocolHandler");
    command
}

#[cfg(target_os = "macos")]
fn opener() -> Command {
    Command::new("/usr/bin/open")
}

#[cfg(not(any(windows, target_os = "macos")))]
fn opener() -> Command {
    Command::new("xdg-open")
}
