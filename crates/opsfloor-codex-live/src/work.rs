//! Looks at Codex's locks whenever there is a reason to.

use std::{path::PathBuf, time::Duration};

use tokio::{
    sync::mpsc,
    task::spawn_blocking,
    time::{Instant, sleep},
};
use tracing::debug;

use crate::{
    CannotSee, LOOKS_EVERY, Report, SEES_WITHIN, SETTLES_WITHIN, SPEAKS_EVERY,
    holders::Holders,
    look::{Ask, Seen, folder, look},
    threads::Threads,
    watch::Watch,
};

/// How long it goes on looking after something changed. The news of an opening comes before the lock is taken.
const LOOKS_ON_FOR: Duration = Duration::from_secs(1);

/// Many files can change at once. One look then does for all.
const GATHERS_FOR: Duration = Duration::from_millis(5);

pub(crate) async fn watch(home: PathBuf, reports: mpsc::UnboundedSender<Report>) {
    let mut watch = Watch::new(folder(&home));
    let mut threads = Threads::default();
    let mut holders = Holders::default();
    let mut news_at = Instant::now();
    let mut spoke_at = news_at;
    let mut fails = Fails::default();
    loop {
        watch.renew(Instant::now());
        let seen = see(home.clone(), threads.whom_to_ask()).await;
        let now = Instant::now();
        let said = match seen {
            Some(Ok(seen)) => {
                if fails.are_told {
                    news_at = now;
                }
                fails = Fails::default();
                let said = threads.take(&seen, now, |process| holders.has_ended(process));
                holders.follow(&threads.holders());
                if said.is_empty()
                    && !threads.is_unsettled()
                    && now.duration_since(spoke_at) >= SPEAKS_EVERY
                {
                    vec![Report::Same]
                } else {
                    said
                }
            }
            // It says nothing about any thread, so all stay as they are.
            Some(Err(why)) => match fails.take(why, now) {
                Some(why) => {
                    threads.forget();
                    vec![Report::CannotSee(why)]
                }
                None => Vec::new(),
            },
            // The program ends.
            None => return,
        };
        for report in said {
            spoke_at = now;
            if reports.send(report).is_err() {
                return;
            }
        }
        let is_soon = threads.is_unsettled()
            || now.duration_since(news_at) < LOOKS_ON_FOR
            || (fails.since.is_some() && !fails.are_told);
        let rest = if is_soon {
            SETTLES_WITHIN
        } else if cfg!(windows) || fails.are_told || !watch.hears() || !holders.hears_all() {
            LOOKS_EVERY
        } else {
            SPEAKS_EVERY
        };
        tokio::select! {
            () = reports.closed() => return,
            () = watch.changes() => {
                sleep(GATHERS_FOR).await;
                news_at = Instant::now();
            }
            () = holders.one_ends() => news_at = Instant::now(),
            () = sleep(rest) => {}
        }
    }
}

/// Looks that were refused, one after the other. One that was not refused ends the row.
#[derive(Debug, Default)]
struct Fails {
    since: Option<Instant>,
    are_told: bool,
}

impl Fails {
    /// Takes in that a look at `now` was refused. Gives the reason back once it has lasted long enough to be told, and only then.
    fn take(&mut self, why: CannotSee, now: Instant) -> Option<CannotSee> {
        let since = *self.since.get_or_insert(now);
        if self.are_told || now.duration_since(since) < SEES_WITHIN {
            return None;
        }
        self.are_told = true;
        Some(why)
    }
}

/// Files can take long, and nothing else may wait for them. `None` when the runtime ends.
async fn see(home: PathBuf, ask: Ask) -> Option<Result<Seen, CannotSee>> {
    match spawn_blocking(move || look(&home, &ask)).await {
        Ok(seen) => Some(seen),
        Err(why) => {
            debug!(
                is_panic = why.is_panic(),
                "The look at Codex's locks broke off"
            );
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[test]
    fn a_look_that_is_refused_is_told_only_when_it_lasts() {
        let why = || CannotSee::new("Made up", &io::Error::from_raw_os_error(5));
        let start = Instant::now();
        let mut fails = Fails::default();
        assert_eq!(fails.take(why(), start), None);
        assert_eq!(fails.take(why(), start + SETTLES_WITHIN), None);
        assert_eq!(fails.take(why(), start + SEES_WITHIN), Some(why()));
        assert_eq!(fails.take(why(), start + 2 * SEES_WITHIN), None);
    }
}
