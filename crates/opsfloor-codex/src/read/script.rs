//! Which tools a script uses that ask a person for something.
//!
//! RFC 2119 keywords; the capitals are load-bearing. For newer models Codex offers its tools inside a script in JavaScript, and the line has the text of
//! that script alone. So the use has to be found in the text. A script that only mentions the tool, in a text, a comment or a pattern, MUST NOT
//! count: models look for the tool by its name before they use it (seen on 2026-12-30). So this goes through the script piece by piece, as a reader of
//! JavaScript does, and knows no more of the language than that takes.
//!
//! What it cannot tell: whether that place of the script is ever reached, and when. And it does not find a tool whose name the script puts together or takes
//! from the list of all tools.

use std::{iter::Peekable, str::CharIndices};

/// What Codex calls the tool for more access inside a script (tried on 2026-12-30 with 0.180.0).
const ACCESS: &str = "permissions__request_permissions";

/// And the one for a question, which it offers in Plan mode (tried on the same day).
const QUESTION: &str = "message_user__request_user_input";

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

/// What a script uses. A use is a call, and also anything else that hands the tool on, such as another name for it: models write that by themselves
/// (seen on 2026-12-30). A look at whether the tool is there is none.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Uses {
    /// The tool that asks for more access.
    pub(super) access: bool,
    /// The one that asks a question.
    pub(super) question: bool,
    /// Whether it may do anything else that takes time: it uses another tool, waits by itself, or hands on all of its tools.
    pub(super) more: bool,
}

/// What this script uses.
pub(super) fn uses(script: &str) -> Uses {
    use Piece::{Sign, Text, Word};
    let mut uses = Uses::default();
    // Nearly no script has them, and some are long
    if !script.contains(ACCESS) && !script.contains(QUESTION) {
        return uses;
    }
    let pieces: Vec<Piece<'_>> = Pieces::of(script).collect();
    // How many of the places where `tools` stands are for the tools that ask
    let mut known = 0_usize;
    let mut all = 0_usize;
    for at in 0..pieces.len() {
        let (before, rest) = pieces.split_at(at);
        let (name, object, after) = match (before, rest) {
            (_, [Word("tools"), ..]) => {
                all += 1;
                continue;
            }
            (_, [Word("setTimeout"), ..]) => {
                uses.more = true;
                continue;
            }
            ([object @ .., Sign('.')], [Word(name), after @ ..]) => (name, object, after),
            ([object @ .., Sign('[')], [Text(name), Sign(']'), after @ ..])
                if is_an_object(past_the_last_dot(object)) =>
            {
                (name, past_the_last_dot(object), after)
            }
            (_, [Word(name) | Text(name), ..]) if is_asking(name) => {
                if let Some(is_alone) = is_taken_out(&pieces, at) {
                    uses.add(name);
                    known += usize::from(is_alone);
                }
                continue;
            }
            _ => continue,
        };
        if is_asking(name) {
            known += usize::from(matches!(object, [.., Word("tools")]));
            if is_used(object, after) {
                uses.add(name);
            }
        }
    }
    uses.more |= all > known;
    uses
}

impl Uses {
    fn add(&mut self, name: &str) {
        self.access |= name == ACCESS;
        self.question |= name == QUESTION;
    }
}

fn is_asking(name: &str) -> bool {
    name == ACCESS || name == QUESTION
}

/// Whether what stands in front of a `[` is something to look into. Otherwise it begins a list.
fn is_an_object(before: &[Piece<'_>]) -> bool {
    match before.last() {
        Some(Piece::Word(word)) => !BEFORE_A_PATTERN.contains(word),
        Some(Piece::Sign(sign)) => matches!(sign, ')' | ']'),
        _ => false,
    }
}

/// In `a?.['b']` a dot stands in front of the bracket.
fn past_the_last_dot<'a, 'b>(before: &'b [Piece<'a>]) -> &'b [Piece<'a>] {
    before.strip_suffix(&[Piece::Sign('.')]).unwrap_or(before)
}

/// Whether a tool is used that was looked up in the last thing of `object`, by what comes `after`.
fn is_used(object: &[Piece<'_>], after: &[Piece<'_>]) -> bool {
    use Piece::{Sign, Word};
    match after {
        [Sign('('), ..]
        | [Sign('.'), Sign('(') | Word("call" | "apply" | "bind"), ..]
        | [Sign('?'), Sign('?'), ..] => return true,
        // Something of the tool, a comparison, or a test
        [
            Sign('.' | '[' | '?' | '=' | '!' | '<' | '>') | Word("in" | "instanceof"),
            ..,
        ]
        | [Sign('&'), Sign('&'), ..] => return false,
        _ => {}
    }
    // Where the way to the tool begins, as in `globalThis.tools`
    let mut before = object;
    while let [first @ .., Word(_)] = before {
        before = first;
        match before {
            [first @ .., Sign('.')] => before = first,
            _ => break,
        }
    }
    match before {
        [.., Sign('!') | Word("typeof" | "void" | "delete")] | [.., Sign('=' | '!'), Sign('=')] => {
            false
        }
        _ => !is_in_a_condition(before),
    }
}

/// Whether what comes next stands in the round brackets of an `if` or a `while`, and in no others inside of them.
fn is_in_a_condition(before: &[Piece<'_>]) -> bool {
    let mut open = 0_usize;
    for (at, piece) in before.iter().enumerate().rev() {
        match piece {
            Piece::Sign(')' | ']' | '}') => open += 1,
            Piece::Sign('(' | '[' | '{') if open > 0 => open -= 1,
            Piece::Sign('(') => {
                let before = before.get(..at).and_then(<[_]>::last);
                return matches!(before, Some(Piece::Word("if" | "while")));
            }
            Piece::Sign('[' | '{') => return false,
            _ => {}
        }
    }
    false
}

/// Whether the name at this place takes the tool out of `tools`, as in `const { name: ask } = tools`. Then it is also said whether it is the only one there.
fn is_taken_out(pieces: &[Piece<'_>], at: usize) -> Option<bool> {
    use Piece::{Sign, Word};
    let (before, rest) = pieces.split_at(at);
    let ([.., Sign('{' | ',')], [_, Sign(':' | ',' | '}' | '='), ..]) = (before, rest) else {
        return None;
    };
    let mut open = 0_usize;
    let end = rest.iter().position(|piece| match piece {
        Sign('{' | '(' | '[') => {
            open += 1;
            false
        }
        Sign('}' | ')' | ']') if open > 0 => {
            open -= 1;
            false
        }
        Sign('}') => true,
        _ => false,
    })?;
    let (names, after) = rest.split_at(end);
    let is_of_the_tools = matches!(after, [_, Sign('='), Word("tools"), next @ ..]
        if !matches!(next, [Sign('.' | '[' | '('), ..]));
    let is_alone = matches!(before, [.., Sign('{')]) && !names.contains(&Sign(','));
    is_of_the_tools.then_some(is_alone)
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
                // `a?.b` looks into something as `a.b` does
                '?' if self.rest.next_if(|(_, next)| *next == '.').is_some() => Piece::Sign('.'),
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
    use super::{Uses, uses};

    fn asks_for_access(script: &str) -> bool {
        uses(script).access
    }

    #[test]
    fn each_tool_is_found_by_its_own_name() {
        let question = "text(await tools.message_user__request_user_input({ questions: [] }))";
        let access = "text('message_user__request_user_input'); await tools.permissions__request_permissions({})";
        let only_a_question = Uses {
            question: true,
            ..Uses::default()
        };
        let only_access = Uses {
            access: true,
            ..Uses::default()
        };
        assert_eq!(uses(question), only_a_question);
        assert_eq!(uses(access), only_access);
        let both = Uses {
            access: true,
            question: true,
            more: false,
        };
        assert_eq!(uses(&format!("{question}; {access}")), both);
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
            "await globalThis.tools.permissions__request_permissions({})",
            "await tools.permissions__request_permissions.call(null, {})",
            "text(`Got ${JSON.stringify(await tools.permissions__request_permissions({}))}.`)",
            "text(`${`${{ a: 1 }.a}`} ${await tools.permissions__request_permissions({})}`)",
            // What looks like a quote inside a pattern opens no text, and a division opens no pattern
            "const s = x.replace(/[/'\"]/g, ''); await tools.permissions__request_permissions({})",
            "const half = (a + b) / 2; await tools.permissions__request_permissions({}); c / d",
            "const s = 'it\\'s'; await tools.permissions__request_permissions({})",
            "if (a) { b() } /'/.test(c); await tools.permissions__request_permissions({})",
            "// @exec: {\"yield_time_ms\": 1000}\nawait tools.permissions__request_permissions({})",
            "text('F\u{fc}r \u{1f600}'); await tools.permissions__request_permissions({})",
            "const t = tools; await t.permissions__request_permissions({})",
            "if (await tools.permissions__request_permissions({})) text('Yes')",
            "if (tools.permissions__request_permissions) await tools.permissions__request_permissions({})",
            "const r = a ? await tools.permissions__request_permissions({}) : null",
        ] {
            assert!(asks_for_access(script), "{script}");
        }
    }

    #[test]
    fn a_script_that_hands_the_tool_on_asks() {
        for script in [
            "const p = tools.permissions__request_permissions; await Promise.allSettled([p({ a: 1 }), p({ b: 2 })])",
            "const p = tools.permissions__request_permissions\nawait p({})",
            "const p = tools['permissions__request_permissions']; await p({})",
            "const {permissions__request_permissions: ask} = tools; await ask({})",
            "const { exec_command, permissions__request_permissions } = tools; await permissions__request_permissions({})",
            "const { 'permissions__request_permissions': ask = null } = tools; await ask({})",
            "let ask; ({ permissions__request_permissions: ask } = tools); await ask({})",
            "const all = [{}, {}].map(tools.permissions__request_permissions); await Promise.all(all)",
            "const ask = () => tools.permissions__request_permissions; await ask()({})",
            "const ask = tools.permissions__request_permissions ?? tools.other; await ask({})",
            "const o = { ask: tools.permissions__request_permissions }; await o.ask({})",
            "const ask = a ? tools.permissions__request_permissions : b; await ask({})",
            "const ask = tools.permissions__request_permissions.bind(null); await ask({})",
            "await (tools.permissions__request_permissions)({})",
            "if (await retry(tools.permissions__request_permissions)) text('Yes')",
        ] {
            assert!(asks_for_access(script), "{script}");
        }
    }

    #[test]
    fn a_script_that_only_mentions_the_tool_does_not() {
        for script in [
            "",
            "text(ALL_TOOLS.filter(t => t.name.includes('permissions__request_permissions')))",
            "text(ALL_TOOLS.filter(t => t.name === 'permissions__request_permissions'))",
            "text(ALL_TOOLS.filter(t => ['permissions__request_permissions'].includes(t.name)))",
            "text(ALL_TOOLS.filter(t => /permissions__request_permissions(x)/.test(t.name)))",
            "// await tools.permissions__request_permissions({})\ntext('No')",
            "/* await tools.permissions__request_permissions({}) */ text('No')",
            "text(\"await tools.permissions__request_permissions({})\")",
            "text('It\\'s await tools.permissions__request_permissions({})')",
            "text(`await tools.permissions__request_permissions({})`)",
            "text(`${a} await tools.permissions__request_permissions({})`)",
            "text(`\\${await tools.permissions__request_permissions({})}`)",
            "text(typeof tools.permissions__request_permissions)",
            "text(typeof tools.permissions__request_permissions === 'function')",
            "text(tools['permissions__request_permissions'] ? 'Yes' : 'No')",
            "text(tools.permissions__request_permissions ? (a) : (b))",
            "text(tools.permissions__request_permissions ?.5 : (b))",
            "text(!!tools.permissions__request_permissions)",
            "text(!globalThis.tools.permissions__request_permissions)",
            "text(tools.permissions__request_permissions !== undefined)",
            "text(undefined === tools.permissions__request_permissions)",
            "text(tools.permissions__request_permissions && 'Yes')",
            "if (tools.permissions__request_permissions) text('Yes')",
            "if (a && (b || c) && tools.permissions__request_permissions) { text('Yes') }",
            "text(tools.permissions__request_permissions.name)",
            "text('permissions__request_permissions' in tools)",
            "text(tools.permissions__request_permissions_again({}))",
            "const { permissions__request_permissions } = other",
            "const { permissions__request_permissions } = tools.other",
            "const { permissions__request_permissions } = tools(1)",
            "const all = { permissions__request_permissions: 1 }; text(all)",
            "await tools.exec_command({ cmd: 'grep -r \"tools.permissions__request_permissions(\" .' })",
        ] {
            assert!(!asks_for_access(script), "{script}");
        }
    }

    #[test]
    fn what_else_a_script_can_wait_for_is_known() {
        for (script, more) in [
            ("await tools.permissions__request_permissions({})", false),
            (
                "const p = tools.permissions__request_permissions; await p({}); await p({})",
                false,
            ),
            (
                "const { permissions__request_permissions: p } = tools; await p({})",
                false,
            ),
            (
                "if (typeof tools.permissions__request_permissions) await tools['permissions__request_permissions']({})",
                false,
            ),
            (
                "text(ALL_TOOLS.length); await tools.permissions__request_permissions({})",
                false,
            ),
            (
                "await tools.permissions__request_permissions({}); await tools.exec_command({})",
                true,
            ),
            (
                "const { permissions__request_permissions: p, exec_command: run } = tools; await p({}); await run({})",
                true,
            ),
            (
                "const { exec_command: run, permissions__request_permissions: p } = tools; await p({}); await run({})",
                true,
            ),
            (
                "const t = tools; await t.permissions__request_permissions({})",
                true,
            ),
            (
                "await tools.permissions__request_permissions({}); await tools[name]({})",
                true,
            ),
            (
                "await new Promise(done => setTimeout(done, 9000)); await tools.permissions__request_permissions({})",
                true,
            ),
        ] {
            assert!(asks_for_access(script), "{script}");
            assert_eq!(uses(script).more, more, "{script}");
        }
    }

    #[test]
    fn a_script_that_is_broken_off_anywhere_stops_nothing() {
        let script = "text(`a ${'b'} \\` ${/[/]\\//} \u{e9}`); /* c */ const {permissions__request_permissions: a} = tools; if (a?.[1]) tools.permissions__request_permissions(\"\\\"\") // d";
        assert!(asks_for_access(script));
        for (to, _) in script.char_indices() {
            uses(script.get(..to).unwrap());
            uses(script.get(to..).unwrap());
        }
    }
}
