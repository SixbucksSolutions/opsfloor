# The hook for Codex

RFC 2119 keywords; the capitals are load-bearing. For Terry, on Windows with PowerShell. **With it, OpsFloor sees when a Codex chat asks you for permission.** Without it, nothing on the computer says so for most prompts, and OpsFloor
names the chats whose prompts it cannot see.

**Only you set it up.** OpsFloor MUST NOT write Codex's `hooks.json` by itself, and no agent MAY.

## What it does

Codex runs a small program of ours at three moments: just before it asks for permission, when you send a message, and when a subagent starts. The program leaves an empty file in `.opsfloor\codex-hook` in your home
folder. Its name has the time, the IDs of the chat and the subagent, and nothing of what the chat says or runs. It decides nothing. If it is broken or missing, Codex goes on without it (tried on Linux on 2026-12-30).

**What it costs you:** Codex waits for it each time, for about 0.66 seconds with PowerShell 7, and 0.53 with the older Windows PowerShell. Nearly all of that is PowerShell, in which Codex starts every hook on Windows. Our program alone takes 0.013.

| 20 runs each | Shortest | Middle | Longest |
|---|---|---|---|
| **Through PowerShell 7.7.1** | 0.57 s | 0.66 s | 1.20 s |
| **Through Windows PowerShell 5.1** | 0.39 s | 0.53 s | 0.79 s |
| **Our program alone** | 0.011 s | 0.013 s | 0.12 s |

Measured on 2026-12-30 on a laptop, outside of Codex, and no note was lost. A build had just ended there, so these times may be somewhat high. They are three to four times those of our Windows Server test host.

## Set it up

You do this once. After that, `npm start` keeps the program up to date. Each command works in Windows PowerShell 5.1 and in PowerShell 7. Run them in the folder `opsfloor`, on `main`.

1. **Build the program, and put it in its place:**

   ```powershell
   cargo build --release --locked -p opsfloor-codex-hook --target-dir target/by-hand --config "build.build-dir='target/by-hand'"; if ($LASTEXITCODE -eq 0) { New-Item -ItemType Directory -Force "$HOME\.opsfloor\bin" | Out-Null; Copy-Item target\by-hand\release\opsfloor-codex-hook.exe "$HOME\.opsfloor\bin\" }
   ```

2. **Copy the entries for Codex.** This puts the whole file on the clipboard, with the path on your computer, and changes no file:

   ```powershell
   $c = "$HOME\.opsfloor\bin\opsfloor-codex-hook.exe".Replace('\', '\\'); $h = '[{ "hooks": [{ "type": "command", "command": "' + $c + '", "timeout": 5 }] }]'; "{`n  `"hooks`": {`n    `"PermissionRequest`": $h,`n    `"UserPromptSubmit`": $h,`n    `"SubagentStart`": $h`n  }`n}" | Set-Clipboard
   ```

3. **Open Codex's file, paste, and save.** Notepad asks whether it shall make the file: say yes. Does it open with hooks in it? Then do [this](#when-you-have-hooks-already) instead of pasting.

   ```powershell
   notepad "$HOME\.codex\hooks.json"
   ```

4. **Look that the file is whole.** Codex drops every hook in it for a single comma too many. This says `The file is fine`, or what is wrong with it:

   ```powershell
   node -e "try { JSON.parse(require('fs').readFileSync(process.argv[1], 'utf8')); console.log('The file is fine') } catch (error) { console.log('The file is not fine: ' + error.message) }" "$HOME\.codex\hooks.json"
   ```

5. **Trust it.** In the Codex app, go to Settings (Ctrl and the comma key), Coding, Hooks. Look that the three hooks with `opsfloor-codex-hook.exe` are there, and trust them. "Trust all" trusts every hook in that list, so read it first. [What your trust covers](#what-your-trust-covers) is below. In
   the `codex` command, `/hooks` shows the same list.

6. **Start a new chat.** In the trial, a chat from before the trust ran no hook.

**The path MUST NOT have a space in it.** Codex starts the program through PowerShell, which would stop reading at the space. If your home folder has one, use another folder in steps 1 and 2, such as `C:\Tools`.
`npm start` does not know that folder, so you then do step 1 again for each new version.

What a file with ours alone looks like, for a user named `you`:

```json
{
  "hooks": {
    "PermissionRequest": [{ "hooks": [{ "type": "command", "command": "C:\\Users\\you\\.opsfloor\\bin\\opsfloor-codex-hook.exe", "timeout": 5 }] }],
    "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "C:\\Users\\you\\.opsfloor\\bin\\opsfloor-codex-hook.exe", "timeout": 5 }] }],
    "SubagentStart": [{ "hooks": [{ "type": "command", "command": "C:\\Users\\you\\.opsfloor\\bin\\opsfloor-codex-hook.exe", "timeout": 5 }] }]
  }
}
```

### When you have hooks already

Keep them all. Copy our entry alone:

```powershell
'{ "hooks": [{ "type": "command", "command": "' + "$HOME\.opsfloor\bin\opsfloor-codex-hook.exe".Replace('\', '\\') + '", "timeout": 5 }] }' | Set-Clipboard
```

Paste it **at the END of the list** of each of the three names `PermissionRequest`, `UserPromptSubmit` and `SubagentStart`, with a comma before it. Where a name is missing, add it with ours as its only entry. In front of yours, it would stop your own hook: Codex ties
the trust to the place in the list too. Then go on with step 4. A list looks like this:

```json
"PermissionRequest": [
  { "hooks": [{ "type": "command", "command": "your own hook" }] },
  { "hooks": [{ "type": "command", "command": "C:\\Users\\you\\.opsfloor\\bin\\opsfloor-codex-hook.exe", "timeout": 5 }] }
]
```

## See that it works

Send a message in the new chat, and look:

```powershell
Get-ChildItem "$HOME\.opsfloor\codex-hook" | Select-Object -Last 5 Name
```

There is a name with `turn` in it. When Codex asks for permission, one with `asks` comes.

## A new version of OpsFloor

**Start it with `npm start`, and nothing else.** That looks at the program too, and replaces it when `main` has another one. It then says so in one line. Codex trusts the entry in `hooks.json`, and not the program behind it, so it runs the new
one from then on without a question to you (tried on Linux on 2026-12-30, in a throwaway home of Codex).

| `npm start` says | What it means |
|---|---|
| **Nothing about the hook** | The program is up to date, or you have none at its place |
| **Replaced the hook's program for Codex …** | Codex runs the new one from now on |
| **The hook's program for Codex takes longer …** | OpsFloor runs already, and the hook's build goes on beside it. One of the two lines around this one follows. If you stop OpsFloor first, the next start goes on with it |
| **The hook's program for Codex stays as it is, since …** | The old one is there, and works on. The line says why, and OpsFloor starts all the same |

**Any change of the entry loses the trust:** another path, another number of seconds, another word, or another place in its list. So when you put a hook in front of others, or take one out from there, each one behind it loses its
trust (tried on Linux on 2026-12-30), and Codex runs only trusted hooks (read). Then trust them again, as in step 5. When a new version of OpsFloor needs that, its notes MUST say so.

**The program's place is always `.opsfloor\bin` in your home folder.** The entry MUST NOT name a file in `target`: that folder belongs to one checkout, and a build or a clean-up changes it. It is not under `AppData` either, since
the Codex app can see another `AppData\Local` than you do.

### What your trust covers

**You trust the program once, and with it every later version in that place.** Codex does not look at the program again, and does not ask you again.

**So `npm start` MUST NOT put anything there that nobody has reviewed.** It replaces the program only when all of this is true:

- **There is one already.** It MUST NOT put the program there the first time, or again after you took it out.
- **The checkout is on `main`, and is no worktree.** What an agent is still trying out is in a worktree or on a branch.
- **Nothing in it is uncommitted,** a new file included.
- **Each of its commits is on `main` on GitHub,** as far as this checkout knows from its last `git pull`. Only what a reviewer has passed gets there. A commit that exists on your computer alone does not count.
- **It comes from OpsFloor's own GitHub,** and not from a copy of another checkout.

**It builds the program from the commit itself,** and not from the files in your checkout. So it does no harm when somebody goes to a branch while it builds. It does that in a folder that nothing else uses, `target\for-codex`, so what a branch built into a folder that several checkouts share cannot get there. OpsFloor's own build does not wait for it either, and OpsFloor waits 3 seconds at the most.

**It writes nothing in Codex's folder.** The new program is written whole beside the old one, and then takes its name in one step. So Codex finds the old one or the new one, and never a part of one. While Codex runs the old one,
Windows does not let it go: `npm start` tries for about a second, and otherwise leaves it for the next start.

**Nothing else SHOULD write in that folder.**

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

Codex runs no hook for these, and OpsFloor does not see them, so the light stays calm. [The whole list](existing-tools.md#every-way-in-which-codex-waits-for-a-person) says how we know each.

- **A question from a connected tool,** such as an MCP server that asks you to fill something in, or an app that you have to sign in to again.
- **A plugin that Codex suggests to install,** and an MCP server that a skill needs and that is missing.
- **A script that asks for something while the model does not wait for it.**

**These run no hook either, and OpsFloor sees them all the same,** since the chat's own file names them (tried on Linux on 2026-12-30):

- **Codex asks for more access than its sandbox gives,** such as for a file outside of its folder.
- **The model asks you a question,** in Plan mode too.

For these two, the light is not always on time (tried on Linux on 2026-12-30):

- **It can stay yellow for nothing after your answer,** when the same script goes on to work. It goes calm when the script gives something back, and the model picks when that is: 20 to 50 seconds in our trials, and it can be longer. After a no, or when nothing is left to do, it goes calm at once.
- **It can be yellow for nothing before you are asked,** when the script works first. It is on from the script's start.
- **A second prompt of the same script can come late,** when your first answer took more than about 30 seconds, or longer than the time that the model picked. The light goes calm with your answer, and comes on again after about 2 seconds when the script does nothing else than ask. When it does other work too, the light waits for as long as the model said it would wait, and 2 seconds more: that was 3 to 33 seconds in our trials, and it can be a minute and more. When you answer within that time, it stays calm for all of that prompt.

What the hook cannot say:

- **Who answers.** With "Approve for me", Codex's own reviewer answers most prompts, and the hook runs for those too. OpsFloor tells them apart by the reviewer's own record, so the light stays calm for them. When a prompt is too large for the reviewer, Codex asks
  you after all, at once or up to 15 seconds later (tried on Linux on 2026-12-30). OpsFloor sees that too, and the light comes on then.

## Not tried

- **The hook in your own `hooks.json`, in the Codex app.** The trial of 2026-12-30 used the file of a project. Codex 0.180.0 on Linux lists what is in a user's own file, and knows when it is trusted (tried).
