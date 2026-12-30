//! How somebody tells a drill, from another window, which sources are to be silent.
//!
//! The order goes through the guard like every other request. So whoever gives it has to be able to read the guard's secret, which this user
//! alone can.

use std::{fs, io, net::Ipv4Addr, path::Path, time::Duration};

use opsfloor_core::{description::Problem, source::SILENT_AFTER};
use opsfloor_guard::HOST;
use reqwest::{Client, StatusCode, redirect::Policy};
use serde::{Deserialize, Serialize};
use tokio::runtime::Builder;

use super::PATH;
use crate::{folders, options::PORT};

/// Much longer than an answer on this computer ever takes.
const ANSWERS_WITHIN: Duration = Duration::from_secs(10);

/// Whether one source is to be silent from now on.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Order {
    /// Its name, such as `claude-sessions@laptop`.
    pub(crate) source: String,
    pub(crate) silent: bool,
}

/// Why no order was given. None of these holds the secret.
#[derive(Debug, thiserror::Error)]
pub(crate) enum NotGiven {
    #[error(transparent)]
    NoFolder(#[from] folders::NoFolder),
    #[error("This user has not run OpsFloor at the port {port} yet, as far as this window can see")]
    NoSecret { port: u16, source: io::Error },
    #[error("The request could not be made")]
    NoRequest(#[source] io::Error),
    #[error("OpsFloor does not answer at the port {port}")]
    NoAnswer { port: u16, source: reqwest::Error },
    #[error(
        "The OpsFloor at the port {0} runs, and not for a drill. So nobody can silence its sources. To have a drill, stop it and start it \
         with --drill"
    )]
    NoDrill(u16),
    #[error(
        "The OpsFloor at the port {0} has another secret than this window knows. On Windows, an app such as Claude's has an AppData folder \
         of its own. So do this in a window like the one that OpsFloor was started in"
    )]
    Stranger(u16),
    #[error("{0}")]
    Refused(String),
}

/// Gives the orders to the `OpsFloor` that runs at this port. It does all of them or none.
pub(crate) fn give(port: u16, orders: &[Order]) -> Result<(), NotGiven> {
    let file = folders::of_the_guard(port)?.join("secret");
    let secret = fs::read_to_string(file).map_err(|source| NotGiven::NoSecret { port, source })?;
    Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(NotGiven::NoRequest)?
        .block_on(send(port, secret.trim(), orders))
}

async fn send(port: u16, secret: &str, orders: &[Order]) -> Result<(), NotGiven> {
    let no_answer = |source| NotGiven::NoAnswer { port, source };
    let client = Client::builder()
        // The secret goes to this computer alone, whatever the environment or an answer says.
        .no_proxy()
        .redirect(Policy::none())
        .timeout(ANSWERS_WITHIN)
        .build()
        .map_err(no_answer)?;
    // As the guard names itself: a browser leaves out the port that HTTP has anyway.
    let ours = if port == 80 {
        HOST.to_owned()
    } else {
        format!("{HOST}:{port}")
    };
    let answer = client
        .post(format!("http://{}:{port}{PATH}", Ipv4Addr::LOCALHOST))
        .header("host", &ours)
        .header("origin", format!("http://{ours}"))
        .header("cookie", format!("opsfloor-{port}={secret}"))
        .json(orders)
        .send()
        .await
        .map_err(no_answer)?;
    match answer.status() {
        StatusCode::NO_CONTENT => Ok(()),
        StatusCode::NOT_FOUND => Err(NotGiven::NoDrill(port)),
        StatusCode::FORBIDDEN => Err(NotGiven::Stranger(port)),
        status => Err(NotGiven::Refused(
            answer.json::<Problem>().await.map_or_else(
                |_other| format!("OpsFloor answers {status}"),
                |problem| problem.message,
            ),
        )),
    }
}

/// What came of the orders, for the person who gave them.
pub(crate) fn given(orders: &[Order]) -> String {
    let lines: Vec<_> = orders
        .iter()
        .map(|Order { source, silent }| {
            if *silent {
                format!(
                    "Silenced: {source}. OpsFloor notices it {} seconds after its last report",
                    SILENT_AFTER.as_secs()
                )
            } else {
                format!("Speaks again: {source}")
            }
        })
        .collect();
    lines.join("\n")
}

/// What to type in another window, for the person who starts a drill.
pub(crate) fn how(program: &Path, port: u16, sources: &[String]) -> String {
    let program = typed(&program.display().to_string());
    let port = if port == PORT {
        String::new()
    } else {
        format!(" --port {port}")
    };
    let mut lines = vec![
        "This is a drill, and the page says so the whole time. Each of these silences a source, from another window like this one. With --speak \
         in place of --silence, it speaks again:"
            .to_owned(),
    ];
    lines.extend(
        sources
            .iter()
            .map(|source| format!("  {program}{port} --silence {source}")),
    );
    lines.join("\n")
}

/// A program as it is typed. One with a space in its path needs quotes, and PowerShell a sign that it is to be run.
fn typed(program: &str) -> String {
    match (program.contains(' '), cfg!(windows)) {
        (false, _) => program.to_owned(),
        (true, false) => format!("'{program}'"),
        (true, true) => format!("& '{program}'"),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::how;

    #[test]
    fn what_to_type_names_each_source_and_the_port_only_when_it_is_another_one() {
        let sources = ["one@laptop".to_owned(), "two".to_owned()];
        let usual = how(Path::new("/opt/opsfloor"), 8822, &sources);
        let typed: Vec<_> = usual.lines().skip(1).collect();
        assert_eq!(
            typed,
            [
                "  /opt/opsfloor --silence one@laptop",
                "  /opt/opsfloor --silence two"
            ]
        );
        let other = how(Path::new("/opt/opsfloor"), 9000, &sources);
        assert!(
            other.contains("opsfloor --port 9000 --silence two"),
            "{other}"
        );
    }

    #[test]
    fn a_path_with_a_space_can_be_typed() {
        let text = how(Path::new("/my files/opsfloor"), 8822, &["one".to_owned()]);
        let sign = if cfg!(windows) { "& " } else { "" };
        assert!(
            text.ends_with(&format!("  {sign}'/my files/opsfloor' --silence one")),
            "{text}"
        );
    }
}
