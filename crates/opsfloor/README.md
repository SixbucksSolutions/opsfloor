# The program

RFC 2119 keywords; the capitals are load-bearing. For whoever changes the program or runs a drill. It puts the page, the API, the guard and the
sources together. What it does at its start, and in which order, is in [its code](src/main.rs). How to start it is in [the README of the
repository](../../README.md#start-it).

## A drill

A drill makes one of OpsFloor's sources silent on purpose, to see that the page notices it. What the source watches is not touched.

1. **Start OpsFloor for it:** `node tools/start.ts --drill`. If it runs already, stop it first. The page says the whole time that this is a drill, and OpsFloor's
   window names each source with the command that silences it.
2. **Silence a source, from another window:** `opsfloor --silence claude-sessions@laptop`. Up to 45 seconds later, the page says that it cannot see it.
3. **Let it speak again:** `opsfloor --speak claude-sessions@laptop`. Everything is right at once, with what happened in the silence.
4. **End the drill:** stop OpsFloor, and start it as usual. The next start knows nothing of it.

- **The sources are** `claude-sessions@laptop`, `claude-details@laptop`, `codex-threads@laptop` and `localswim`. When Codex is not there, its source still reports, and can be silenced too.
- **`opsfloor` stands for the whole path of the program,** as OpsFloor's window shows it. `npm start` SHOULD NOT be used for steps 2 and 3, since it builds
  first, and Windows does not replace a program that runs.
- **Several sources go into one command:** `--silence <source> --silence <source>`. When one name is wrong, nothing changes.
- **On Windows, the other window MUST be of the same kind as OpsFloor's.** What the Claude app starts has an `AppData` folder of its own, and so
  another secret. The command then says so, and nothing changes.
- **A source that hangs stays silent when its silence ends,** if it last spoke more than 15 seconds before. One that began to hang later than that counts as alive for up to 15
  seconds longer than without the drill.
- **Give an order only while OpsFloor runs.** When another program has its port, the command sends it the secret, and can say "Silenced" although nothing is. That is the
  third case in [the guard's README](../opsfloor-guard/README.md#what-it-does-not-stop), and the secret stays good until its file is deleted.

### Without real cards

`made-up-localswim` stands in for localswim, with three made-up cards that call when somebody says so. It never touches the real one:

```
cargo run --release -p opsfloor-localswim --example made-up-localswim -- <an empty folder>
```

It prints what OpsFloor needs in its environment, and [its code](../opsfloor-localswim/examples/made-up-localswim/main.rs) lists the orders.

### Who can silence a source

- **Nobody, unless OpsFloor was started with `--drill`.** Without it, nothing stands between the sources and the API. No file, address or key changes that,
  and tests hold it.
- **In a drill, whoever has the guard's secret.** The command reads it from the guard's folder and goes through the guard like the page does. So a website, another
  user and another machine cannot, apart from what [the guard's README](../opsfloor-guard/README.md#what-it-does-not-stop) lists.
- **An agent that runs as Terry can,** since it can read the secret, and it could start OpsFloor for a drill too. No secret stops such an agent. But it shows:
  the page says that this is a drill, and OpsFloor's window writes down each order with its time, unless `RUST_LOG` is set to `error` or `off`.

### For a new source

It needs nothing for the drill. Whatever `sources` in `src/main.rs` gives can be silenced by its name.
