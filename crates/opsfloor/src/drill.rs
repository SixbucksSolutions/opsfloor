//! A drill: somebody can make a source silent on purpose, and let it speak again, without touching what it watches.
//!
//! RFC 2119 keywords; the capitals are load-bearing.
//!
//! - **Only a program that was started for a drill has any of this.** Every other one gives its sources to the API as they are, so there is
//!   nothing in it that could silence one. It MUST stay that way: a light that somebody can silence in daily use is worth nothing.
//! - **Each source gets a [`Mouth`] around it,** whatever it watches. So a source never knows of the drill, and a new one needs nothing here.
//! - **An order comes by HTTP, behind the guard,** at [`PATH`]. The same program gives it from another window ([`order`]).
//! - **Which source is silent is in the memory alone.** So a drill never outlives the program.

mod mouth;
pub(crate) mod order;

use std::sync::Arc;

use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use opsfloor_core::{description::Problem, source::Source};
use tokio::sync::watch;
use tracing::warn;

use self::{mouth::Mouth, order::Order};

/// Where an order goes. It is not a part of the API, whose description is the same with a drill and without one.
const PATH: &str = "/drill";

/// What a drill makes of the sources.
pub(crate) struct Drill {
    /// The same sources, each of which can be silenced now.
    pub(crate) sources: Vec<Box<dyn Source>>,
    /// Takes the orders. It MUST be put behind the guard.
    pub(crate) orders: Router,
    /// What the sources are called in an order.
    pub(crate) names: Vec<String>,
}

/// Silences one source, or lets it speak.
struct Switch {
    name: String,
    /// The other side is gone once the source has ended.
    silent: watch::Sender<bool>,
}

/// Makes a drill of these sources. Each of them speaks until an order comes.
pub(crate) fn of(sources: Vec<Box<dyn Source>>) -> Drill {
    let (sources, switches): (Vec<Box<dyn Source>>, Vec<_>) = sources
        .into_iter()
        .map(|source| {
            let name = source.info().id.as_str().to_owned();
            let (silent, is_silent) = watch::channel(false);
            let source: Box<dyn Source> = Box::new(Mouth::new(source, is_silent));
            (source, Switch { name, silent })
        })
        .unzip();
    let names = switches.iter().map(|switch| switch.name.clone()).collect();
    Drill {
        sources,
        orders: Router::new()
            .route(PATH, post(obey))
            .with_state(Arc::from(switches)),
        names,
    }
}

/// Does all of the orders, or none of them when one makes no sense.
async fn obey(
    State(switches): State<Arc<[Switch]>>,
    Json(orders): Json<Vec<Order>>,
) -> Result<StatusCode, (StatusCode, Json<Problem>)> {
    let found = orders
        .iter()
        .map(|order| Ok((switch(&switches, &order.source)?, order.silent)))
        .collect::<Result<Vec<_>, String>>()
        .map_err(|message| (StatusCode::BAD_REQUEST, Json(Problem { message })))?;
    for (switch, silent) in found {
        switch.silent.send_replace(silent);
        let source = &switch.name;
        if silent {
            warn!(source, "Silenced on purpose, for the drill");
        } else {
            warn!(source, "Speaks again, after a silence for the drill");
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

/// The switch of a source, or why there is none.
fn switch<'all>(switches: &'all [Switch], name: &str) -> Result<&'all Switch, String> {
    let Some(switch) = switches.iter().find(|switch| switch.name == name) else {
        let names: Vec<_> = switches.iter().map(|switch| switch.name.as_str()).collect();
        return Err(format!(
            "OpsFloor has no source {name}. It has {}",
            names.join(", ")
        ));
    };
    if switch.silent.is_closed() {
        return Err(format!(
            "The source {name} has ended by itself, so it says nothing anymore. OpsFloor's window says why"
        ));
    }
    Ok(switch)
}

#[cfg(test)]
mod tests;
