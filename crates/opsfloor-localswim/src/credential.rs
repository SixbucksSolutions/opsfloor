//! Where localswim is, and the token that it lets this program in with.
//!
//! On Windows, localswim says both in two files, which `files` reads. Elsewhere they come from the environment.
//! RFC 2119 keywords; the capitals are load-bearing.

#[cfg(any(windows, test))]
mod files;
#[cfg(any(windows, test))]
mod format;

use std::{
    env::{self, VarError},
    fmt::{self, Debug, Formatter},
    io,
};
#[cfg(windows)]
use std::{fs, path::Path};

const URL: &str = "LOCALSWIM_URL";
const TOKEN: &str = "LOCALSWIM_TOKEN";
/// The numbers alone, since localswim listens on this computer and nowhere else.
const LOOPBACK: &str = "127.0.0.1";

/// Where localswim is, and what lets this program in. It has no `Display`, and its `Debug` does not show the token.
pub struct Credential {
    base: String,
    token: String,
}

impl Credential {
    /// Checks both, so that the token goes to this computer alone, and no line break gets into a header.
    ///
    /// # Errors
    ///
    /// The address is not `http://127.0.0.1:PORT` or `http://localhost:PORT`, or the token is nothing that a Bearer header can hold.
    pub fn new(base: &str, token: &str) -> Result<Self, NoCredential> {
        if !is_base(base, &[LOOPBACK, "localhost"]) {
            return Err(NoCredential::Address);
        }
        if token.is_empty() || !token.bytes().all(is_for_bearer) {
            return Err(NoCredential::Token);
        }
        Ok(Self {
            base: base.to_owned(),
            token: token.to_owned(),
        })
    }

    /// From the environment variables `LOCALSWIM_URL` and `LOCALSWIM_TOKEN`.
    ///
    /// # Errors
    ///
    /// One of them is not set, or [`Self::new`] refuses it.
    pub fn from_environment() -> Result<Self, NoCredential> {
        Self::from_variables(env::var)
    }

    /// From localswim's receipt, a file `service.json`, and from `bot.json` in the folder that the receipt names. Both are read afresh.
    ///
    /// # Errors
    ///
    /// One of the files cannot be read or is not as localswim documents it, or Windows does not open the token for this user.
    #[cfg(windows)]
    pub fn from_receipt(receipt: &Path) -> Result<Self, NoCredential> {
        files::credential(receipt, |path| fs::read(path), files::unprotect)
    }

    /// What this computer has: the receipt of the localswim that this Windows user runs.
    ///
    /// # Errors
    ///
    /// Windows does not say where the user's own data is, or [`Self::from_receipt`] fails.
    #[cfg(windows)]
    pub fn of_this_computer() -> Result<Self, NoCredential> {
        const LOCAL: &str = "LOCALAPPDATA";
        let wrong = |wrong| NoCredential::Variable {
            variable: LOCAL,
            wrong,
        };
        let local = env::var_os(LOCAL).ok_or_else(|| wrong("is not set"))?;
        let local = Path::new(&local);
        if !local.is_absolute() {
            return Err(wrong("is no absolute path"));
        }
        Self::from_receipt(&local.join("localswim-v2").join("service.json"))
    }

    /// What this computer has: the environment.
    ///
    /// # Errors
    ///
    /// Those of [`Self::from_environment`].
    #[cfg(not(windows))]
    pub fn of_this_computer() -> Result<Self, NoCredential> {
        Self::from_environment()
    }

    /// Without a slash at the end.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "What asks localswim is built beside this")
    )]
    pub(crate) fn base(&self) -> &str {
        &self.base
    }

    /// The only way to it. It is for the header of a request, and MUST NOT go anywhere else.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "What asks localswim is built beside this")
    )]
    pub(crate) fn token(&self) -> &str {
        &self.token
    }

    fn from_variables(
        read: impl Fn(&'static str) -> Result<String, VarError>,
    ) -> Result<Self, NoCredential> {
        let wrong = |variable, wrong| NoCredential::Variable { variable, wrong };
        // The error of one that is no text holds what is in it, so it is dropped.
        let read = |variable| {
            read(variable).map_err(|why| match why {
                VarError::NotPresent => wrong(variable, "is not set"),
                VarError::NotUnicode(_) => wrong(variable, "is no text"),
            })
        };
        Self::new(&read(URL)?, &read(TOKEN)?).map_err(|why| match why {
            NoCredential::Address => wrong(
                URL,
                "is not http://127.0.0.1:PORT or http://localhost:PORT, with nothing after it",
            ),
            NoCredential::Token => {
                wrong(TOKEN, "is empty, or has a character that no token can have")
            }
            other => other,
        })
    }
}

impl Debug for Credential {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Credential")
            .field("base", &self.base)
            .field("token", &format_args!("(not shown)"))
            .finish()
    }
}

/// Why there is none now.
///
/// It can go into a log as it is: it holds words of ours and numbers of the system, and so no token, nothing out of a file and no path.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum NoCredential {
    /// The address that [`Credential::new`] got.
    #[error(
        "The address of localswim is not http://127.0.0.1:PORT or http://localhost:PORT, with nothing after it"
    )]
    Address,
    /// The token that [`Credential::new`] got.
    #[error("The token for localswim is empty, or has a character that no token can have")]
    Token,
    /// An environment variable is not set, or not right.
    #[error("The environment variable {variable} {wrong}")]
    Variable {
        /// Its name.
        variable: &'static str,
        /// What is wrong with it.
        wrong: &'static str,
    },
    /// The system does not let this program read a file of localswim, or the file is not there.
    #[error("localswim's {file} cannot be read: {}", said(*code))]
    Unreadable {
        /// Its name, without its folder.
        file: &'static str,
        /// The system's number for what is wrong.
        code: Option<i32>,
    },
    /// A file is not as localswim documents it.
    #[error("localswim's {file} is not as it is documented: {wrong}")]
    Content {
        /// Its name, without its folder.
        file: &'static str,
        /// What is wrong with it.
        wrong: &'static str,
    },
    /// Windows does not open the token. Another user or another computer protected it, or it was changed.
    #[error("Windows does not open the token in localswim's bot.json: {}", said(*code))]
    Protected {
        /// Windows' number for what is wrong.
        code: Option<i32>,
    },
}

/// The system's own words for its number. They name no file.
fn said(code: Option<i32>) -> String {
    code.map_or_else(
        || "The system gave no reason".to_owned(),
        |code| io::Error::from_raw_os_error(code).to_string(),
    )
}

/// Whether it is `http://HOST:PORT`, with one of these hosts and nothing after it.
fn is_base(base: &str, hosts: &[&str]) -> bool {
    base.strip_prefix("http://")
        .and_then(|rest| rest.split_once(':'))
        .is_some_and(|(host, port)| hosts.contains(&host) && is_port(port))
}

/// 1 to 65535 in decimal. The digits are looked at too, since a `+` before them would be read as well.
fn is_port(port: &str) -> bool {
    !port.starts_with('0')
        && port.bytes().all(|byte| byte.is_ascii_digit())
        && port.parse::<u16>().is_ok()
}

/// The characters of RFC 6750, section 2.1. The order that it asks for does not matter here.
const fn is_for_bearer(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'+' | b'/' | b'=')
}

/// What the tests of this module and of those below share. Every secret here is made up.
#[cfg(test)]
mod made_up {
    use std::error::Error;

    pub(super) const BASE: &str = "http://127.0.0.1:18811";
    /// 43 characters, as localswim's own.
    pub(super) const TOKEN: &str = "Made-up_token_0123456789_abcdefghijklmnopqr";

    /// All that a log could show of an error: both of its forms, and those of each error below it.
    pub(super) fn all_text(error: &dyn Error) -> String {
        let mut texts = vec![format!("{error} {error:?} {error:#?}")];
        let mut below = error.source();
        while let Some(error) = below {
            texts.push(format!("{error} {error:?}"));
            below = error.source();
        }
        texts.join(" ")
    }

    /// Whether a part of the secret is in the text that is long enough to be no accident, in any case of its letters.
    pub(super) fn shows(text: &str, secret: &str) -> bool {
        const PART: usize = 8;
        let text = text.to_lowercase();
        let secret = secret.to_lowercase();
        assert!(secret.is_ascii() && secret.len() >= PART);
        secret
            .as_bytes()
            .windows(PART)
            .any(|part| text.contains(str::from_utf8(part).unwrap()))
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, ffi::OsString};

    use super::{
        made_up::{BASE, TOKEN as MADE_UP, all_text, shows},
        *,
    };

    fn from(variables: &[(&'static str, &str)]) -> Result<Credential, NoCredential> {
        let variables: HashMap<_, _> = variables.iter().copied().collect();
        Credential::from_variables(|name| {
            variables
                .get(name)
                .map(|&value| value.to_owned())
                .ok_or(VarError::NotPresent)
        })
    }

    #[test]
    fn it_holds_what_it_was_given() {
        for base in [
            BASE,
            "http://localhost:1",
            "http://localhost:65535",
            "http://127.0.0.1:8811",
        ] {
            for token in [MADE_UP, "a", "aZ09-._~+/="] {
                let credential = Credential::new(base, token).unwrap();
                assert_eq!((credential.base(), credential.token()), (base, token));
            }
        }
    }

    #[test]
    fn an_address_that_is_not_exactly_right_is_refused() {
        for base in [
            "",
            "http://",
            "http://127.0.0.1",
            "http://127.0.0.1:",
            "http://127.0.0.1:0",
            "http://127.0.0.1:08811",
            "http://127.0.0.1:65536",
            "http://127.0.0.1:99999999999999999999",
            "http://127.0.0.1:+8811",
            "http://127.0.0.1:-1",
            "http://127.0.0.1:88 11",
            "http://127.0.0.1:8811/",
            "http://127.0.0.1:8811/v1",
            "http://127.0.0.1:8811?a",
            "http://127.0.0.1:8811#a",
            "http://127.0.0.1:8811\n",
            " http://127.0.0.1:8811",
            "http://127.0.0.1:\u{668}\u{668}\u{661}\u{661}",
            "https://127.0.0.1:8811",
            "HTTP://127.0.0.1:8811",
            "http://LOCALHOST:8811",
            "http://localhost.:8811",
            "http://127.0.0.2:8811",
            "http://127.1:8811",
            "http://[::1]:8811",
            "http://example.com:8811",
            "http://127.0.0.1:8811@example.com:80",
            "http://somebody@127.0.0.1:8811",
        ] {
            let refused = Credential::new(base, MADE_UP).unwrap_err();
            assert_eq!(refused, NoCredential::Address, "{base}");
        }
    }

    #[test]
    fn a_token_that_no_header_can_hold_is_refused() {
        for wrong in [
            "",
            " ",
            "a b",
            "a\n",
            "a\r\nHost: b",
            "a\0",
            "a\"",
            "a,b",
            "a:b",
            "\u{e4}",
            "\u{feff}a",
        ] {
            let refused = Credential::new(BASE, wrong).unwrap_err();
            assert_eq!(refused, NoCredential::Token, "{wrong:?}");
        }
    }

    #[test]
    fn the_environment_gives_both() {
        let credential = from(&[(URL, BASE), (TOKEN, MADE_UP)]).unwrap();
        assert_eq!((credential.base(), credential.token()), (BASE, MADE_UP));
    }

    #[test]
    fn an_error_names_the_variable_and_shows_nothing_of_it() {
        let secret_in_address = format!("http://{MADE_UP}@127.0.0.1:18811");
        let secret_with_a_break = format!("{MADE_UP}\n");
        for (variables, expected) in [
            (vec![], "LOCALSWIM_URL is not set"),
            (vec![(TOKEN, MADE_UP)], "LOCALSWIM_URL is not set"),
            (vec![(URL, BASE)], "LOCALSWIM_TOKEN is not set"),
            (
                vec![(URL, secret_in_address.as_str()), (TOKEN, MADE_UP)],
                "LOCALSWIM_URL is not http",
            ),
            (vec![(URL, BASE), (TOKEN, "")], "LOCALSWIM_TOKEN is empty"),
            (
                vec![(URL, BASE), (TOKEN, secret_with_a_break.as_str())],
                "LOCALSWIM_TOKEN is empty, or has",
            ),
        ] {
            let text = all_text(&from(&variables).unwrap_err());
            assert!(text.contains(expected), "Not {expected}: {text}");
            assert!(!shows(&text, MADE_UP), "{expected}");
        }
    }

    #[test]
    fn a_variable_that_is_no_text_is_not_shown() {
        let refused =
            Credential::from_variables(|_| Err(VarError::NotUnicode(OsString::from(MADE_UP))))
                .unwrap_err();
        let text = all_text(&refused);
        assert!(text.contains("LOCALSWIM_URL is no text"), "{text}");
        assert!(!shows(&text, MADE_UP));
    }

    #[test]
    fn debug_shows_the_address_and_not_the_token() {
        let credential = Credential::new(BASE, MADE_UP).unwrap();
        for text in [format!("{credential:?}"), format!("{credential:#?}")] {
            assert!(text.contains(BASE), "{text}");
            assert!(!shows(&text, MADE_UP));
        }
    }

    /// The checks above rest on `shows` and `all_text`. Here they meet errors that do show something.
    #[test]
    fn a_secret_in_an_error_is_found() {
        #[derive(Debug, thiserror::Error)]
        #[error("Above")]
        struct Above(#[source] VarError);

        let below = Above(VarError::NotUnicode(OsString::from(MADE_UP)));
        assert!(shows(&all_text(&below), MADE_UP));
        assert!(shows(&all_text(&io::Error::other(MADE_UP)), MADE_UP));
        assert!(shows("Only 0123456789", MADE_UP));
        assert!(shows(&MADE_UP.to_uppercase(), MADE_UP));
        assert!(!shows("Nothing of it", MADE_UP));
    }
}
