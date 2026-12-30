//! The page, whose files are inside of the program.

use std::borrow::Cow;

use axum::{
    Router,
    http::{HeaderName, HeaderValue, header},
    routing::get,
};

use self::built::Built;

#[expect(
    clippy::same_name_method,
    reason = "The library's macro writes them, and both do the same"
)]
mod built {
    use rust_embed::RustEmbed;

    /// What the page's build made. It need not be there, so that the checks of the code do without it.
    #[derive(RustEmbed)]
    #[folder = "../../web/dist"]
    #[allow_missing = true]
    pub(super) struct Built;
}

/// The file that a browser gets at `/`.
const START: &str = "index.html";

/// The page loads only its own files, its images too, and talks only to us. An image inside of a `data:` address is refused. So text from an agent that got into the page as code would not run.
const POLICY: HeaderValue = HeaderValue::from_static(
    "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'",
);

/// The page's build gives these files a new name whenever they change.
const NEVER_CHANGES: HeaderValue = HeaderValue::from_static("public, max-age=31536000, immutable");

/// The browser asks each time, so that a new `OpsFloor` has its new page.
const ASK_AGAIN: HeaderValue = HeaderValue::from_static("no-cache");

/// One file of the page.
pub(crate) struct File {
    path: String,
    kind: &'static str,
    bytes: Cow<'static, [u8]>,
}

/// Why there is no page to show.
#[derive(Debug, Eq, PartialEq, thiserror::Error)]
pub(crate) enum NoPage {
    #[error(
        "This program was built without its page. Start it with `npm start` in OpsFloor's repository, which builds both"
    )]
    Missing,
    #[error("The page has a file of a kind that OpsFloor does not know: {0}")]
    Kind(String),
}

/// Every file of the page that is inside of the program.
pub(crate) fn files() -> Result<Vec<File>, NoPage> {
    of(Built::iter().filter_map(|name| Some((Built::get(&name)?.data, name.into_owned()))))
}

fn of(built: impl Iterator<Item = (Cow<'static, [u8]>, String)>) -> Result<Vec<File>, NoPage> {
    let files = built
        .map(|(bytes, name)| {
            let kind = kind(&name).ok_or_else(|| NoPage::Kind(name.clone()))?;
            let path = if name == START {
                "/".to_owned()
            } else {
                format!("/{name}")
            };
            Ok(File { path, kind, bytes })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if files.iter().any(|file| file.path == "/") {
        Ok(files)
    } else {
        Err(NoPage::Missing)
    }
}

/// What a browser has to know about a file. It never guesses, since the guard tells it not to.
fn kind(name: &str) -> Option<&'static str> {
    let (_, ending) = name.rsplit_once('.')?;
    Some(match ending {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/vnd.microsoft.icon",
        "woff2" => "font/woff2",
        _ => return None,
    })
}

/// Serves each file at its path. The guard lets a browser read exactly these paths without the secret.
pub(crate) fn router(files: Vec<File>) -> (Router, Vec<String>) {
    let paths = files.iter().map(|file| file.path.clone()).collect();
    let router = files.into_iter().fold(Router::new(), |router, file| {
        let File { path, kind, bytes } = file;
        let keep = if path.starts_with("/assets/") {
            NEVER_CHANGES
        } else {
            ASK_AGAIN
        };
        let headers: [(HeaderName, HeaderValue); 3] = [
            (header::CONTENT_TYPE, HeaderValue::from_static(kind)),
            (header::CACHE_CONTROL, keep),
            (header::CONTENT_SECURITY_POLICY, POLICY),
        ];
        let answer = (headers, axum::body::Bytes::from(bytes.into_owned()));
        router.route(&path, get(async move || answer.clone()))
    });
    (router, paths)
}

#[cfg(test)]
mod tests {
    use super::{NoPage, POLICY, kind, of, router};

    fn built(names: &[&str]) -> Result<Vec<String>, NoPage> {
        let files = names
            .iter()
            .map(|name| (b"Something".into(), (*name).to_owned()));
        of(files).map(|files| router(files).1)
    }

    #[test]
    fn the_start_is_at_the_root_and_the_rest_at_its_name() {
        assert_eq!(
            built(&["index.html", "assets/index-1.js"]),
            Ok(vec!["/".to_owned(), "/assets/index-1.js".to_owned()])
        );
    }

    /// The logos and the icon of the browser's tab are files of the page.
    #[test]
    fn the_page_may_show_its_own_images_and_no_others() {
        let policy = POLICY;
        let policy = policy.to_str().unwrap();
        let images = policy.split("; ").find(|rule| rule.starts_with("img-src"));
        assert_eq!(images, Some("img-src 'self'"));
        assert!(policy.starts_with("default-src 'none'"));
        for (name, wanted) in [
            ("assets/lab-1.svg", "image/svg+xml"),
            ("assets/lab-1.png", "image/png"),
            ("favicon.ico", "image/vnd.microsoft.icon"),
        ] {
            assert_eq!(kind(name), Some(wanted));
        }
    }

    #[test]
    fn a_program_without_its_page_says_so() {
        assert_eq!(built(&[]), Err(NoPage::Missing));
        assert_eq!(built(&["assets/index-1.js"]), Err(NoPage::Missing));
    }

    #[test]
    fn a_file_that_no_browser_would_understand_is_noticed() {
        let strange = "assets/index-1.strange";
        assert_eq!(
            built(&["index.html", strange]),
            Err(NoPage::Kind(strange.to_owned()))
        );
    }
}
