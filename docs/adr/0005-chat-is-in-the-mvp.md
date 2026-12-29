# 0005: Chat is in the MVP: who on the left, talk in the middle, work on the right

**Status: Accepted.** The test passed on the laptop, under the rule of one owner below. An AWS host is not tested. Terry, 2026-12-29: "we need chat sessions that get picked from left pane like CLaude/Codex.
Then everything to teh right is "watching work"".

**What it replaced.** The architect had planned a read-only MVP, with chat left to the labs' own apps. That would have been a
dashboard, and not one piece of glass.

**Decision.**
- The page has three parts: agents on the left, the chosen chat in the middle, and the work on the right.
- Both labs' chats look and work the same.
- In the MVP, a chat has one agent in it.
- The page starts agents on the laptop. It did not at first, and the rule of one owner changed that.

**The test came first** (`#0024`), because nobody had tried it. It asked:
- Can the page write to a session that the lab's own app has open, without losing or forking it? Claude's documentation does not say.
- Can Terry answer a permission prompt from the page?
- May a page that only he uses run on his own subscriptions? Anthropic's terms do not settle it, and OpenAI's have not been checked.

**So far, 2026-12-29.** Codex on the laptop passes, on one condition: OpsFloor and the other app MUST share one Codex server. With a
server each, the second one can read a thread and cannot write to it.

Claude passes when OpsFloor's own program is the only one in the chat: messages, permission prompts and questions all work. **It fails
when two programs are in one chat.** Both can write, nothing warns, and one side's messages are lost.

Not tested: a chat that the labs' own apps have open, and an AWS host.

**One owner for each chat.** The architect asked: "Should OpsFloor only write in chats it started itself?" Terry, 2026-12-29: "Yes, one
owner".
- OpsFloor MUST NOT write to a chat that it did not start.
- Any other chat is shown to read, with a button that opens it in the app that has it.
- Before OpsFloor resumes one of its own chats, it MUST check that no other program has opened it since: `claude agents --json` for
  Claude, and the writer lock for Codex.
- An agent that a keeper or an app started stays with that app. To talk to it from the page, somebody has to start it from the page.

**If a lab fails the test,** a click on its agent opens the chat in that lab's own app. The tree and the N3T light do not depend on it.
