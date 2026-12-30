//! The closed list of what a recording of Codex may hold: each kind of line, and the fields of each kind.
//!
//! A line of another kind MUST NOT be in a recording, and stops the cleaner. A field that is not in the list of its kind is
//! dropped by the cleaner, and refused by the check. So what nobody has looked at cannot slip through.

/// The form that the value of a field has to have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// One of these words. They are Codex's own, or the recorder's.
    Word(&'static [&'static str]),
    /// A whole number from the first to the second. A wider one could hold a phone number, or the number of an account.
    Number(i64, i64),
    /// Yes or no.
    Flag,
    /// An ID that the cleaner made up.
    Id,
    /// [`crate::schema::REMOVED`], or nothing.
    Text,
    /// `Title` and a number: a name that a person, a model or Codex gave.
    Title,
    /// The folder that stands for the one where the chat ran.
    Folder,
    /// A file in the folder of Codex, with a made-up ID.
    File,
    /// A moment, such as `2026-12-30T10:00:00.000Z`. Codex writes three digits behind the second in some places, and up to nine in others.
    Time,
    /// A version, such as `0.180.0`.
    Version,
}

/// Fields, each with the way to it. A list on that way is not named: `payload.content.text` is the text of each entry.
pub type Fields = &'static [(&'static str, Rule)];

const AGENTS: Rule = Rule::Word(&["/root", "/root/outer", "/root/outer/inner"]);
const APPROVAL: Rule = Rule::Word(&["never", "on-request", "untrusted"]);
const REVIEWER: Rule = Rule::Word(&["auto_review", "user"]);
const EFFORT: Rule = Rule::Word(&["low", "medium"]);
const MODEL: Rule = Rule::Word(&[
    "codex-auto-review",
    "gpt-5.6-luna",
    "gpt-6-luna",
    "gpt-6.1-terra",
]);
const MODE: Rule = Rule::Word(&["default", "plan"]);
const PHASE: Rule = Rule::Word(&["commentary", "final_answer"]);
const SPEED: Rule = Rule::Word(&["default", "priority"]);
const STATUS: Rule = Rule::Word(&["completed", "declined", "failed", "in_progress"]);
/// Seconds since 1970, from the start of 2026 to the end of 2030.
const SECONDS: Rule = Rule::Number(1_767_225_600, 1_924_991_999);
/// The same in milliseconds.
const MOMENT: Rule = Rule::Number(1_767_225_600_000, 1_924_991_999_999);
/// How long something took, in milliseconds. No recording is longer than an hour.
const DURATION: Rule = Rule::Number(0, 3_600_000);

/// The events of the recorder, by the word in `event`, with their own fields.
pub const EVENTS: &[(&str, Fields)] = &[
    ("start", &[("pid", Rule::Number(1, 1 << 22))]),
    ("exit", &[("how", Rule::Word(&["closed", "killed"]))]),
    (
        "step",
        &[(
            "step",
            Rule::Word(&[
                "age",
                "allow",
                "answer",
                "close",
                "deny",
                "interrupt",
                "kill",
                "prompt",
                "rename",
                "resume",
                "settings",
                "steer",
            ]),
        )],
    ),
    ("append", &[("file", Rule::File)]),
    ("remove", &[("file", Rule::File)]),
    ("compress", &[("file", Rule::File)]),
    ("expand", &[("file", Rule::File)]),
    ("lock", &[("file", Rule::File), ("held", Rule::Flag)]),
    ("asked", &[("thread", Rule::Id)]),
    (
        "status",
        &[
            ("thread", Rule::Id),
            (
                "status",
                Rule::Word(&["active", "idle", "notLoaded", "systemError"]),
            ),
            (
                "flags",
                Rule::Word(&["waitingOnApproval", "waitingOnUserInput"]),
            ),
        ],
    ),
];

/// What every event has.
pub const EVERY_EVENT: Fields = &[
    ("ms", DURATION),
    (
        "event",
        Rule::Word(&[
            "start", "exit", "step", "append", "remove", "compress", "expand", "lock", "asked",
            "status",
        ]),
    ),
];

/// What every line of a thread's file has.
pub const EVERY_LINE: Fields = &[
    ("timestamp", Rule::Time),
    ("ordinal", Rule::Number(0, 99_999)),
];

/// What a finished item has, whatever it is.
const ITEM: Fields = &[
    ("payload.thread_id", Rule::Id),
    ("payload.turn_id", Rule::Id),
    ("payload.started_at_ms", MOMENT),
    ("payload.completed_at_ms", MOMENT),
    ("payload.item.id", Rule::Id),
];

/// What a piece of the talk with the model has, whatever it is.
const RESPONSE: Fields = &[
    ("payload.id", Rule::Id),
    (
        "payload.internal_chat_message_metadata_passthrough.turn_id",
        Rule::Id,
    ),
    ("metadata.inherited_user_message", Rule::Flag),
];

/// A kind of line: its `type`, the `type` of its `payload` and that of the `item` in it, with the fields that it shares with
/// others and those of its own.
pub type Kind = (&'static str, Fields, Fields);

/// Every kind of line in a thread's file that a recording may hold.
pub const KINDS: &[Kind] = &[
    (
        "session_meta",
        &[],
        &[
            ("payload.id", Rule::Id),
            ("payload.session_id", Rule::Id),
            ("payload.parent_thread_id", Rule::Id),
            ("payload.forked_from_id", Rule::Id),
            ("payload.timestamp", Rule::Time),
            ("payload.cwd", Rule::Folder),
            (
                "payload.originator",
                Rule::Word(&["codex_exec", "opsfloor_recorder"]),
            ),
            ("payload.cli_version", Rule::Version),
            ("payload.source", Rule::Word(&["exec", "vscode"])),
            ("payload.source.subagent.other", Rule::Word(&["guardian"])),
            (
                "payload.source.subagent.thread_spawn.parent_thread_id",
                Rule::Id,
            ),
            (
                "payload.source.subagent.thread_spawn.depth",
                Rule::Number(1, 9),
            ),
            ("payload.source.subagent.thread_spawn.agent_path", AGENTS),
            (
                "payload.source.subagent.thread_spawn.agent_nickname",
                Rule::Title,
            ),
            (
                "payload.thread_source",
                Rule::Word(&["guardian_review", "subagent", "user"]),
            ),
            ("payload.agent_path", AGENTS),
            ("payload.agent_nickname", Rule::Title),
            ("payload.model_provider", Rule::Word(&["openai"])),
            ("payload.history_mode", Rule::Word(&["paginated"])),
            (
                "payload.subagent_history_start_ordinal",
                Rule::Number(0, 99_999),
            ),
            // Codex's whole instructions
            ("payload.base_instructions.text", Rule::Text),
        ],
    ),
    (
        "turn_context",
        &[],
        &[
            ("payload.turn_id", Rule::Id),
            ("payload.root_turn_id", Rule::Id),
            ("payload.cwd", Rule::Folder),
            ("payload.model", MODEL),
            ("payload.effort", EFFORT),
            ("payload.approval_policy", APPROVAL),
            ("payload.approvals_reviewer", REVIEWER),
            (
                "payload.sandbox_policy.type",
                Rule::Word(&["read-only", "workspace-write"]),
            ),
        ],
    ),
    // The tools, the skills and the instructions that the model gets
    ("world_state", &[], &[("payload.full", Rule::Flag)]),
    (
        "token_usage_record",
        &[],
        &[
            ("payload.model", MODEL),
            ("payload.session_id", Rule::Id),
            ("payload.thread_id", Rule::Id),
            ("payload.turn_id", Rule::Id),
            ("payload.root_turn_id", Rule::Id),
        ],
    ),
    (
        "inter_agent_communication_metadata",
        &[],
        &[("payload.trigger_turn", Rule::Flag)],
    ),
    (
        "retained_context/verified_answer",
        &[],
        &[
            ("payload.call_id", Rule::Id),
            ("payload.turn_id", Rule::Id),
            ("payload.questions.question", Rule::Text),
            ("payload.questions.answer", Rule::Text),
        ],
    ),
    (
        "event_msg/task_started",
        &[],
        &[
            ("payload.turn_id", Rule::Id),
            ("payload.root_turn_id", Rule::Id),
            ("payload.started_at", SECONDS),
            ("payload.collaboration_mode_kind", MODE),
            ("payload.turn_attribution.turn_id", Rule::Id),
            ("payload.turn_attribution.root_turn_id", Rule::Id),
            ("payload.turn_attribution.parent_turn_id", Rule::Id),
            ("payload.turn_attribution.initiating_agent_path", AGENTS),
            (
                "payload.turn_attribution.turn_trigger",
                Rule::Word(&["exec", "guardian_review"]),
            ),
        ],
    ),
    (
        "event_msg/task_complete",
        &[],
        &[
            ("payload.turn_id", Rule::Id),
            ("payload.root_turn_id", Rule::Id),
            ("payload.started_at", SECONDS),
            ("payload.completed_at", SECONDS),
            ("payload.duration_ms", DURATION),
            ("payload.time_to_first_token_ms", DURATION),
            ("payload.last_agent_message", Rule::Text),
        ],
    ),
    (
        "event_msg/turn_aborted",
        &[],
        &[
            ("payload.turn_id", Rule::Id),
            ("payload.root_turn_id", Rule::Id),
            ("payload.started_at", SECONDS),
            ("payload.completed_at", SECONDS),
            ("payload.duration_ms", DURATION),
            ("payload.reason", Rule::Word(&["interrupted"])),
        ],
    ),
    (
        "event_msg/thread_settings_applied",
        &[],
        &[
            ("payload.thread_id", Rule::Id),
            ("payload.thread_settings.cwd", Rule::Folder),
            ("payload.thread_settings.model", MODEL),
            (
                "payload.thread_settings.model_provider_id",
                Rule::Word(&["openai"]),
            ),
            ("payload.thread_settings.reasoning_effort", EFFORT),
            ("payload.thread_settings.service_tier", SPEED),
            ("payload.thread_settings.approval_policy", APPROVAL),
            ("payload.thread_settings.approvals_reviewer", REVIEWER),
            (
                "payload.thread_settings.requested_approvals_reviewer",
                REVIEWER,
            ),
            ("payload.thread_settings.collaboration_mode.mode", MODE),
            (
                "payload.thread_settings.collaboration_mode.settings.model",
                MODEL,
            ),
            (
                "payload.thread_settings.collaboration_mode.settings.reasoning_effort",
                EFFORT,
            ),
            (
                "payload.thread_settings.collaboration_mode.settings.developer_instructions",
                Rule::Text,
            ),
        ],
    ),
    // How much was used, and what the account has left
    ("event_msg/token_count", &[], &[]),
    (
        "event_msg/raw_response_completed",
        &[],
        &[
            ("payload.guardian.model", MODEL),
            ("payload.guardian.parent_turn_id", Rule::Id),
            ("payload.guardian.incomplete_error", Rule::Flag),
        ],
    ),
    (
        "event_msg/item_completed/UserMessage",
        ITEM,
        &[
            ("payload.item.content.type", Rule::Word(&["text"])),
            ("payload.item.content.text", Rule::Text),
        ],
    ),
    (
        "event_msg/item_completed/AgentMessage",
        ITEM,
        &[
            ("payload.item.content.type", Rule::Word(&["Text"])),
            ("payload.item.content.text", Rule::Text),
            ("payload.item.phase", PHASE),
            ("payload.item.delivery", Rule::Word(&["async"])),
            ("payload.item.questions.title", Rule::Text),
            ("payload.item.questions.options", Rule::Text),
        ],
    ),
    ("event_msg/item_completed/Reasoning", ITEM, &[]),
    (
        "event_msg/item_completed/CommandExecution",
        ITEM,
        &[
            ("payload.item.command", Rule::Text),
            ("payload.item.cwd", Rule::Folder),
            ("payload.item.status", STATUS),
            ("payload.item.exit_code", Rule::Number(-1, 255)),
            ("payload.item.duration.secs", Rule::Number(0, 3600)),
            ("payload.item.duration.nanos", Rule::Number(0, 999_999_999)),
            ("payload.item.aggregated_output", Rule::Text),
            (
                "payload.item.source",
                Rule::Word(&["agent", "unified_exec_startup"]),
            ),
        ],
    ),
    (
        "event_msg/item_completed/SubAgentActivity",
        ITEM,
        &[
            (
                "payload.item.kind",
                Rule::Word(&["completed", "interacted", "started"]),
            ),
            ("payload.item.agent_thread_id", Rule::Id),
            ("payload.item.agent_path", AGENTS),
            ("payload.item.model", MODEL),
            ("payload.item.reasoning_effort", EFFORT),
        ],
    ),
    (
        "event_msg/item_completed/CollabAgentToolCall",
        ITEM,
        &[
            ("payload.item.tool", Rule::Word(&["wait"])),
            ("payload.item.status", STATUS),
            ("payload.item.sender_thread_id", Rule::Id),
        ],
    ),
    (
        "response_item/message",
        RESPONSE,
        &[
            (
                "payload.role",
                Rule::Word(&["assistant", "developer", "user"]),
            ),
            ("payload.phase", PHASE),
            ("payload.status", STATUS),
            (
                "payload.content.type",
                Rule::Word(&["input_text", "output_text"]),
            ),
            ("payload.content.text", Rule::Text),
        ],
    ),
    (
        "response_item/additional_tools",
        RESPONSE,
        &[("payload.role", Rule::Word(&["developer"]))],
    ),
    (
        "response_item/agent_message",
        RESPONSE,
        &[
            ("payload.author", AGENTS),
            ("payload.recipient", AGENTS),
            (
                "payload.content.type",
                Rule::Word(&["encrypted_content", "input_text"]),
            ),
            ("payload.content.text", Rule::Text),
            ("payload.content.encrypted_content", Rule::Text),
        ],
    ),
    (
        "response_item/reasoning",
        RESPONSE,
        &[("payload.encrypted_content", Rule::Text)],
    ),
    (
        "response_item/configuration_update",
        RESPONSE,
        &[("payload.reasoning.effort", EFFORT)],
    ),
    (
        "response_item/custom_tool_call",
        RESPONSE,
        &[
            ("payload.call_id", Rule::Id),
            ("payload.name", Rule::Word(&["exec"])),
            ("payload.status", STATUS),
            ("payload.input", Rule::Text),
        ],
    ),
    (
        "response_item/function_call",
        RESPONSE,
        &[
            ("payload.call_id", Rule::Id),
            (
                "payload.name",
                Rule::Word(&[
                    "followup_task",
                    "request_user_input_async",
                    "send_message",
                    "spawn_agent",
                    "wait",
                    "wait_agent",
                ]),
            ),
            ("payload.namespace", Rule::Word(&["collaboration"])),
            ("payload.status", STATUS),
            ("payload.arguments", Rule::Text),
        ],
    ),
    ("response_item/custom_tool_call_output", RESPONSE, OUTPUT),
    ("response_item/function_call_output", RESPONSE, OUTPUT),
];

const OUTPUT: Fields = &[
    ("payload.call_id", Rule::Id),
    ("payload.output", Rule::Text),
    ("payload.output.type", Rule::Word(&["input_text"])),
    ("payload.output.text", Rule::Text),
];

/// A line of `session_index.jsonl`, the one file in which the names of all threads stand. It has no `type`.
pub const NAME: Fields = &[
    ("id", Rule::Id),
    ("thread_name", Rule::Title),
    ("updated_at", Rule::Time),
];
