//! The one loop that listens, looks and reports. So when it hangs, it falls silent.

use std::{collections::BTreeSet, convert::Infallible, pin::pin, sync::Arc, time::Duration};

use opsfloor_core::source::{FloorClosed, Report, Reporter};
use tokio::{
    select,
    task::spawn_blocking,
    time::{Instant, sleep_until},
};
use tracing::{info, warn};

use crate::{
    Credentials,
    boards::Boards,
    client::Client,
    events::{Event, Events},
    problem::Problem,
};

/// How fast it does things. Only a test has another one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pace {
    /// After this long without a word, the live events count as dead. localswim sends a heartbeat every 15 seconds.
    pub(crate) mute_after: Duration,
    /// How long an answer may take. The largest one has 2.5 MB.
    pub(crate) answers_within: Duration,
    /// How far apart two looks are at least, so that many changes at once share one.
    pub(crate) between_looks: Duration,
    /// How long the first pause is after something failed. Each next one is twice as long.
    pub(crate) first_pause: Duration,
    /// The longest pause.
    pub(crate) longest_pause: Duration,
}

impl Pace {
    pub(crate) const REAL: Self = Self {
        mute_after: Duration::from_secs(35),
        answers_within: Duration::from_secs(20),
        between_looks: Duration::from_millis(100),
        first_pause: Duration::from_millis(250),
        longest_pause: Duration::from_secs(5),
    };
}

/// Why a connection is over.
enum Over {
    Closed,
    Lost(Problem),
}

impl From<FloorClosed> for Over {
    fn from(FloorClosed: FloorClosed) -> Self {
        Self::Closed
    }
}

impl From<Problem> for Over {
    fn from(why: Problem) -> Self {
        Self::Lost(why)
    }
}

/// Watches until nobody reads the reports.
pub(crate) async fn watch(credentials: Credentials, pace: Pace, reporter: &Reporter) {
    let mut outage = Outage::new(pace);
    let mut pulse = Pulse::default();
    loop {
        let Err(over) = connection(&credentials, pace, &mut pulse, &mut outage, reporter).await;
        let Over::Lost(why) = over else { return };
        pulse.lost(why);
        sleep_until(outage.goes_on(why)).await;
    }
}

/// One connection, from the credential to its end.
async fn connection(
    credentials: &Credentials,
    pace: Pace,
    pulse: &mut Pulse,
    outage: &mut Outage,
    reporter: &Reporter,
) -> Result<Infallible, Over> {
    let ask = Arc::clone(credentials);
    let credential = spawn_blocking(move || ask())
        .await
        .map_err(|_panic| Problem::NotThere)?
        .map_err(Problem::from)?;
    let client = Client::new(&credential, pace.answers_within)?;
    drop(credential);
    // First the events, and then the boards. So nothing is missed between the two.
    let mut events = Events::new(client.events().await?, pace.mute_after);

    let mut boards = Boards::default();
    let mut told = None;
    loop {
        let next_look = Instant::now() + pace.between_looks;
        let mut is_changed = false;
        let looked = {
            let mut look = pin!(boards.look(&client));
            loop {
                select! {
                    looked = &mut look => break looked,
                    event = events.next() => match event? {
                        Event::Change => is_changed = true,
                        event @ Event::Heartbeat => pulse.hears(event),
                    },
                }
            }
        };
        let until = match looked {
            Ok(()) if !pulse.is_awaited => {
                let cards = boards.cards();
                if told.as_ref() == Some(&cards) {
                    reporter.send(Report::Heartbeat).await?;
                } else {
                    reporter.send(Report::Cards(cards.clone())).await?;
                    told = Some(cards);
                }
                outage.ends();
                is_changed.then_some(next_look)
            }
            Ok(()) => is_changed.then_some(next_look),
            Err(why) if why.is_of_connection() => return Err(why.into()),
            Err(why) => Some(outage.goes_on(why)),
        };
        let until = if let Some(until) = until {
            until
        } else {
            pulse.hears(events.next().await?);
            next_look
        };
        // The events are read all the while, so that the end of localswim is noticed. The next look sees what they tell of.
        loop {
            select! {
                () = sleep_until(until) => break,
                event = events.next() => pulse.hears(event?),
            }
        }
    }
}

/// Whether the live events are alive.
///
/// The first look of a connection is reported at once. With events that are dead again and again, each new connection would then look
/// like a sign of life, and a change would be seen late or never. So after such a connection, a heartbeat has to come first.
#[derive(Default)]
struct Pulse {
    /// Nothing is reported until the next heartbeat.
    is_awaited: bool,
    /// Whether this connection had one.
    was_heard: bool,
}

impl Pulse {
    fn hears(&mut self, event: Event) {
        if event == Event::Heartbeat {
            *self = Self {
                is_awaited: false,
                was_heard: true,
            };
        }
    }

    /// The connection is over. One that was never made says nothing about the events.
    fn lost(&mut self, why: Problem) {
        self.is_awaited |= why == Problem::Mute || (why == Problem::Ended && !self.was_heard);
        self.was_heard = false;
    }
}

/// The time in which it cannot see. The log gets each reason once, and a word when it is over.
struct Outage {
    pace: Pace,
    pause: Duration,
    said: BTreeSet<String>,
}

impl Outage {
    const fn new(pace: Pace) -> Self {
        Self {
            pace,
            pause: pace.first_pause,
            said: BTreeSet::new(),
        }
    }

    /// When to try again.
    fn goes_on(&mut self, why: Problem) -> Instant {
        let why = why.to_string();
        if !self.said.contains(&why) {
            warn!(why, "The cards of localswim cannot be seen now");
            self.said.insert(why);
        }
        let until = Instant::now() + self.pause;
        self.pause = (self.pause * 2).min(self.pace.longest_pause);
        until
    }

    fn ends(&mut self) {
        self.pause = self.pace.first_pause;
        if !self.said.is_empty() {
            self.said.clear();
            info!("The cards of localswim can be seen again");
        }
    }
}
