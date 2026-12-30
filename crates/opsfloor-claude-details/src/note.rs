//! The small file that Claude Code keeps beside a chat for each of its subagents, `agent-<id>.meta.json`.

use serde_json::Value;

/// What the note of a subagent says.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Note {
    /// It has ended. When it goes on later, the note is written anew without this.
    pub(crate) finished: bool,
    /// The subagent that started it. `None` when the session itself did.
    pub(crate) parent: Option<String>,
    pub(crate) title: Option<String>,
    /// The model as it was asked for, such as `haiku`. Its own file has the full name later.
    pub(crate) model: Option<String>,
    pub(crate) effort: Option<String>,
    /// The worktree that was made for it. Without one, only its own file says where it works.
    pub(crate) worktree: Option<String>,
}

impl Note {
    /// Reads the text of a file. `None` when it is not whole.
    pub(crate) fn from_json(text: &[u8]) -> Option<Self> {
        let json: Value = serde_json::from_slice(text).ok()?;
        let fields = json.as_object()?;
        let text = |key: &str| {
            let text = fields.get(key)?.as_str()?;
            (!text.is_empty()).then(|| text.to_owned())
        };
        Some(Self {
            finished: fields.get("finished").and_then(Value::as_bool) == Some(true),
            parent: text("parentAgentId"),
            title: text("description"),
            model: text("model"),
            effort: text("effort"),
            worktree: text("worktreePath"),
        })
    }
}
