//! What stands in localswim's two files. It works on bytes, so that it is tested on every system.
//!
//! localswim documents both in its `docs/windows-operations.md`, "The service receipt and credential files", read on 2026-12-30.
//! What is wrong is said in words of ours alone: the text of a JSON error can quote what is in the file.

use std::{
    fmt::{self, Formatter},
    path::{Path, PathBuf},
};

use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, Visitor};
use serde_json::Value;

use super::{LOOPBACK, is_base};

/// What is wrong with a file.
type Wrong = &'static str;

/// What we use of the receipt.
pub(super) struct Receipt {
    pub(super) base: String,
    /// The folder that holds the credential files.
    pub(super) folder: PathBuf,
}

/// Reads `service.json`. Members that we do not use are passed over, since localswim may add some.
pub(super) fn receipt(file: &[u8]) -> Result<Receipt, Wrong> {
    let members = members(file, &["base", "credential_directory"])?;
    let base = members.text("base", "Its base is no text")?;
    if !is_base(base, &[LOOPBACK]) {
        return Err("Its base is not http://127.0.0.1:PORT");
    }
    let folder = Path::new(members.text(
        "credential_directory",
        "Its credential_directory is no text",
    )?);
    if !folder.is_absolute() {
        return Err("Its credential_directory is no absolute path");
    }
    Ok(Receipt {
        base: base.to_owned(),
        folder: folder.to_owned(),
    })
}

/// Reads `bot.json`, and gives the token as Windows protected it.
pub(super) fn protected_token(file: &[u8]) -> Result<Vec<u8>, Wrong> {
    let members = members(
        file,
        &["format", "format_version", "role", "token_dpapi_hex"],
    )?;
    if members.has_others {
        return Err("It has a member that is not documented");
    }
    if members.text("format", "Its format is no text")? != "localswim-credential" {
        return Err("Its format is not localswim-credential");
    }
    // 1.0 and 1e0 are no whole numbers to serde_json, and so they are refused as they have to be.
    if members.value("format_version")?.as_u64() != Some(1) {
        return Err("Its format_version is not the whole number 1");
    }
    if members.text("role", "Its role is no text")? != "bot" {
        return Err("Its role is not bot");
    }
    let blob = bytes_of_hex(members.text("token_dpapi_hex", "Its token_dpapi_hex is no text")?)
        .ok_or("Its token_dpapi_hex is not lowercase hexadecimal")?;
    if !is_for_this_user(&blob) {
        return Err("Its token_dpapi_hex is nothing that Windows protected for one user");
    }
    Ok(blob)
}

/// Reads what Windows gave for the protected token: UTF-16LE, with nothing before or after the token.
pub(super) fn token(opened: &[u8]) -> Result<String, Wrong> {
    /// 32 bytes in base64url without padding.
    const LENGTH: usize = 43;
    String::from_utf16le(opened)
        .ok()
        .filter(|token| token.len() == LENGTH && token.bytes().all(is_base64url))
        .ok_or("What it protects is no token of localswim")
}

const fn is_base64url(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
}

/// The members of a JSON object that we know by name.
struct Members {
    /// In the file's order, with every double.
    known: Vec<(String, Value)>,
    /// Whether there are any that we do not know.
    has_others: bool,
}

impl Members {
    fn value(&self, name: &str) -> Result<&Value, Wrong> {
        let mut same = self
            .known
            .iter()
            .filter(|(found, _)| found.eq_ignore_ascii_case(name));
        let (found, value) = same.next().ok_or("A member is missing")?;
        if same.next().is_some() {
            return Err("It has a member twice");
        }
        if found != name {
            return Err("The name of a member has the wrong case");
        }
        Ok(value)
    }

    fn text(&self, name: &str, otherwise: Wrong) -> Result<&str, Wrong> {
        self.value(name)?.as_str().ok_or(otherwise)
    }
}

/// Reads the whole file as one JSON object. A byte order mark before it is passed over.
fn members(file: &[u8], names: &[&str]) -> Result<Members, Wrong> {
    const NO_OBJECT: Wrong = "It is no JSON object";
    let text = str::from_utf8(file).map_err(|_where| "It is not in UTF-8")?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut json = serde_json::Deserializer::from_str(text);
    let members = Names(names)
        .deserialize(&mut json)
        .map_err(|_quotes_it| NO_OBJECT)?;
    json.end().map_err(|_quotes_it| NO_OBJECT)?;
    Ok(members)
}

/// Reads [`Members`] with these names. A `serde_json::Value` would keep the last of two members with the same name and say nothing.
struct Names<'names>(&'names [&'names str]);

impl<'de> DeserializeSeed<'de> for Names<'_> {
    type Value = Members;

    fn deserialize<D>(self, json: D) -> Result<Members, D::Error>
    where
        D: Deserializer<'de>,
    {
        json.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for Names<'_> {
    type Value = Members;

    fn expecting(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("an object")
    }

    fn visit_map<A>(self, mut map: A) -> Result<Members, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut members = Members {
            known: Vec::new(),
            has_others: false,
        };
        while let Some(name) = map.next_key::<String>()? {
            if self.0.iter().any(|known| known.eq_ignore_ascii_case(&name)) {
                members.known.push((name, map.next_value()?));
            } else {
                members.has_others = true;
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(members)
    }
}

fn bytes_of_hex(hex: &str) -> Option<Vec<u8>> {
    let (pairs, rest) = hex.as_bytes().as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    pairs
        .iter()
        .map(|&[high, low]| Some((digit(high)? << 4) | digit(low)?))
        .collect()
}

const fn digit(letter: u8) -> Option<u8> {
    match letter {
        b'0'..=b'9' => Some(letter - b'0'),
        b'a'..=b'f' => Some(letter - b'a' + 10),
        _ => None,
    }
}

/// Whether it starts as what Windows protects for one user does. What is protected for the whole computer would be opened just as well.
fn is_for_this_user(blob: &[u8]) -> bool {
    /// Version 1, and the provider df9d8cd0-1501-11d1-8c7a-00c04fc297eb.
    const START: [u8; 20] = [
        1, 0, 0, 0, 0xd0, 0x8c, 0x9d, 0xdf, 0x01, 0x15, 0xd1, 0x11, 0x8c, 0x7a, 0x00, 0xc0, 0x4f,
        0xc2, 0x97, 0xeb,
    ];
    /// The version of the key that it was protected with, and the key's name.
    const KEY: usize = 4 + 16;
    /// No flag. The whole computer has one.
    const FLAGS: [u8; 4] = [0; 4];
    blob.strip_prefix(&START)
        .and_then(|rest| rest.get(KEY..))
        .is_some_and(|rest| rest.starts_with(&FLAGS))
}

/// Files as localswim documents them, for the tests here and in `files`.
#[cfg(test)]
pub(super) mod made_up {
    use std::fmt::Write as _;

    /// An absolute path on the system that the test runs on.
    pub(in crate::credential) const FOLDER: &str = if cfg!(windows) {
        r"C:\made up\private-folder"
    } else {
        "/made up/private-folder"
    };

    pub(in crate::credential) fn receipt(base: &str, folder: &str) -> String {
        serde_json::json!({
            "executable": "somewhere",
            "data_directory": "somewhere else",
            "base": base,
            "credential_directory": folder,
        })
        .to_string()
    }

    pub(in crate::credential) fn bot(blob: &[u8]) -> String {
        format!(
            r#"{{"format": "localswim-credential", "format_version": 1, "role": "bot", "token_dpapi_hex": "{}"}}"#,
            hex(blob)
        )
    }

    pub(in crate::credential) fn hex(bytes: &[u8]) -> String {
        bytes.iter().fold(String::new(), |mut text, byte| {
            write!(text, "{byte:02x}").unwrap();
            text
        })
    }

    /// The header of what Windows protects for one user, and then something that it never protected.
    pub(in crate::credential) fn blob(rest: &[u8]) -> Vec<u8> {
        let mut blob = vec![
            1, 0, 0, 0, 0xd0, 0x8c, 0x9d, 0xdf, 0x01, 0x15, 0xd1, 0x11, 0x8c, 0x7a, 0x00, 0xc0,
            0x4f, 0xc2, 0x97, 0xeb,
        ];
        blob.extend([1, 0, 0, 0]);
        blob.extend([0x5a; 16]);
        blob.extend([0; 4]);
        blob.extend(rest);
        blob
    }

    #[expect(
        clippy::little_endian_bytes,
        reason = "localswim protects its token in UTF-16LE"
    )]
    pub(in crate::credential) fn utf16(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::made_up::{BASE, TOKEN, shows},
        made_up::{FOLDER, blob, bot, hex, utf16},
        *,
    };

    /// The error of what has to be refused, without showing what was read when it was not.
    fn refused<T>(result: Result<T, Wrong>) -> Wrong {
        result.err().expect("It was not refused")
    }

    fn a_receipt() -> String {
        made_up::receipt(BASE, FOLDER)
    }

    #[test]
    fn a_receipt_says_where_localswim_is() {
        for file in [a_receipt(), format!("\u{feff}\r\n {}\r\n", a_receipt())] {
            let receipt = receipt(file.as_bytes()).unwrap();
            assert_eq!(receipt.base, BASE);
            assert_eq!(receipt.folder, Path::new(FOLDER));
        }
    }

    #[test]
    fn what_a_receipt_has_besides_is_passed_over() {
        for more in [
            r#""new": 1"#,
            r#""new": {"base": 1, "base": 2}"#,
            r#""new": 1e999"#,
            r#""new": 1, "NEW": 2, "new": 3"#,
            r#""executable": null"#,
        ] {
            let file = a_receipt().replacen('{', &format!("{{{more},"), 1);
            assert!(receipt(file.as_bytes()).is_ok(), "{more}");
        }
    }

    #[test]
    fn a_receipt_that_is_not_as_documented_is_refused() {
        let folder = serde_json::to_string(FOLDER).unwrap();
        let with = |members: &str| format!("{{{members}}}");
        for (file, expected) in [
            (String::new(), "no JSON object"),
            ("[]".to_owned(), "no JSON object"),
            ("null".to_owned(), "no JSON object"),
            (format!("{} {{}}", a_receipt()), "no JSON object"),
            (a_receipt().replace('}', ""), "no JSON object"),
            (format!("\u{feff}\u{feff}{}", a_receipt()), "no JSON object"),
            ("{}".to_owned(), "missing"),
            (with(&format!(r#""base": "{BASE}""#)), "missing"),
            (
                with(&format!(r#""credential_directory": {folder}"#)),
                "missing",
            ),
            (
                a_receipt().replacen('{', &format!(r#"{{"base": "{BASE}","#), 1),
                "twice",
            ),
            (a_receipt().replacen('{', r#"{"b\u0061se": 1,"#, 1), "twice"),
            (a_receipt().replacen('{', r#"{"Base": 1,"#, 1), "twice"),
            (
                a_receipt().replacen('{', r#"{"Credential_Directory": 1,"#, 1),
                "twice",
            ),
            (a_receipt().replace("\"base\"", "\"BASE\""), "wrong case"),
            (
                a_receipt().replace(&format!("\"{BASE}\""), "18811"),
                "base is no text",
            ),
            (
                a_receipt().replace(&folder, "null"),
                "credential_directory is no text",
            ),
        ] {
            let wrong = refused(receipt(file.as_bytes()));
            assert!(wrong.contains(expected), "Not {expected}: {wrong}");
        }
        assert_eq!(refused(receipt(b"{\"a\": \"\xff\"}")), "It is not in UTF-8");
    }

    #[test]
    fn a_receipt_names_this_computer_by_its_number_alone() {
        for base in [
            "http://localhost:8811",
            "http://127.0.0.1:8811/",
            "http://127.0.0.1:08811",
            "http://example.com:8811",
        ] {
            let wrong = refused(receipt(made_up::receipt(base, FOLDER).as_bytes()));
            assert_eq!(wrong, "Its base is not http://127.0.0.1:PORT", "{base}");
        }
    }

    #[test]
    fn a_folder_that_depends_on_where_this_program_runs_is_refused() {
        let elsewhere: &[&str] = if cfg!(windows) {
            &[r"\made up", "C:made up", "/made up"]
        } else {
            &[r"C:\made up"]
        };
        for folder in ["", "made up", "../made up"].iter().chain(elsewhere) {
            let wrong = refused(receipt(made_up::receipt(BASE, folder).as_bytes()));
            assert_eq!(
                wrong, "Its credential_directory is no absolute path",
                "{folder}"
            );
        }
    }

    #[test]
    fn a_credential_file_gives_the_protected_token() {
        let blob = blob(b"\x00\x7f\x80\xff");
        let file = bot(&blob);
        for file in [
            file.clone(),
            format!("\u{feff}{file}"),
            file.replace(", ", ",\r\n    "),
        ] {
            assert_eq!(protected_token(file.as_bytes()).unwrap(), blob);
        }
    }

    #[test]
    fn a_credential_file_that_is_not_as_documented_is_refused() {
        let file = bot(&blob(&[0xab; 100]));
        let changed = |from: &str, to: &str| {
            assert!(file.contains(from), "{from}");
            file.replacen(from, to, 1)
        };
        let version = |to: &str| {
            changed(
                "\"format_version\": 1",
                &format!("\"format_version\": {to}"),
            )
        };
        for (file, expected) in [
            (changed("}", ""), "no JSON object"),
            (changed("}", "}{}"), "no JSON object"),
            (format!("[{file}]"), "no JSON object"),
            (changed("{", r#"{"new": 1, "#), "not documented"),
            (changed("{", r#"{"": 1, "#), "not documented"),
            (changed("{", r#"{"role": "bot", "#), "twice"),
            (changed("{", r#"{"Role": "bot", "#), "twice"),
            (changed("{", r#"{"TOKEN_DPAPI_HEX": "", "#), "twice"),
            (changed("\"role\"", "\"Role\""), "wrong case"),
            (changed("\"role\": \"bot\", ", ""), "missing"),
            (changed("\"format_version\": 1, ", ""), "missing"),
            (
                changed("localswim-credential", "Localswim-credential"),
                "format is not",
            ),
            (
                changed("localswim-credential", "localswim-credential "),
                "format is not",
            ),
            (
                changed("\"localswim-credential\"", "1"),
                "format is no text",
            ),
            (version("1.0"), "whole number"),
            (version("1e0"), "whole number"),
            (version("10e-1"), "whole number"),
            (version("\"1\""), "whole number"),
            (version("true"), "whole number"),
            (version("2"), "whole number"),
            (version("0"), "whole number"),
            (version("-1"), "whole number"),
            (changed("\"bot\"", "\"human\""), "role is not"),
            (changed("\"bot\"", "\"Bot\""), "role is not"),
            (changed("\"bot\"", "null"), "role is no text"),
            (changed("abab", "ABAB"), "lowercase"),
            (changed("abab", "aba"), "lowercase"),
            (changed("abab", "ab b"), "lowercase"),
            (changed("abab", "abxb"), "lowercase"),
            (changed("abab", "ab\u{e4}"), "lowercase"),
        ] {
            let wrong = refused(protected_token(file.as_bytes()));
            assert!(wrong.contains(expected), "Not {expected}: {wrong}");
        }
        let utf16 = utf16(&file);
        assert_eq!(refused(protected_token(&utf16)), "It is no JSON object");
    }

    #[test]
    fn what_windows_did_not_protect_for_one_user_is_refused() {
        let right = blob(&[]);
        assert!(is_for_this_user(&right));
        for length in 0..right.len() {
            assert!(!is_for_this_user(&right[..length]), "{length}");
        }
        // The version, the provider's first and last byte, and the flag for the whole computer.
        for (place, value) in [(0, 2), (4, 0xd1), (19, 0xec), (40, 4)] {
            let mut wrong = right.clone();
            wrong[place] = value;
            let wrong = refused(protected_token(bot(&wrong).as_bytes()));
            assert!(wrong.contains("protected for one user"), "{place}: {wrong}");
        }
    }

    #[test]
    fn only_a_token_of_localswim_is_taken_from_what_was_protected() {
        assert_eq!(token(&utf16(TOKEN)).unwrap(), TOKEN);
        let short = TOKEN.strip_prefix('M').unwrap();
        for text in [
            String::new(),
            short.to_owned(),
            format!("{TOKEN}a"),
            format!("{TOKEN}\0"),
            format!("\u{feff}{TOKEN}"),
            format!("\u{feff}{short}"),
            format!("{short}\0"),
            format!("{short}="),
            format!("{short}+"),
            format!("{short}\n"),
            format!("{short}\u{e4}"),
            format!("{short}\u{161}"),
        ] {
            let wrong = refused(token(&utf16(&text)));
            assert!(!shows(wrong, TOKEN));
        }
        let mut odd = utf16(TOKEN);
        odd.push(0);
        let big_endian: Vec<u8> = TOKEN.bytes().flat_map(|byte| [0, byte]).collect();
        let lone_surrogate = [utf16(short), vec![0x00, 0xd8]].concat();
        for opened in [
            odd.as_slice(),
            &big_endian,
            &lone_surrogate,
            TOKEN.as_bytes(),
            TOKEN.repeat(2).as_bytes(),
        ] {
            refused(token(opened));
        }
    }

    #[test]
    fn hexadecimal_is_read_as_it_is_written() {
        let every: Vec<u8> = (0..=u8::MAX).collect();
        assert_eq!(bytes_of_hex(&hex(&every)).unwrap(), every);
    }
}
