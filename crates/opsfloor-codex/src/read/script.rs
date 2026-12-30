//! Whether a script asks a person for something by calling a tool that does.
//!
//! RFC 2119 keywords; the capitals are load-bearing. For newer models Codex offers its tools inside a script in JavaScript, and the line has the text of
//! that script alone. So the call has to be found in the text. A script that only mentions the tool, in a text, a comment or a pattern, MUST NOT
//! count: models look for the tool by its name before they use it (seen on 2026-12-30). So this goes through the script piece by piece, as a reader of
//! JavaScript does, and knows no more of the language than that takes.
//!
//! What it cannot tell: whether that place of the script is ever reached, and when. And it does not find a call that goes through another name for the
//! tool or for `tools`.

use std::{iter::Peekable, str::CharIndices};

/// What Codex calls the tool for more access inside a script (tried on 2026-12-30 with 0.180.0).
pub(super) const ACCESS: &str = "permissions__request_permissions";

/// And the one for a question, which it offers in Plan mode (tried on the same day).
pub(super) const QUESTION: &str = "message_user__request_user_input";

/// The words after which a `/` begins a pattern, and does not divide.
const BEFORE_A_PATTERN: [&str; 14] = [
    "await",
    "case",
    "delete",
    "do",
    "else",
    "in",
    "instanceof",
    "new",
    "of",
    "return",
    "throw",
    "typeof",
    "void",
    "yield",
];

/// A piece of a script. Comments and the room between the pieces are none.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Piece<'a> {
    /// A name, a word of the language, or a number.
    Word(&'a str),
    /// A text, without its quotes and as it is written.
    Text(&'a str),
    /// A pattern, or a text with code in it.
    Other,
    Sign(char),
}

/// Whether this script calls that tool.
pub(super) fn calls(script: &str, tool: &str) -> bool {
    use Piece::{Sign, Text, Word};
    // Nearly no script has it, and some are long
    if !script.contains(tool) {
        return false;
    }
    // `?.` can stand wherever `.` does, and in front of the brackets too
    let pieces: Vec<Piece<'_>> = Pieces::of(script)
        .filter(|piece| *piece != Sign('?'))
        .collect();
    (0..pieces.len()).any(|from| {
        let Some([Word("tools"), rest @ ..]) = pieces.get(from..) else {
            return false;
        };
        let ([Word(name), rest @ ..] | [Sign('['), Text(name), Sign(']'), rest @ ..]) =
            past_a_dot(rest)
        else {
            return false;
        };
        *name == tool && past_a_dot(rest).first() == Some(&Sign('('))
    })
}

fn past_a_dot<'a, 'b>(pieces: &'b [Piece<'a>]) -> &'b [Piece<'a>] {
    pieces.strip_prefix(&[Piece::Sign('.')]).unwrap_or(pieces)
}

/// Goes through a script.
struct Pieces<'a> {
    script: &'a str,
    rest: Peekable<CharIndices<'a>>,
    /// For each text with code in it that is open, how many `{` are open in that code.
    texts: Vec<usize>,
    /// Whether a `/` would begin a pattern here.
    pattern_may_begin: bool,
}

impl<'a> Pieces<'a> {
    fn of(script: &'a str) -> Self {
        Self {
            script,
            rest: script.char_indices().peekable(),
            texts: Vec::new(),
            pattern_may_begin: true,
        }
    }

    /// The place of the next character.
    fn place(&mut self) -> usize {
        self.rest.peek().map_or(self.script.len(), |(at, _)| *at)
    }

    fn pass_while(&mut self, is_part: impl Fn(char) -> bool) {
        while self.rest.next_if(|(_, sign)| is_part(*sign)).is_some() {}
    }

    /// The end of a text in these quotes. One that is not closed goes to the end of its line.
    fn text(&mut self, quote: char) -> Piece<'a> {
        let from = self.place();
        loop {
            let to = self.place();
            match self.rest.next() {
                Some((_, '\\')) => {
                    self.rest.next();
                }
                Some((_, sign)) if sign != quote && sign != '\n' => {}
                _ => return Piece::Text(self.script.get(from..to).unwrap_or_default()),
            }
        }
    }

    /// The part of a text in backticks that comes next, up to its end or to the code in it.
    fn long_text(&mut self, is_whole: bool) -> Piece<'a> {
        let from = self.place();
        loop {
            let to = self.place();
            match self.rest.next() {
                Some((_, '\\')) => {
                    self.rest.next();
                }
                Some((_, '$')) if self.rest.next_if(|(_, sign)| *sign == '{').is_some() => {
                    self.texts.push(0);
                    self.pattern_may_begin = true;
                    return Piece::Other;
                }
                Some((_, '`')) | None => {
                    self.pattern_may_begin = false;
                    return if is_whole {
                        Piece::Text(self.script.get(from..to).unwrap_or_default())
                    } else {
                        Piece::Other
                    };
                }
                Some(_) => {}
            }
        }
    }

    fn pattern(&mut self) {
        let mut is_in_a_set = false;
        while let Some((_, sign)) = self.rest.next() {
            match sign {
                '\\' => {
                    self.rest.next();
                }
                '[' => is_in_a_set = true,
                ']' => is_in_a_set = false,
                '/' if !is_in_a_set => break,
                '\n' => break,
                _ => {}
            }
        }
    }

    fn comment(&mut self) {
        let mut last = ' ';
        for (_, sign) in self.rest.by_ref() {
            if last == '*' && sign == '/' {
                break;
            }
            last = sign;
        }
    }
}

impl<'a> Iterator for Pieces<'a> {
    type Item = Piece<'a>;

    fn next(&mut self) -> Option<Piece<'a>> {
        loop {
            let (from, sign) = self.rest.next()?;
            let piece = match sign {
                _ if sign.is_whitespace() => continue,
                '/' if self.rest.next_if(|(_, next)| *next == '/').is_some() => {
                    self.pass_while(|sign| sign != '\n');
                    continue;
                }
                '/' if self.rest.next_if(|(_, next)| *next == '*').is_some() => {
                    self.comment();
                    continue;
                }
                '/' if self.pattern_may_begin => {
                    self.pattern();
                    Piece::Other
                }
                '"' | '\'' => self.text(sign),
                '`' => return Some(self.long_text(true)),
                '}' if self.texts.last() == Some(&0) => {
                    self.texts.pop();
                    return Some(self.long_text(false));
                }
                _ if is_of_a_word(sign) => {
                    self.pass_while(is_of_a_word);
                    let to = self.place();
                    Piece::Word(self.script.get(from..to).unwrap_or_default())
                }
                _ => {
                    if let Some(open) = self.texts.last_mut() {
                        match sign {
                            '{' => *open = open.saturating_add(1),
                            '}' => *open = open.saturating_sub(1),
                            _ => {}
                        }
                    }
                    Piece::Sign(sign)
                }
            };
            self.pattern_may_begin = match piece {
                Piece::Word(word) => BEFORE_A_PATTERN.contains(&word),
                Piece::Text(_) | Piece::Other => false,
                // After a `}` it can be either. That is mostly the end of a block, and nobody divides that.
                Piece::Sign(sign) => !matches!(sign, ')' | ']'),
            };
            return Some(piece);
        }
    }
}

fn is_of_a_word(sign: char) -> bool {
    sign.is_alphanumeric() || matches!(sign, '_' | '$')
}

#[cfg(test)]
mod tests {
    use super::{ACCESS, QUESTION, calls};

    fn asks_for_access(script: &str) -> bool {
        calls(script, ACCESS)
    }

    #[test]
    fn each_tool_is_found_by_its_own_name() {
        let question = "text(await tools.message_user__request_user_input({ questions: [] }))";
        assert!(calls(question, QUESTION));
        assert!(!calls(question, ACCESS));
        let access = "text('message_user__request_user_input'); await tools.permissions__request_permissions({})";
        assert!(!calls(access, QUESTION));
        assert!(calls(access, ACCESS));
    }

    #[test]
    fn a_script_that_calls_the_tool_asks() {
        for script in [
            "text(await tools.permissions__request_permissions({ permissions: {} }))",
            "const a = 1; const r = await tools['permissions__request_permissions']({}); text(r)",
            "await tools[\"permissions__request_permissions\"]({})",
            "await tools[`permissions__request_permissions`]({})",
            "await tools\n  // The next one asks\n  .permissions__request_permissions /* now */ ({})",
            "await tools?.permissions__request_permissions?.({})",
            "await tools?.['permissions__request_permissions']?.({})",
            "text(`Got ${JSON.stringify(await tools.permissions__request_permissions({}))}.`)",
            "text(`${`${{ a: 1 }.a}`} ${await tools.permissions__request_permissions({})}`)",
            // What looks like a quote inside a pattern opens no text, and a division opens no pattern
            "const s = x.replace(/[/'\"]/g, ''); await tools.permissions__request_permissions({})",
            "const half = (a + b) / 2; await tools.permissions__request_permissions({}); c / d",
            "const s = 'it\\'s'; await tools.permissions__request_permissions({})",
            "if (a) { b() } /'/.test(c); await tools.permissions__request_permissions({})",
            "// @exec: {\"yield_time_ms\": 1000}\nawait tools.permissions__request_permissions({})",
            "text('F\u{fc}r \u{1f600}'); await tools.permissions__request_permissions({})",
        ] {
            assert!(asks_for_access(script), "{script}");
        }
    }

    #[test]
    fn a_script_that_only_mentions_the_tool_does_not() {
        for script in [
            "",
            "text(ALL_TOOLS.filter(t => t.name.includes('permissions__request_permissions')))",
            "text(ALL_TOOLS.filter(t => /permissions__request_permissions(x)/.test(t.name)))",
            "// await tools.permissions__request_permissions({})\ntext('No')",
            "/* await tools.permissions__request_permissions({}) */ text('No')",
            "text(\"await tools.permissions__request_permissions({})\")",
            "text('It\\'s await tools.permissions__request_permissions({})')",
            "text(`await tools.permissions__request_permissions({})`)",
            "text(`${a} await tools.permissions__request_permissions({})`)",
            "text(`\\${await tools.permissions__request_permissions({})}`)",
            "text(typeof tools.permissions__request_permissions)",
            "text(tools['permissions__request_permissions'] ? 'Yes' : 'No')",
            "text(mytools.permissions__request_permissions({}))",
            "text(tools.permissions__request_permissions_again({}))",
            "await tools.exec_command({ cmd: 'grep -r \"tools.permissions__request_permissions(\" .' })",
        ] {
            assert!(!asks_for_access(script), "{script}");
        }
    }

    #[test]
    fn a_script_that_is_broken_off_anywhere_stops_nothing() {
        let script = "text(`a ${'b'} \\` ${/[/]\\//} \u{e9}`); /* c */ tools.permissions__request_permissions(\"\\\"\") // d";
        assert!(asks_for_access(script));
        for (to, _) in script.char_indices() {
            asks_for_access(script.get(..to).unwrap());
            asks_for_access(script.get(to..).unwrap());
        }
    }
}
