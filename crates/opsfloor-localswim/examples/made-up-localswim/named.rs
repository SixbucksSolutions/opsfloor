//! Says where a made-up localswim is, as the real one does, so that a program finds it by itself and never the real one.

use std::{ffi::OsString, path::Path};
#[cfg(windows)]
use std::{fmt::Write as _, fs};

use opsfloor_localswim::Credential;

/// As long as a real one, since on Windows any other length is refused.
pub(crate) const TOKEN: &str = "Made-up_token_0123456789_abcdefghijklmnopqr";

/// Writes localswim's two files into this folder, and gives the environment in which a program finds them.
#[cfg(windows)]
pub(crate) fn name(folder: &Path, credential: &Credential) -> Vec<(&'static str, OsString)> {
    use windows_dpapi::{Scope, encrypt_data};

    #[expect(
        clippy::little_endian_bytes,
        reason = "localswim protects its token in UTF-16LE"
    )]
    let token: Vec<_> = TOKEN.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let protected = encrypt_data(&token, Scope::User, None).unwrap();
    let hex = protected.iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    });
    let bot = serde_json::json!({
        "format": "localswim-credential", "format_version": 1, "role": "bot", "token_dpapi_hex": hex,
    });
    let receipt = serde_json::json!({ "base": credential.base(), "credential_directory": folder });
    let own = folder.join("localswim-v2");
    fs::create_dir_all(&own).unwrap();
    fs::write(folder.join("bot.json"), bot.to_string()).unwrap();
    fs::write(own.join("service.json"), receipt.to_string()).unwrap();
    vec![("LOCALAPPDATA", folder.into())]
}

/// Gives the environment in which a program finds it. Here it needs no folder.
#[cfg(not(windows))]
pub(crate) fn name(_folder: &Path, credential: &Credential) -> Vec<(&'static str, OsString)> {
    vec![
        ("LOCALSWIM_URL", credential.base().into()),
        ("LOCALSWIM_TOKEN", TOKEN.into()),
    ]
}
