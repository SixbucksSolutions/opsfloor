//! The program that Terry starts. It holds the page, the API, the guard and every source.
//!
//! RFC 2119 keywords; the capitals are load-bearing.
//!
//! What happens at its start, in this order, and nothing may change places:
//!
//! 1. It takes the port on this computer's own addresses ([`ports`]). So a second one ends before it touches a file.
//! 2. It makes the guard, which keeps its files in a folder for this port alone ([`folders`]).
//! 3. It starts the sources and the API, and puts the guard around everything, the page too ([`page`]).
//! 4. It lets the browser in ([`browser`]).
//!
//! With `--silence` or `--speak` it starts nothing. It tells the one that runs already, which has to be a [`drill`].
//!
//! At its end it gives the pages a moment, drops their connections, and then waits for the sources, each with a limit.

mod browser;
mod drill;
mod folders;
mod options;
mod page;
mod ports;
mod say;

use std::{env, error::Error, io, panic, path::Path, process::ExitCode, time::Duration};

use axum::{Router, extract::connect_info::IntoMakeServiceWithConnectInfo};
use opsfloor_api::Ending;
use opsfloor_claude_details::ClaudeDetails;
use opsfloor_claude_sessions::ClaudeSessions;
use opsfloor_codex::read;
use opsfloor_codex_hook::Notes;
use opsfloor_codex_threads::CodexThreads;
use opsfloor_core::{
    place::{SiteId, SiteKind},
    source::{Source, SourceSite},
};
use opsfloor_guard::Guard;
use opsfloor_localswim::Localswim;
use tokio::{net::TcpListener, runtime::Builder, sync::watch, task::JoinSet, time::timeout};
use tracing::warn;
use tracing_subscriber::EnvFilter;

use crate::{
    drill::order::{self, Order},
    options::{Asked, Options},
    say::{Clock, say, say_wrong},
};

/// How many threads serve the pages. Without a number, Tokio starts one for each core, and each takes 2 MB before it has done anything.
///
/// One would do: with three open pages, 500 answers took as long with one as with two, four or 32 (0.06 ms the middle one, 0.12 ms the longest, on
/// 2026-12-30). The second is for the day when something holds the first one, such as a window that takes no more output.
///
/// No source runs here. Each has a thread of its own, and reads files on further ones that come and go (`opsfloor-api`).
const THREADS: usize = 2;

/// How long an answer that is on its way has at the end. An open page never ends by itself, so with one it always takes this long.
const LAST_ANSWERS: Duration = Duration::from_millis(500);

/// How long the sources have at the end. One that hangs is left behind after a second, so this is reached only by a mistake of ours.
const LAST_REPORTS: Duration = Duration::from_secs(3);

/// The guard around everything, for each address that the program listens on.
type Service = IntoMakeServiceWithConnectInfo<Router, std::net::SocketAddr>;

fn main() -> ExitCode {
    panic::set_hook(Box::new(|panic| say_wrong(&say::of_a_panic(panic))));
    let options = match options::read(env::args_os().skip(1)) {
        Ok(Asked::Start(options)) => options,
        Ok(Asked::Tell(port, orders)) => return tell(port, &orders),
        Ok(Asked::Help) => {
            say(options::HELP);
            return ExitCode::SUCCESS;
        }
        Err(why) => {
            say_wrong(&format!("{why}\n\n{}", options::HELP));
            return ExitCode::from(2);
        }
    };
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with_timer(Clock)
        .with_target(false)
        // Not every terminal of Windows understands colors.
        .with_ansi(false)
        .with_writer(io::stderr)
        .init();
    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            say_wrong(&format!("OpsFloor cannot run. {}", say::with_causes(&*why)));
            ExitCode::FAILURE
        }
    }
}

/// Tells the `OpsFloor` that runs already, and says how that went.
fn tell(port: u16, orders: &[Order]) -> ExitCode {
    match order::give(port, orders) {
        Ok(()) => {
            say(&order::given(orders));
            ExitCode::SUCCESS
        }
        Err(why) => {
            say_wrong(&say::with_causes(&why));
            ExitCode::FAILURE
        }
    }
}

/// Runs until somebody ends it.
fn run(options: &Options) -> Result<(), Box<dyn Error>> {
    let runtime = Builder::new_multi_thread()
        .worker_threads(THREADS)
        .enable_all()
        .build()?;
    let ended = runtime.block_on(serve(options));
    // Whatever connection is still open goes with the runtime. Only then do the loop and the sources hear that it is over.
    runtime.shutdown_background();
    let ending = ended?;
    if ending.wait(LAST_REPORTS).is_err() {
        warn!("The sources did not end in time, and are left behind");
    }
    say("OpsFloor has ended.");
    Ok(())
}

/// Serves until somebody ends it, and gives what is left to wait for.
async fn serve(options: &Options) -> Result<Ending, Box<dyn Error>> {
    let port = options.port;
    let page = page::files()?;
    let listeners = ports::take(port).await?;
    let guard = Guard::new(&folders::of_the_guard(port)?, port)?;
    let door = folders::real(guard.door())?;
    let address = guard.address();

    let claude = folders::of_claude()?;
    let codex = folders::of_codex()?;
    let (pages, paths) = page::router(page);
    let (api, ending, sources) = if options.is_drill {
        let drill = drill::of(sources(&claude, &codex));
        let (api, ending) = opsfloor_api::start_drill(drill.sources);
        (api.merge(drill.orders), ending, drill.names)
    } else {
        // Nothing stands between the sources and the API, so nothing can silence one.
        let (api, ending) = opsfloor_api::start(sources(&claude, &codex));
        (api, ending, Vec::new())
    };
    let service = guard.around(api.merge(pages), paths)?;

    let stop = told_to_stop()?;
    let (ends, end) = watch::channel(());
    let mut servers = JoinSet::new();
    for listener in listeners {
        servers.spawn(serve_one(listener, service.clone(), end.clone()));
    }

    let mut lines = vec![
        "OpsFloor runs. Stop it with Ctrl+C in this window.".to_owned(),
        format!("The page:                {address}"),
        format!("Lets a browser in:       {}", door.display()),
        "Each browser has to be let in once. If the page opens in another one than you want, open that file in yours.".to_owned(),
    ];
    if folders::is_an_apps_own(&door) {
        lines.push(
            "This folder is an app's private copy of AppData, since that app started OpsFloor. A start from Windows' own terminal has \
             another one, and another secret."
                .to_owned(),
        );
    }
    if !claude.is_dir() {
        // The page says that this computer does not report, and cannot say why.
        lines.push(format!(
            "Claude Code has no folder at {}. So OpsFloor sees none of its agents until there is one. If yours is elsewhere, name it in \
             CLAUDE_CONFIG_DIR and start OpsFloor again.",
            claude.display()
        ));
    }
    if !codex.is_dir() {
        // Many a computer has no Codex, and the page is right to be calm then. But a wrong name would look the same.
        lines.push(format!(
            "Codex has no folder at {}. If you use Codex, name its folder in CODEX_HOME and start OpsFloor again.",
            codex.display()
        ));
    }
    if options.is_drill {
        lines.push(order::how(&env::current_exe()?, port, &sources));
    }
    say(&lines.join("\n"));
    if options.opens_browser
        && let Err(why) = browser::open(&door)
    {
        say_wrong(&format!(
            "The browser could not be opened, so open that file yourself: {why}"
        ));
    }

    let failed = tokio::select! {
        () = stop => None,
        // Nobody told it to end, so it is a mistake.
        ended = servers.join_next() => ended,
    };
    drop(ends);
    let all = async { while servers.join_next().await.is_some() {} };
    // With an open page it takes the whole time. That is no mistake, and the page finds back by itself.
    drop(timeout(LAST_ANSWERS, all).await);
    match failed {
        None => Ok(ending),
        Some(Ok(Err(why))) => Err(why.into()),
        Some(Err(why)) => Err(why.into()),
        Some(Ok(Ok(()))) => Err("The server ended by itself".into()),
    }
}

/// Serves on one address, until the other side of `end` is gone.
async fn serve_one(
    listener: TcpListener,
    service: Service,
    mut end: watch::Receiver<()>,
) -> io::Result<()> {
    axum::serve(listener, service)
        .with_graceful_shutdown(async move {
            // Nothing is ever sent, so it fails at the end.
            drop(end.changed().await);
        })
        .await
}

/// Both readers of what Claude Code writes on this computer, the one of what Codex writes, and the one of the cards. A computer without Codex has no
/// agents of it, and that is no silence. The last one needs no localswim to be there: until it is, the light says that it cannot tell.
fn sources(claude: &Path, codex: &Path) -> Vec<Box<dyn Source>> {
    let site = SourceSite {
        id: SiteId::new("laptop"),
        kind: SiteKind::Laptop,
        name: "Laptop".to_owned(),
    };
    vec![
        Box::new(ClaudeSessions::new(site.clone(), claude)),
        Box::new(ClaudeDetails::new(claude.to_owned(), site.clone())),
        Box::new(CodexThreads::new(
            site,
            codex,
            Notes::of_this_user(),
            Box::new(read::open),
        )),
        Box::new(Localswim::new()),
    ]
}

/// Ends when somebody presses Ctrl+C, or closes the window.
#[cfg(windows)]
fn told_to_stop() -> io::Result<impl Future<Output = ()>> {
    use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close};

    let (mut pressed, mut broken, mut closed) = (ctrl_c()?, ctrl_break()?, ctrl_close()?);
    Ok(async move {
        tokio::select! {
            _ = pressed.recv() => {}
            _ = broken.recv() => {}
            _ = closed.recv() => {}
        }
    })
}

/// Ends when somebody presses Ctrl+C, closes the window, or stops the program.
#[cfg(unix)]
fn told_to_stop() -> io::Result<impl Future<Output = ()>> {
    use tokio::signal::unix::{SignalKind, signal};

    let mut pressed = signal(SignalKind::interrupt())?;
    let mut closed = signal(SignalKind::hangup())?;
    let mut stopped = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = pressed.recv() => {}
            _ = closed.recv() => {}
            _ = stopped.recv() => {}
        }
    })
}
