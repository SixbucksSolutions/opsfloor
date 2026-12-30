//! Reads one comment, by `docs/signing-a-card.md`, "Reading one comment".

/// What an agent's comment says about who works on the card, or who needs a person. Every other comment is none.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Mark {
    /// It calls. `what` is `None` when it has no words, and `signed` when its signature is missing or broken.
    Call {
        what: Option<String>,
        signed: Option<String>,
    },
    /// It has a signature and no call. `None` when the signature is broken.
    Work(Option<String>),
}

/// The last line of a comment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Signed<'text> {
    By(&'text str),
    Broken,
    Not,
}

/// The beginning of each known link, before the ID.
const LINKS: [&str; 2] = ["claude://claude.ai/epitaxy/", "codex://threads/"];

impl Mark {
    /// Reads the comment of an agent. What a person wrote MUST NOT get here.
    pub(crate) fn of(text: &str) -> Option<Self> {
        let (call, signed) = read(text);
        match (call, signed) {
            (Some(what), signed) => Some(Self::Call {
                what: (!what.is_empty()).then(|| what.to_owned()),
                signed: match signed {
                    Signed::By(link) => Some(link.to_owned()),
                    Signed::Broken | Signed::Not => None,
                },
            }),
            (None, Signed::By(link)) => Some(Self::Work(Some(link.to_owned()))),
            (None, Signed::Broken) => Some(Self::Work(None)),
            (None, Signed::Not) => None,
        }
    }
}

/// The words of the call, if it is one, and the signature.
fn read(text: &str) -> (Option<&str>, Signed<'_>) {
    let mut lines = text
        .split('\n')
        .map(|line| line.trim_end_matches([' ', '\t', '\r']))
        .filter(|line| !line.is_empty());
    let Some(first) = lines.next() else {
        return (None, Signed::Not);
    };
    let last = lines.next_back().unwrap_or(first);
    let call = first
        .strip_prefix("Needs Terry:")
        .map(|what| what.trim_matches([' ', '\t']));
    (call, signature(last))
}

fn signature(line: &str) -> Signed<'_> {
    if let Some(link) = line.strip_prefix("Signed: ")
        && is_known(link)
    {
        Signed::By(link)
    } else if is_meant_as_signature(line) {
        Signed::Broken
    } else {
        Signed::Not
    }
}

fn is_known(link: &str) -> bool {
    LINKS
        .iter()
        .find_map(|start| link.strip_prefix(start))
        .is_some_and(|id| {
            !id.is_empty()
                // The name of the variable, and not what is in it.
                && !id.starts_with("CLAUDE_CODE_")
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        })
}

/// Whether it begins with `signed` and a colon, however it is decorated.
fn is_meant_as_signature(line: &str) -> bool {
    const WORD: &str = "signed";
    let line = line.trim_start_matches([' ', '\t', '*', '_', '`', '#', '-']);
    line.split_at_checked(WORD.len())
        .is_some_and(|(word, rest)| {
            word.eq_ignore_ascii_case(WORD)
                && rest
                    .trim_start_matches([' ', '\t', '*', '_', '`'])
                    .starts_with(':')
        })
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;
    use crate::tests::cases;

    #[derive(Deserialize)]
    struct Case {
        case: String,
        text: String,
        needs: Option<String>,
        signature: Option<String>,
    }

    #[test]
    fn each_comment_of_the_document_is_read_as_it_says() {
        let cases: Vec<Case> = cases("### One comment");
        assert_eq!(cases.len(), 35);
        for Case {
            case,
            text,
            needs,
            signature,
        } in cases
        {
            let (call, signed) = read(&text);
            assert_eq!(call, needs.as_deref(), "{case}");
            let expected = match signature.as_deref() {
                Some("broken") => Signed::Broken,
                Some(link) => Signed::By(link),
                None => Signed::Not,
            };
            assert_eq!(signed, expected, "{case}");
        }
    }

    #[test]
    fn letters_that_take_more_than_one_byte_are_no_trouble() {
        for text in [
            "Za\u{17c}\u{f3}\u{142}\u{107}",
            "\u{20ac}\u{20ac}",
            "signe\u{e9}: x",
            "Needs Terry: W\u{e4}hle einen Namen.",
        ] {
            let (_, signed) = read(text);
            assert_eq!(signed, Signed::Not, "{text}");
        }
    }
}
