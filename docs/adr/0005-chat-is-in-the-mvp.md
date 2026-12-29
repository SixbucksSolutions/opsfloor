# 0005: Chat is in the MVP: who on the left, talk in the middle, work on the right

**Status: Accepted, if a test succeeds.** Terry, 2026-12-29: "we need chat sessions that get picked from left pane like CLaude/Codex.
Then everything to teh right is "watching work"".

**What it replaced.** The architect had planned a read-only MVP, with chat left to the labs' own apps. That would have been a
dashboard, and not one piece of glass.

**Decision.**
- The page has three parts: agents on the left, the chosen chat in the middle, and the work on the right.
- Both labs' chats look and work the same.
- In the MVP, a chat has one agent in it, and the page does not start new agents.

**The test comes first** (`#0024`), because nobody has tried it. It asks:
- Can the page write to a session that the lab's own app has open, without losing or forking it? Claude's documentation does not say.
- Can Terry answer a permission prompt from the page?
- May a page that only he uses run on his own subscriptions? Anthropic's terms do not settle it, and OpenAI's have not been checked.

**So far, 2026-12-29.** Codex on the laptop passes, on one condition: OpsFloor and the other app MUST share one Codex server. With a
server each, the second one can read a thread and cannot write to it.

Claude passes when OpsFloor's own program is the only one in the chat: messages, permission prompts and questions all work. **It fails
when two programs are in one chat.** Both can write, nothing warns, and one side's messages are lost.

Not tested: a chat that the labs' own apps have open, and an AWS host.

**Proposed, and Terry has not decided:**
- One program at a time MUST own a chat, and OpsFloor MUST NOT write to a chat that another program has open.
- OpsFloor MUST ask the lab first who has it open: `claude agents --json` for Claude, and the writer lock for Codex.
- A chat that is open elsewhere is shown to read, with a button that opens it in the app that has it.
- So a chat that Terry wants to type into from the page has to be started by OpsFloor. That changes "the page does not start new agents"
  above.

**If a lab fails the test,** a click on its agent opens the chat in that lab's own app. The tree and the N3T light do not depend on it.
