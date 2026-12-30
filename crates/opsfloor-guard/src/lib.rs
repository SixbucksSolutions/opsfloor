//! The guard before the API, which lets in only `OpsFloor`'s own page.
#![cfg_attr(doc, doc = include_str!("../README.md"))]

mod files;
mod log;
mod rules;
mod secret;

use std::{
    collections::HashSet,
    io,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
};

use axum::{Router, extract::connect_info::IntoMakeServiceWithConnectInfo, middleware};

use crate::{rules::Rules, secret::Secret};

/// The name that the page has in the browser. Chromium 161 and Firefox 162 on Linux sent it to their own computer with nothing set up,
/// as tried on 2026-12-29. The name is `OpsFloor`'s alone, since a browser gives a cookie to every port of the name that set it.
pub const HOST: &str = "opsfloor.localhost";

/// Why the guard cannot stand. None of these holds the secret.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum GuardError {
    /// The system gave no random numbers.
    #[error("The system gave no random numbers for the secret")]
    Random(#[source] getrandom::Error),
    /// The secret cannot be kept, or not so that this user alone can read it.
    #[error("The guard cannot keep its files in {folder} for this user alone")]
    Files {
        /// The guard's folder.
        folder: PathBuf,
        /// What the system said.
        source: io::Error,
    },
    /// A path was named as a file of the page and is none.
    #[error("{0} is no file of the page: It has to begin with a slash, and not with /api")]
    NotOfThePage(String),
}

/// The guard. It knows the secret, and lets in who has it.
#[derive(Debug)]
pub struct Guard {
    rules: Rules,
    door: PathBuf,
}

impl Guard {
    /// Reads the secret from `folder`, or makes one, and writes the file that lets a browser in.
    ///
    /// The folder MUST be the guard's alone: it is closed to everybody but this user. The program MUST already listen on `port`, so that
    /// a second one that is started by mistake ends before it comes here.
    ///
    /// On Windows the folder MUST be in the user's `AppData\Local`, and another place is an error. Elsewhere another user could have made
    /// the folder, and then could have put a secret there or could open the folder again. It also has the rights of the folder above for
    /// a moment at each start.
    ///
    /// # Errors
    /// When the system gives no random numbers, or when the files cannot be kept for this user alone.
    pub fn new(folder: &Path, port: u16) -> Result<Self, GuardError> {
        let secret = files::secret(folder)?;
        let rules = Rules::new(port, secret);
        let door = files::door(folder, &rules.door_page())?;
        Ok(Self { rules, door })
    }

    /// The file that lets a browser in. The program opens it in Terry's browser, as a file. It holds the secret, so it MUST NOT be
    /// served, copied or logged. Its path is no secret.
    #[must_use]
    pub fn door(&self) -> &Path {
        &self.door
    }

    /// Where the page is, for a bookmark. It holds no secret.
    #[must_use]
    pub fn address(&self) -> String {
        format!("{}/", self.rules.origin())
    }

    /// Puts the guard around everything that the program serves. The answer goes to `axum::serve` as it is, so nothing can be added
    /// beside the guard afterwards.
    ///
    /// `page` names each file of the page, such as `/` and `/assets/index.js`. Those are read without the secret, since they hold
    /// nothing of Terry's. Every other path needs it, also one that `inner` does not know.
    ///
    /// # Errors
    /// When `page` names something that is no file of the page.
    pub fn around(
        mut self,
        inner: Router,
        page: impl IntoIterator<Item = String>,
    ) -> Result<IntoMakeServiceWithConnectInfo<Router, SocketAddr>, GuardError> {
        let page: HashSet<String> = page.into_iter().collect();
        if let Some(wrong) = page.iter().find(|path| !rules::may_be_page(path)) {
            return Err(GuardError::NotOfThePage(wrong.clone()));
        }
        self.rules.open(page);
        Ok(Router::new()
            .fallback_service(inner)
            .layer(middleware::from_fn_with_state(
                Arc::new(self.rules),
                rules::stand,
            ))
            .into_make_service_with_connect_info())
    }
}

/// Makes a new secret from the system's random numbers.
fn new_secret() -> Result<Secret, GuardError> {
    let mut bytes = [0; secret::BYTES];
    getrandom::fill(&mut bytes).map_err(GuardError::Random)?;
    Ok(Secret::from_bytes(bytes))
}
