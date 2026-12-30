//! The kinds of lines that Codex is known to write. Any other one is passed over too, and then the log says once that there is one.
//!
//! Read in Codex's source at 0.180.0 on 2026-12-30: what it writes into a thread's file, for a thread of today and for one that an older Codex
//! began. OpsFloor uses few of them.

use super::line::Line;

const LINES: &[&str] = &[
    "compacted",
    "dynamic_tools_updated",
    "event_msg",
    "inter_agent_communication",
    "inter_agent_communication_metadata",
    "realtime_item",
    "response_item",
    "retained_context",
    "security_risk_score",
    "session_meta",
    "token_usage_record",
    "turn_context",
    "world_state",
];

const EVENTS: &[&str] = &[
    "agent_message",
    "agent_reasoning",
    "agent_reasoning_raw_content",
    "context_compacted",
    "entered_review_mode",
    "exited_review_mode",
    "image_generation_end",
    "item_completed",
    "mcp_tool_call_end",
    "patch_apply_end",
    "raw_response_completed",
    "sub_agent_activity",
    "task_complete",
    "task_started",
    "thread_goal_updated",
    "thread_rolled_back",
    "thread_settings_applied",
    "token_count",
    "turn_aborted",
    "turn_complete",
    "turn_started",
    "user_message",
    "web_search_end",
];

const RESPONSES: &[&str] = &[
    "additional_tools",
    "agent_message",
    "compaction",
    "compaction_summary",
    "configuration_update",
    "context_compaction",
    "custom_tool_call",
    "custom_tool_call_output",
    "function_call",
    "function_call_output",
    "image_generation_call",
    "local_shell_call",
    "message",
    "reasoning",
    "tool_search_call",
    "tool_search_output",
    "web_search_call",
];

const ITEMS: &[&str] = &[
    "AgentMessage",
    "CollabAgentToolCall",
    "CommandExecution",
    "ContextCompaction",
    "DynamicToolCall",
    "EnteredReviewMode",
    "ExitedReviewMode",
    "Extension",
    "FileChange",
    "FunctionCallOutput",
    "HookPrompt",
    "ImageGeneration",
    "ImageView",
    "McpToolCall",
    "Plan",
    "Reasoning",
    "SubAgentActivity",
    "UserMessage",
    "WebSearch",
];

/// Whether this is a kind of line that Codex is known to write.
pub(super) fn is_known(line: &Line) -> bool {
    let is_in = |list: &[&str], kind: &Option<String>| {
        kind.as_deref().is_some_and(|kind| list.contains(&kind))
    };
    let payload = &line.payload;
    is_in(LINES, &line.kind)
        && match line.kind.as_deref() {
            Some("event_msg") => is_in(EVENTS, &payload.kind),
            Some("response_item") => is_in(RESPONSES, &payload.kind),
            _ => true,
        }
        && (payload.kind.as_deref() != Some("item_completed") || is_in(ITEMS, &payload.item.kind))
}
