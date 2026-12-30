# The hook for Codex

RFC 2119 keywords; the capitals are load-bearing. For Terry, on Windows with PowerShell. **With it, OpsFloor sees when a Codex chat asks you for permission.** Without it, nothing on the computer says so, and OpsFloor
names the chats whose prompts it cannot see.

**Only you set it up.** OpsFloor MUST NOT write Codex's `hooks.json` by itself, and no agent MAY.

## What it does

Codex runs a small program of ours at three moments: just before it asks for permission, when you send a message, and when a subagent starts. The program leaves an empty file in `.opsfloor\codex-hook` in your home
folder. Its name has the time, the IDs of the chat and the subagent, and nothing of what the chat says or runs. It decides nothing. If it is broken or missing, Codex goes on without it (tried on Linux on 2026-12-30).

**What it costs you:** Codex waits for it each time, for about 0.2 seconds with PowerShell 7, and 0.15 with the older Windows PowerShell. The longest of our 40 runs took 0.32. Nearly all of that is PowerShell, in which Codex starts every hook on Windows. Measured on 2026-12-30 on
our Windows Server test host with 16 vCPUs, outside of Codex. Your laptop is not measured.

## Set it up

Do this in PowerShell, in the folder `opsfloor`.

1. **Build the program:**

   ```powershell
   cargo build --release -p opsfloor-codex-hook
   ```

2. **Put it in its place:**

   ```powershell
   New-Item -ItemType Directory -Force "$HOME\.opsfloor\bin" | Out-Null; Copy-Item target\release\opsfloor-codex-hook.exe "$HOME\.opsfloor\bin\"
   ```

3. **Copy the entries for Codex.** This puts them on the clipboard, with the path on your computer, and changes no file:

   ```powershell
   $c = "$HOME\.opsfloor\bin\opsfloor-codex-hook.exe".Replace('\', '\\'); $h = '[{ "hooks": [{ "type": "command", "command": "' + $c + '", "timeout": 5 }] }]'; "{`n  `"hooks`": {`n    `"PermissionRequest`": $h,`n    `"UserPromptSubmit`": $h,`n    `"SubagentStart`": $h`n  }`n}" | Set-Clipboard
   ```

4. **Open Codex's file:**

   ```powershell
   notepad "$HOME\.codex\hooks.json"
   ```

   Is it new or empty? Paste, and save. Does it have hooks already? Then keep them, and add only the three entries inside of its `"hooks"`. When one of the three names is there too, add our `{ "hooks": … }` **at the end of its list**. In front of yours, it would stop your own hook: Codex ties the trust to the place in the list too.

5. **Trust it.** In the Codex app, go to Settings, Coding, Hooks. Look that the three hooks with `opsfloor-codex-hook.exe` are there, and trust them. "Trust all" trusts every hook in that list, so read it first. [What your trust covers](#what-your-trust-covers) is below. In
   the `codex` command, `/hooks` shows the same list.

6. **Start a new chat.** In the trial, a chat from before the trust ran no hook.

**The path MUST NOT have a space in it.** Codex starts the program through PowerShell, which would stop reading at the space. If your home folder has one, use another folder in steps 2 and 3, such as `C:\Tools`.

What the file looks like for a user named `you`:

```json
{
  "hooks": {
    "PermissionRequest": [{ "hooks": [{ "type": "command", "command": "C:\\Users\\you\\.opsfloor\\bin\\opsfloor-codex-hook.exe", "timeout": 5 }] }],
    "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "C:\\Users\\you\\.opsfloor\\bin\\opsfloor-codex-hook.exe", "timeout": 5 }] }],
    "SubagentStart": [{ "hooks": [{ "type": "command", "command": "C:\\Users\\you\\.opsfloor\\bin\\opsfloor-codex-hook.exe", "timeout": 5 }] }]
  }
}
```

## See that it works

Send a message in the new chat, and look:

```powershell
Get-ChildItem "$HOME\.opsfloor\codex-hook" | Select-Object -Last 5 Name
```

There is a name with `turn` in it. When Codex asks for permission, one with `asks` comes.

## A new version of OpsFloor

**Do steps 1 and 2 again, and nothing else.** Codex trusts the entry in `hooks.json`, and not the program behind it. A new program in the same place kept its trust (tried on Linux on 2026-12-30, in a throwaway home of Codex).

**Any change of the entry loses the trust:** another path, another number of seconds, another word, or another place in its list. So when you put a hook in front of others, or take one out from there, each one behind it loses its
trust (tried on Linux on 2026-12-30), and Codex runs only trusted hooks (read). Then do step 5 again. When a new version of OpsFloor needs that, its notes MUST say so.

**The program's place is always `.opsfloor\bin` in your home folder.** The entry MUST NOT name a file in `target`: that folder belongs to one checkout, and a build or a clean-up changes it. It is not under `AppData` either, since
the Codex app can see another `AppData\Local` than you do.

### What your trust covers

**You trust the program once, and with it every later version in that place.** Codex does not look at the program again, and does not ask you again.

**`npm start` will use that, once `#0089` is built.** It then replaces the program by itself when the one on `main` is newer, and says so in one line. Codex runs the new one from then on, without a question to you. Until `#0089`
is there, only you replace it, with steps 1 and 2.

- **It MUST do so only from a checkout on `main`,** with no uncommitted changes, and never from a worktree. So what an agent is still trying out does not get there.
- **It MUST NOT put the program there the first time,** or again after you took it out.
- **Nothing else SHOULD write in that folder.**

Do you want to decide about each new version yourself? Then do not trust the hook, and OpsFloor names the chats whose prompts it cannot see.

## Take it out

1. Remove the three entries from `hooks.json`, or the whole file when there is nothing else in it. Did other hooks stand behind ours in one of the lists? Then look at Settings, Coding, Hooks again, and trust yours anew: they have
   moved up, and Codex does not run them until then.

2. Then remove the program and its notes:

   ```powershell
   Remove-Item -Recurse "$HOME\.opsfloor\bin\opsfloor-codex-hook.exe", "$HOME\.opsfloor\codex-hook"
   ```

In the other order nothing breaks, and Codex reports a failed hook each time.

## What it does not see

- **A question from a connected tool,** such as an MCP server that asks you to fill something in. Codex runs no hook for it.
- **Who answers.** With "Approve for me", Codex's own reviewer answers most prompts, and the hook runs for those too. OpsFloor tells them apart by the reviewer's own record, so the light stays calm for them. In one rare case that is wrong: when a prompt is too large for the reviewer, Codex can hand it to you after
  all, and the light may stay calm while the chat waits (read in Codex's source at 0.180.0, not tried).

## Not tried

- **The hook in your own `hooks.json`, in the Codex app.** The trial of 2026-12-30 used the file of a project. Codex 0.180.0 on Linux lists what is in a user's own file, and knows when it is trusted (tried).
