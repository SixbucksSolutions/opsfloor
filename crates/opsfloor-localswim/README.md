# opsfloor-localswim

RFC 2119 keywords; the capitals are load-bearing.

The source that says which cards of localswim need a person, whom to answer, and which agent works on which card. It reads every open board, and only
reads: the one place that sends a request can send nothing but `GET`, and every test looks at the method of each request.

## Watch it work

```
cargo run --release -p opsfloor-localswim --example watch-cards
```

It prints each report with its time. The cards are real, so it prints titles and names of boards only with `--titles`. On Windows it finds localswim by itself.
Elsewhere, `LOCALSWIM_URL` and `LOCALSWIM_TOKEN` MUST be in its environment. With `RUST_LOG=opsfloor_localswim=debug`, it names everything that it reads.

## Put it into a program

OpsFloor has it since `#0061`, and [a localswim with made-up cards](../opsfloor/README.md#without-real-cards) can stand in for the real one.

`Localswim::new()` is a `Source`, like those of agents: `sources.push(Box::new(Localswim::new()))`. It needs no localswim at the start, never ends by
itself, and has nothing to configure. A test that needs another localswim gives its address and token with `Localswim::with_credentials`.

## How it decides

What a comment means is in [`docs/signing-a-card.md`](../../docs/signing-a-card.md), and each of its 65 cases is a test here. Beyond that:

- **The lane is found by its role,** `needs_input`, and never by its label.
- **The work on a card is over** when it is archived, or in a lane with the role `completed`. In Ready For Review it still counts, since Terry can send the card back.
- **A card calls since its last move into such a lane.** One that was never moved there calls since it was made. That is so for two old cards, whose history has
  no move.
- **When comments, history and lane do not fit together,** something was written between two readings. The card is read again, up to three times in all. After that its
  title calls, nobody is named, and the log says which card.
- **A lane that is not there anymore counts as one that needed nobody.** So an old call is rather dropped than kept.

## What it reads after a change

One event says only that something is different somewhere. These steps find out where:

| Step | Request | Size |
|---|---|---|
| **Which boards have a new revision** | `boards` | 8 KB for 32 boards |
| **What was written there since** | `activities`, view `monitor`, from the second of the last known revision | 1 KB |
| **Each card that was touched** | `cards/<id>` | 1 to 5 KB |
| **Its comments,** when it has any | `comments` | Depends |
| **Its history,** when it is in Needs Terry or somebody signed it | `activities`, view `full` | 1 to 10 KB |

- **No revision is ever passed over.** Each one of a board has at least one entry in the activity, in order and with no gap. This was so for all of the more than 30,000 on Terry's 31
  open boards. When one is missing here, up to the one that the list of boards named, or an entry names no card, such as that of a new lane, the whole board is read again. The same goes for more than 32 cards at once.
- **A board that is older than the list of boards says** makes the look fail. So there is no heartbeat, and it is read again.
- **Many changes at once share a look.** Two looks begin at least 0.1 seconds apart, and one follows for all that came during the one before.
- **The live events are opened before the first look,** and each new connection reads every board anew. So nothing is lost while they were cut.
- **localswim refuses a cursor once the board has changed.** The list is then read from its start.

## When it says nothing

It falls silent when it cannot see every open board, and says in the log why, each reason once. A heartbeat of localswim leads to a look too, and only a look that succeeded
is passed on, so there is no heartbeat without one.

- **A board that localswim itself cannot open** makes it silent, and one that was closed does not. A closed one that has an error too gets one
  line in the log. Whether localswim ever sends that is not known.
- **An answer has 20 seconds,** and so has the beginning of the live events. A localswim that takes the connection and never answers is given up after that, and tried again.
- **After events that had no heartbeat,** a new connection has to have one before anything is reported.
- **It tries again after 0.25 seconds,** and then after twice as long each time, up to 5 seconds.
- **On Linux the token comes from the environment,** which does not change while the program runs. So after a cold start of localswim, the program MUST be started again there.

## Where the token goes

To localswim's own address alone. No proxy of the environment is used, no answer leads to another address, and neither the log nor an error shows it. Each of these has a test.

## The token on Windows

localswim documents its files in its `docs/windows-operations.md`, "The service receipt and credential files", and this crate reads them as said there. The token
is protected for Terry's Windows user, and opening it needs a call to the system, which is `unsafe` in Rust. So the library `windows-dpapi` 0.2.0 does it. All of its source was read
on 2026-12-30: it is one file, it frees what Windows gives, and it logs only which kind of protection was asked for. PowerShell could do it too, and would start a program
for each try and pass the token through a pipe.

## What localswim does, tried on 2026-12-30

- **A move into Needs Terry was reported 0.7 seconds after its command began,** and the move out of it 0.4 seconds after its command had ended. That was once each, on the OpsFloor
  board, from the development host over an SSH connection. Ten times, a card was archived or brought back, and that was reported 0.5 to 0.8 seconds after the command began.

- **What a look reads,** with 31 open boards:

  | Look | Requests | Size |
  |---|---|---|
  | **The first one** | 396: the list of boards, 31 boards, 31 lists of users, comments for 329 cards, and 4 histories | 10.8 MB |
  | **At a heartbeat, with nothing new** | 1 | 7.6 KB |
  | **After a change of a card that nobody signed, or that was archived** | 3 | 9 to 12 KB |
  | **After a change of a card that is signed or calls** | 5 | 11 to 12 KB |

- **On the laptop, beside localswim,** the first report came after 0.16 seconds. In a minute the program used 0.06 seconds of one core, and 16.6 MB of memory at most.

- **In OpsFloor on the laptop, for 6 minutes with every board idle** (at 5df5e9a): 24 reads of the list of boards, 179 KB together, and nothing else. The whole program used 0.66 seconds of one core in them, and
  25.6 MB of memory at most. Its start took 3.2 seconds of one core.

- **On the development host, over that SSH connection,** the first look took 18 seconds. The program used 0.05 seconds of one core in 80 seconds, and 74 MiB of memory at most.

- **The activity wants an end,** and takes one in the future. It wants the form `YYYY-MM-DD HH:MM:SS+00:00`.

- **A closed board answers 503,** and a wrong token 401.
