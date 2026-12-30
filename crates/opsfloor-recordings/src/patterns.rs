//! What private data looks like, whatever field it stands in.
//!
//! This is the second layer. The closed list of [`crate::schema`] refuses all that it does not know. This one looks at the
//! text alone, so that it still holds when somebody puts too much into that list, and it reads the README too.

use crate::schema::{NAMES, folder_of, is_made_up_id, project_folder};

/// Every kind of private data that a text seems to hold. It never says the text itself.
#[must_use]
pub fn find(text: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    let mut add = |what| {
        if !found.contains(&what) {
            found.push(what);
        }
    };
    let text = plain(text);
    let mut slashed = text.replace('\\', "/");
    while slashed.contains("//") {
        slashed = slashed.replace("//", "/");
    }
    if has_home(&slashed) {
        add("holds a path with a user's name");
    }
    if text.split(is_gap).any(is_share) {
        add("holds a computer's name");
    }
    if slashed.split(is_gap).any(is_foreign_path) {
        add("holds a path that we did not make up");
    }
    for word in text.split(|letter: char| !is_part(letter)) {
        let word = word.trim_matches(|letter: char| !letter.is_ascii_alphanumeric());
        if is_email(word) {
            add("holds an email address");
        }
        if word.split([':', '/', '@', '=']).any(is_ipv4) || is_ipv6_or_hardware(word) {
            add("holds an address");
        }
        for piece in word.split(['/', ':', '=', '@']) {
            if is_computer(piece) {
                add("holds a computer's name");
            }
            if is_token(piece) {
                add("holds a token");
            }
            if is_real_uuid(piece) || is_real_id(piece) {
                add("holds an ID that we did not make up");
            }
            if piece.len() == 12 && piece.bytes().all(|byte| byte.is_ascii_digit()) {
                add("holds an account's number");
            }
        }
    }
    found
}

/// The text without the ways to write a sign in an address: `%40` and the wide form both mean `@`.
fn plain(text: &str) -> String {
    [
        ("%40", "@"),
        ("\u{ff20}", "@"),
        ("%2F", "/"),
        ("%2f", "/"),
        ("%5C", "\\"),
        ("%5c", "\\"),
    ]
    .iter()
    .fold(text.to_owned(), |text, (written, meant)| {
        text.replace(written, meant)
    })
}

/// What cannot stand in a path that is written in a text.
fn is_gap(letter: char) -> bool {
    letter.is_whitespace() || "\"'`,;()<>[]{}|=".contains(letter)
}

/// A folder that another computer shares, such as `\\HOST\share`, also with each backslash doubled.
fn is_share(word: &str) -> bool {
    word.strip_prefix(r"\\")
        .and_then(|rest| rest.trim_start_matches('\\').split_once('\\'))
        .is_some_and(|(host, _)| host.starts_with(|first: char| first.is_ascii_alphanumeric()))
}

/// A path on a Windows drive, as it is or as the name of a project's folder, that is not one of ours.
fn is_foreign_path(word: &str) -> bool {
    let is_drive =
        |text: &str| text.len() == 1 && text.bytes().all(|byte| byte.is_ascii_alphabetic());
    let goes_on = |text: &str| text.starts_with(|first: char| first.is_ascii_alphanumeric());
    let parts: Vec<&str> = word.split(':').collect();
    let written = parts.windows(2).any(|pair| {
        let [before, after] = pair else { return false };
        let ours = NAMES.iter().any(|name| {
            after
                .strip_prefix("/work/")
                .and_then(|rest| rest.strip_prefix(name))
                .is_some_and(|rest| !goes_on(rest))
        });
        before.rsplit('/').next().is_some_and(is_drive)
            && after.strip_prefix('/').is_some_and(goes_on)
            && !ours
    });
    let named = word.split('/').any(|piece| {
        piece
            .split_once("--")
            .is_some_and(|(drive, rest)| is_drive(drive) && goes_on(rest))
            && !NAMES
                .iter()
                .any(|name| piece == project_folder(&folder_of(true, name)))
    });
    written || named
}

/// An ID of Anthropic's or of Claude Code's, which has letters where a made-up one has only digits.
fn is_real_id(piece: &str) -> bool {
    let has_both = |text: &str| {
        text.bytes().any(|byte| byte.is_ascii_digit())
            && text.bytes().any(|byte| byte.is_ascii_alphabetic())
    };
    let known = [
        "req_", "org_", "session_", "toolu_", "msg_", "user_", "cse_",
    ]
    .iter()
    .any(|start| {
        piece.strip_prefix(start).is_some_and(|rest| {
            rest.len() >= 12
                && rest.bytes().all(|byte| byte.is_ascii_alphanumeric())
                && has_both(rest)
        })
    });
    let subagent = piece.split(['-', '.', '_']).any(|run| {
        run.len() >= 16
            && run.bytes().all(|byte| byte.is_ascii_hexdigit())
            && has_both(run)
            && !is_made_up_id(run)
    });
    known || subagent
}

fn is_part(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || "._%+-@:/=".contains(letter)
}

fn has_home(slashed: &str) -> bool {
    let lower = slashed.to_ascii_lowercase();
    // The second row is the form in which Claude Code writes a path as the name of one folder
    [
        "/users/", "/home/", "/root/", ":-users-", "--users-", "-home-", "-users-",
    ]
    .iter()
    .any(|start| {
        lower.split(start).skip(1).any(|rest| {
            rest.starts_with(|next: char| {
                next.is_ascii_alphanumeric() || next == '_' || next == '.'
            })
        })
    })
}

fn is_email(word: &str) -> bool {
    word.split_once('@').is_some_and(|(user, host)| {
        !user.is_empty()
            && host.contains('.')
            && host.rsplit('.').next().is_some_and(|end| {
                end.len() >= 2 && end.bytes().all(|byte| byte.is_ascii_alphabetic())
            })
    })
}

fn is_ipv4(word: &str) -> bool {
    word.parse::<std::net::Ipv4Addr>().is_ok()
}

fn is_ipv6_or_hardware(word: &str) -> bool {
    let groups: Vec<&str> = word.split([':', '-']).collect();
    let hardware = groups.len() == 6
        && groups
            .iter()
            .all(|group| group.len() == 2 && group.bytes().all(|byte| byte.is_ascii_hexdigit()));
    hardware || (word.len() > 4 && word.parse::<std::net::Ipv6Addr>().is_ok())
}

fn is_computer(piece: &str) -> bool {
    let lower = piece.to_ascii_lowercase();
    let named = ["desktop-", "laptop-", "win-", "ec2amaz-"]
        .iter()
        .any(|start| {
            lower.strip_prefix(start).is_some_and(|rest| {
                // Windows itself gives seven or eight signs, which can all be letters
                let given = matches!(rest.len(), 7 | 8);
                (given || (rest.len() >= 6 && rest.bytes().any(|byte| byte.is_ascii_digit())))
                    && rest.bytes().all(|byte| byte.is_ascii_alphanumeric())
            })
        });
    let amazon = lower.strip_prefix("ip-").is_some_and(|rest| {
        rest.split(['-', '.'])
            .take(4)
            .filter(|part| part.parse::<u8>().is_ok())
            .count()
            == 4
    });
    let inside = [".local", ".internal", ".lan", ".amazonaws.com"]
        .iter()
        .any(|end| lower.len() > end.len() && lower.ends_with(end));
    named || amazon || inside
}

fn is_token(piece: &str) -> bool {
    let known = [
        "sk-ant-",
        "sk-proj-",
        "ghp_",
        "gho_",
        "ghs_",
        "ghu_",
        "github_pat_",
        "xoxb-",
        "xoxp-",
        "AKIA",
        "ASIA",
        "eyJ",
        "glpat-",
    ]
    .iter()
    .any(|start| {
        piece
            .strip_prefix(start)
            .is_some_and(|rest| rest.len() >= 12)
    });
    // A long run of letters and digits is a key or a hash. No made-up ID is one, since those have digits alone.
    let run = piece.split(['-', '.', '_']).any(|run| {
        run.len() >= 32
            && run.bytes().any(|byte| byte.is_ascii_digit())
            && run.bytes().any(|byte| byte.is_ascii_alphabetic())
    });
    known || run
}

fn is_real_uuid(piece: &str) -> bool {
    let groups: Vec<&str> = piece.split('-').collect();
    // A folder's or a file's name can stand in front, so look at every five groups in a row
    groups.windows(5).any(|five| {
        five.iter().zip([8, 4, 4, 4, 12]).all(|(group, length)| {
            // The last group can have the end of a file's name behind it
            let group = group.split('.').next().unwrap_or(group);
            // And the first can have a word in front, as in `local_`
            let group = group.rsplit('_').next().unwrap_or(group);
            group.len() == length && group.bytes().all(|byte| byte.is_ascii_hexdigit())
        }) && five.first() != Some(&"00000000")
    })
}
