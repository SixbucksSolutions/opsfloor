//! The secret itself, which nothing prints by accident.

use std::fmt::{self, Debug, Formatter, Write as _};

use subtle::ConstantTimeEq as _;

/// How many random bytes it has. Nobody guesses 256 bits.
pub(crate) const BYTES: usize = 32;

/// 32 random bytes, as 64 hexadecimal digits. It has no `Display`, and its `Debug` does not show it.
pub(crate) struct Secret(String);

impl Secret {
    pub(crate) fn from_bytes(bytes: [u8; BYTES]) -> Self {
        let mut text = String::with_capacity(BYTES * 2);
        for byte in bytes {
            // Writing to a String cannot fail.
            let _never_fails = write!(text, "{byte:02x}");
        }
        Self(text)
    }

    /// What was kept in a file. Nothing, when that is no secret of ours.
    pub(crate) fn from_text(text: &str) -> Option<Self> {
        let ours = text.len() == BYTES * 2
            && text
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        ours.then(|| Self(text.to_owned()))
    }

    /// Takes the same time for every wrong secret of the right length. The length is no secret.
    pub(crate) fn is(&self, other: &[u8]) -> bool {
        self.0.as_bytes().ct_eq(other).into()
    }

    /// Only for the cookie, the door's file and the secret's own file.
    pub(crate) fn reveal(&self) -> &str {
        &self.0
    }
}

impl Debug for Secret {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(not shown)")
    }
}

#[cfg(test)]
mod tests {
    use super::{BYTES, Secret};

    #[test]
    fn it_is_the_same_after_it_was_kept_in_a_file() {
        let secret = Secret::from_bytes([0xa7; BYTES]);
        let kept = Secret::from_text(secret.reveal()).unwrap();
        assert!(secret.is(kept.reveal().as_bytes()));
    }

    #[test]
    fn only_the_whole_secret_is_right() {
        let secret = Secret::from_bytes([0xa7; BYTES]);
        let right = secret.reveal();
        let (_, short) = right.split_at(1);
        for wrong in [
            "",
            short,
            &format!("{right}a"),
            &format!("{short}b"),
            &right.to_uppercase(),
        ] {
            assert!(!secret.is(wrong.as_bytes()));
        }
    }

    #[test]
    fn a_damaged_file_gives_no_secret() {
        for damaged in ["", "a7", &"g7".repeat(BYTES), &"A7".repeat(BYTES)] {
            assert!(Secret::from_text(damaged).is_none());
        }
    }

    #[test]
    fn nothing_prints_it() {
        let secret = Secret::from_bytes([0xa7; BYTES]);
        assert_eq!(format!("{secret:?}"), "Secret(not shown)");
    }
}
