//! What private data looks like, whatever field it stands in.
//!
//! This is the second layer. The closed list of [`crate::schema`] refuses all that it does not know. This one looks at the
//! text alone, so that it still holds when somebody puts too much into that list, and it reads the README too.

/// Every kind of private data that a text seems to hold. It never says the text itself.
#[must_use]
pub fn find(text: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    let mut add = |what| {
        if !found.contains(&what) {
            found.push(what);
        }
    };
    let slashed = text.replace('\\', "/");
    if has_home(&slashed) {
        add("holds a path with a user's name");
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
            if is_real_uuid(piece) {
                add("holds an ID that we did not make up");
            }
            if piece.len() == 12 && piece.bytes().all(|byte| byte.is_ascii_digit()) {
                add("holds an account's number");
            }
        }
    }
    found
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
                rest.len() >= 6
                    && rest.bytes().any(|byte| byte.is_ascii_digit())
                    && !rest.contains('-')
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
            group.len() == length && group.bytes().all(|byte| byte.is_ascii_hexdigit())
        }) && five.first() != Some(&"00000000")
    })
}
