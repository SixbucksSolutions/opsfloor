# The guard before the API

RFC 2119 keywords; the capitals are load-bearing. For whoever puts the guard into the program, changes it, or tries to break in. Only OpsFloor's own
page on this computer can use the API. The guard stands around everything that the program serves, and refuses what is not named as allowed.

## What it lets in

A request has to pass all of these, in this order:

1. **It comes from this computer:** from `127.0.0.0/8` or `::1`, also when the IPv4 address is written as IPv6. A program that forgets to say
   where a request comes from lets nobody in.
2. **It is for `opsfloor.localhost:<port>`,** by that name alone. So a stranger's name that is pointed at `127.0.0.1` is refused.
3. **It comes from our own page.** An `Origin` MUST be ours, and a request that changes something MUST have one. A `Sec-Fetch-Site` MUST be
   `same-origin` or `none`. Another port is another site.
4. **It has the secret,** as a cookie.

Two things need no secret, and nothing else does:

- **The files of the page,** each by its exact path, and only to read. They hold nothing of Terry's. A link on another site can lead to the page in
  a window of its own. No other site can put it into a frame or load a part of it.
- **`POST /open`,** where the secret is in the body. It is the only place that takes the origin `null`, which a page opened as a file has.

A new path of the API is behind the guard without anybody thinking of it, also one that does not exist. A refusal is a `Problem` with status 403.
The log gets the reason alone, and nothing of the request: one line a minute for each reason, with how many were left out since the one before. So
a website cannot fill it. The program behind the guard never sees the cookie.

## How a browser gets the secret

The guard keeps two files in its folder: `secret`, and `open.html` with a form that sends itself.

1. The program opens `open.html` in the browser, as a file.
2. The form sends the secret in its body to `/open`, and the answer sets the cookie.
3. The browser goes on to the page.

- **Nobody types or pastes anything,** and no address, history, log or page of ours has the secret.
- **A bookmark of the page works,** and a page that is open during a restart goes on by itself. The cookie lasts 400 days, and each visit starts them
  again.
- **A browser that was never let in** gets a `Problem` that says what to do. A bookmark of `open.html` works too.

What the other ways would have let in:

| Way | Who else gets in |
|---|---|
| `GET /` hands out the cookie | Every program and every user of the computer, with one request |
| A code in the address that counts once | Whoever sees the address first: it is in the list of processes and in the history. A bookmark does not outlive a restart |
| **A file with a form** | Whoever can read Terry's files. That is so in every way that keeps the secret at all |

**The secret is kept over a restart, and not made new.** A new one would lock out the open page and the bookmark each time, and whoever can read the
old file can read the new one too. To make a new one, delete `secret` and start OpsFloor again. Each browser then has to be let in again.

**Why `opsfloor.localhost` and not `127.0.0.1`.** A browser gives a cookie to every port of a name. At `127.0.0.1`, each other program that Terry
opens there would get the secret: a development server, or a container with a page. Chromium 161 and Firefox 162 on Linux sent our name to their own
computer with nothing set up, as tried on 2026-12-29.

## What it does not stop

- **A program that runs as Terry** can read the secret, as it can read his other files. Every agent on the laptop is one.
- **A program of another account, or in a container, that listens on a port of this computer and gets Terry's browser to open
  `opsfloor.localhost` at that port.** The browser gives it the cookie. This was tried, and it is so. A cookie cannot be tied to a port.
- **A program that takes OpsFloor's own port while OpsFloor is not running.** An open page, a bookmark and `open.html` all bring it the secret.
- **In the last two cases the secret stays good until its file is deleted.** That is the price of keeping it. To close this, the page would have to send
  a second secret that no other port gets, from its `localStorage`. An `EventSource` cannot send one.
- **A page at another port of our name can lock a browser out.** It sets a cookie of the same name for every path, and that one takes the place of ours.
  The page then says that the browser was not let in yet. Terry opens `open.html` again, or starts OpsFloor again, and the page works.
  The program at that port has probably got the secret too, since the same request carried it there. So if Terry does not know that program, he
  deletes `secret` in OpsFloor's folder and starts OpsFloor again, which makes a new one. Tried in Chromium 161 and Firefox 162 on 2026-12-29.

## For the program

- **It MUST listen on `127.0.0.1` and on `::1`, and MUST NOT start with only one of them,** unless the computer has no `::1`. A browser can try
  either for our name, so another program that held the other one would get the cookie.
- **It MUST listen before it calls `Guard::new`.** So a second OpsFloor ends before it touches the files.
- **The guard's folder MUST be its own,** since it is closed to everybody else.
- **On Windows that folder MUST be in the user's `AppData\Local`,** and `Guard::new` refuses another place. Elsewhere another user could have made the
  folder, and then put a secret of their own there or open the folder again. It also has the rights of the folder above for a moment at each start.
- **It SHOULD open the file at `Guard::door` in the browser when a person starts it,** since that is what a refusal tells them to do.
- **It MUST NOT write headers of requests or answers to its log.**

`crates/opsfloor/src/ports.rs` listens as said here. `examples/target.rs` does it more simply: it takes every failure of `::1` at a free port for a missing one,
which is good enough for a trial alone.

## For the page

- **The page MUST NOT give an order while it loads.** A link on another site can open it in a window of its own, and it has the cookie there. So an order
  that it gives by itself would be one that the other site caused. An order MUST come from what a person does on the page.

## For the development of the page

The guard has no setting for it, and MUST NOT get one. Vite's proxy does what is needed, and the page is opened at `http://opsfloor.localhost:5173`:

- `Host` becomes `opsfloor.localhost:<port of the program>`.
- An `Origin` that is exactly `http://opsfloor.localhost:5173` becomes the program's own. Every other one MUST stay as it is, so that the guard still
  refuses it.
- The cookie goes along by itself, once `open.html` has let this browser in.

## Try to break in

```text
cargo run -p opsfloor-guard --example target -- <a folder for it alone> 8850
```

It says where its page is and which file lets a browser in. It counts the orders that got through to it, at `/api/v1/orders`. It is the same command on
Linux and on Windows, where the folder has to be in your `AppData\Local`.

## Who can read the files

- **On Linux and macOS** the folder has the rights `700` and the files `600`. When others could read the folder or the secret before, the
  guard makes a new secret. When the folder is a link, all of this is about the folder that it leads to. A secret that is a link is replaced.
- **On Windows** this user alone has a right to the folder, and the files take theirs from it. An administrator can always take it back. The guard
  does not notice whether others could read the secret before.

## What was tried in a browser

On 2026-12-29, on Linux, with the example, in Chromium 161.0.8219.4 and Firefox 162.0.1, both without a window:

| What | Result in both |
|---|---|
| Open `open.html` | The page comes, and its list, its stream and its order all work |
| Restart the program with the page open | The stream comes back by itself |
| Open the address like a bookmark | It works |
| From `stranger.example`, `localhost`, `127.0.0.1` and `opsfloor.localhost`, each at another port: `fetch` in three forms, an image, a script, a frame, a form, an `EventSource`, a WebSocket, a link to the API | Each is refused, and no order got through |
| `stranger.example`, pointed at `127.0.0.1`, at the program's port | Refused |
| `opsfloor.localhost` at another port sets a cookie of our name | The page is refused until `open.html` is opened again, and then works |
| Which of those four sites gets the cookie | Only `opsfloor.localhost` at the other port |
| The page through Vite 8.4.6, as above | It works, and a stranger is refused there too |

Not tried: a browser on Windows or macOS, and Safari.
