//! Who is let in, and what the others are told.

use std::{
    collections::HashSet,
    net::SocketAddr,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use axum::{
    Json,
    body::to_bytes,
    extract::{ConnectInfo, Request, State},
    http::{
        HeaderMap, HeaderName, HeaderValue, Method, StatusCode,
        header::{
            CACHE_CONTROL, CONTENT_SECURITY_POLICY, COOKIE, HOST as HOST_HEADER, LOCATION, ORIGIN,
            SET_COOKIE, X_CONTENT_TYPE_OPTIONS, X_FRAME_OPTIONS,
        },
    },
    middleware::Next,
    response::{IntoResponse as _, Response},
};
use opsfloor_core::description::Problem;

use tokio::time::timeout;

use crate::{HOST, log::Lines, secret::Secret};

/// Where the door's file sends the secret.
const DOOR: &str = "/open";
/// The name of the form's one field, with the sign that follows it.
const FIELD: &[u8] = b"secret=";
/// More than the form ever has.
const FORM_LIMIT: usize = 256;
/// More time than a form on this machine ever takes.
const FORM_TIME: Duration = Duration::from_secs(5);
/// 400 days, the longest that Chrome keeps a cookie. Each visit starts them again.
const COOKIE_SECONDS: u32 = 400 * 24 * 60 * 60;

const FETCH_SITE: HeaderName = HeaderName::from_static("sec-fetch-site");
const FETCH_MODE: HeaderName = HeaderName::from_static("sec-fetch-mode");
const FETCH_DEST: HeaderName = HeaderName::from_static("sec-fetch-dest");

/// What every answer says to the browser: no other site puts it into a frame, loads it as a part of itself, or holds on to its window.
/// Each takes the place of what the program said, since a browser does not keep to one that is there twice.
const FOR_THE_BROWSER: [(HeaderName, HeaderValue); 4] = [
    (X_FRAME_OPTIONS, HeaderValue::from_static("DENY")),
    (X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
    (
        HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    ),
    (
        HeaderName::from_static("cross-origin-opener-policy"),
        HeaderValue::from_static("same-origin"),
    ),
];

/// This one is added to what the program says. A browser keeps to all of them, so the page can have rules of its own.
const NO_FRAME: HeaderValue = HeaderValue::from_static("frame-ancestors 'none'");

/// Why a request is refused. This name alone goes to the log.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Refusal {
    AnotherMachine,
    WrongHost,
    AnotherSite,
    NoSecret,
}

/// What a request that is let in gets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Way {
    /// The program answers it.
    In,
    /// The program answers it, and the browser keeps its cookie for longer.
    InAndRenew,
    /// The body has to have the secret.
    Door,
}

/// Everything that the guard compares a request with.
#[derive(Debug)]
pub(crate) struct Rules {
    /// Name and port, such as `opsfloor.localhost:8822`.
    host: String,
    /// The name of the cookie. It has the port, since a browser would mix up those of two programs otherwise.
    cookie: String,
    secret: Secret,
    page: HashSet<String>,
    lines: Mutex<Lines<Refusal>>,
}

/// Whether a path can be a file of the page. The API never is.
pub(crate) fn may_be_page(path: &str) -> bool {
    path.starts_with('/') && path != "/api" && !path.starts_with("/api/")
}

/// Stands before the program, and lets through what the rules name.
pub(crate) async fn stand(
    State(rules): State<Arc<Rules>>,
    mut request: Request,
    next: Next,
) -> Response {
    let mut response = match rules.way(&request) {
        Ok(Way::Door) => rules.door(request).await,
        Ok(way) => {
            // Whoever answers never sees the secret, and so cannot log it.
            request.headers_mut().remove(COOKIE);
            let mut response = next.run(request).await;
            if way == Way::InAndRenew {
                rules.give_cookie(&mut response);
            }
            response
        }
        Err(refusal) => rules.refuse(refusal),
    };
    let headers = response.headers_mut();
    for (name, value) in FOR_THE_BROWSER {
        headers.insert(name, value);
    }
    headers.append(CONTENT_SECURITY_POLICY, NO_FRAME);
    response
}

impl Rules {
    pub(crate) fn new(port: u16, secret: Secret) -> Self {
        Self {
            // A browser leaves out the port that HTTP has anyway.
            host: if port == 80 {
                HOST.to_owned()
            } else {
                format!("{HOST}:{port}")
            },
            cookie: format!("opsfloor-{port}"),
            secret,
            page: HashSet::new(),
            lines: Mutex::default(),
        }
    }

    pub(crate) fn open(&mut self, page: HashSet<String>) {
        self.page = page;
    }

    pub(crate) fn origin(&self) -> String {
        format!("http://{}", self.host)
    }

    /// The door's file: a form that sends itself. The secret is in the body, so it gets into no address, history or log.
    pub(crate) fn door_page(&self) -> String {
        format!(
            r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <title>OpsFloor</title>
  </head>
  <body>
    <!-- This file lets a browser use OpsFloor. Whoever has it can do so too, so it is for you alone. -->
    <form method="post" action="{origin}{DOOR}">
      <input type="hidden" name="secret" value="{secret}" />
      <button>Open OpsFloor</button>
    </form>
    <script>
      document.forms[0].submit();
    </script>
  </body>
</html>
"#,
            origin = self.origin(),
            secret = self.secret.reveal(),
        )
    }

    /// Decides about a request. What is not named here is refused.
    fn way(&self, request: &Request) -> Result<Way, Refusal> {
        let headers = request.headers();
        let path = request.uri().path();
        let reads = matches!(*request.method(), Method::GET | Method::HEAD);

        if !from_this_machine(request) {
            return Err(Refusal::AnotherMachine);
        }
        if !self.names_us(request) {
            return Err(Refusal::WrongHost);
        }

        let origin = single(headers, &ORIGIN).map_err(|Twice| Refusal::AnotherSite)?;
        if *request.method() == Method::POST && path == DOOR {
            // A page that was opened as a file has the origin "null". So can another site, which does not know the secret.
            return match origin {
                Some(b"null") => Ok(Way::Door),
                Some(origin) if self.is_our_origin(origin) => Ok(Way::Door),
                _ => Err(Refusal::AnotherSite),
            };
        }
        match origin {
            Some(origin) if self.is_our_origin(origin) => {}
            // A browser leaves it out only where a request reads. So one that changes something has to say where it is from.
            None if reads => {}
            _ => return Err(Refusal::AnotherSite),
        }

        let is_page = reads && self.page.contains(path);
        match single(headers, &FETCH_SITE).map_err(|Twice| Refusal::AnotherSite)? {
            // Our own page, an address that Terry typed or has as a bookmark, or a program that is no browser.
            Some(b"same-origin" | b"none") | None => {}
            // A link on another site MAY lead to the page. It gets a window of its own, and the other site cannot look into it.
            Some(_) if is_page && opens_a_window(headers) => {}
            Some(_) => return Err(Refusal::AnotherSite),
        }

        let knows = self.knows_the_secret(headers);
        match (is_page, knows) {
            (true, true) if path == "/" => Ok(Way::InAndRenew),
            (true, _) | (_, true) => Ok(Way::In),
            (false, false) => Err(Refusal::NoSecret),
        }
    }

    /// Every name that the request gives to where it goes has to be ours, and there has to be one. So a stranger's name that is pointed
    /// at this machine is refused.
    fn names_us(&self, request: &Request) -> bool {
        let is_ours = |name: &[u8]| name.eq_ignore_ascii_case(self.host.as_bytes());
        let in_address = request.uri().authority();
        let in_header = single(request.headers(), &HOST_HEADER);
        in_address.is_none_or(|name| is_ours(name.as_str().as_bytes()))
            && match in_header {
                Ok(Some(name)) => is_ours(name),
                Ok(None) => in_address.is_some(),
                Err(Twice) => false,
            }
    }

    fn is_our_origin(&self, origin: &[u8]) -> bool {
        origin == self.origin().as_bytes()
    }

    /// Whether one of the cookies is right. There can be several of our name, when a program at another port of our name set one for a
    /// path. One that it sets for every path takes the place of ours, and then the browser has to be let in again.
    fn knows_the_secret(&self, headers: &HeaderMap) -> bool {
        headers
            .get_all(COOKIE)
            .iter()
            .flat_map(|header| header.as_bytes().split(|byte| *byte == b';'))
            .filter_map(|cookie| {
                cookie
                    .trim_ascii()
                    .strip_prefix(self.cookie.as_bytes())?
                    .strip_prefix(b"=")
            })
            .any(|value| self.secret.is(value))
    }

    /// Lets a browser in that brings the secret, and sends it on to the page.
    async fn door(&self, request: Request) -> Response {
        let form = timeout(FORM_TIME, to_bytes(request.into_body(), FORM_LIMIT)).await;
        let knows = matches!(form, Ok(Ok(form)) if form
            .strip_prefix(FIELD)
            .is_some_and(|value| self.secret.is(value)));
        if !knows {
            return self.refuse(Refusal::NoSecret);
        }
        let mut response = StatusCode::SEE_OTHER.into_response();
        response
            .headers_mut()
            .insert(LOCATION, HeaderValue::from_static("/"));
        self.give_cookie(&mut response);
        response
    }

    fn give_cookie(&self, response: &mut Response) {
        let cookie = format!(
            "{}={}; Path=/; Max-Age={COOKIE_SECONDS}; HttpOnly; SameSite=Strict",
            self.cookie,
            self.secret.reveal()
        );
        // It is made of letters and digits, so it always is a header.
        if let Ok(mut value) = HeaderValue::from_str(&cookie) {
            // Then no log shows it that prints an answer's headers.
            value.set_sensitive(true);
            response.headers_mut().append(SET_COOKIE, value);
            // Then the browser does not keep it a second time, with its copies of answers.
            response
                .headers_mut()
                .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        }
    }

    fn refuse(&self, refusal: Refusal) -> Response {
        let line = self
            .lines
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .next(refusal, Instant::now());
        if let Some(left_out) = line {
            // Nothing of the request, since a stranger wrote it.
            tracing::warn!(reason = ?refusal, left_out, "Refused a request");
        }
        let message = match refusal {
            Refusal::AnotherMachine => {
                "Only the computer that OpsFloor runs on can use it.".to_owned()
            }
            Refusal::WrongHost => format!("OpsFloor is at {}/ and nowhere else.", self.origin()),
            Refusal::AnotherSite => {
                format!("Only OpsFloor's own page can do this. It is at {}/", self.origin())
            }
            Refusal::NoSecret => "This browser was not let in yet. Start OpsFloor again, or open the file open.html in OpsFloor's folder."
                .to_owned(),
        };
        (StatusCode::FORBIDDEN, Json(Problem { message })).into_response()
    }
}

/// Whether the other end of the connection is on this machine. Without its address nobody is let in: the program is put together wrong.
fn from_this_machine(request: &Request) -> bool {
    request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .is_some_and(|ConnectInfo(peer)| peer.ip().to_canonical().is_loopback())
}

/// A header is there more than once, so nobody knows which one counts.
#[derive(Clone, Copy, Debug)]
struct Twice;

/// The one value of a header, if it is there.
fn single<'headers>(
    headers: &'headers HeaderMap,
    name: &HeaderName,
) -> Result<Option<&'headers [u8]>, Twice> {
    let mut all = headers.get_all(name).iter();
    let first = all.next().map(HeaderValue::as_bytes);
    all.next().map_or(Ok(first), |_second| Err(Twice))
}

/// Whether the browser opens a whole page with it, and not a frame or a part of another page.
fn opens_a_window(headers: &HeaderMap) -> bool {
    matches!(single(headers, &FETCH_MODE), Ok(Some(b"navigate")))
        && matches!(single(headers, &FETCH_DEST), Ok(Some(b"document")))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::{
        Router,
        body::Body,
        http::{Request, StatusCode},
        middleware::from_fn_with_state,
    };
    use tower::ServiceExt as _;

    use super::{Rules, stand};
    use crate::secret::{BYTES, Secret};

    #[tokio::test]
    async fn nobody_is_let_in_when_the_program_does_not_say_who_asks() {
        let rules = Rules::new(8822, Secret::from_bytes([7; BYTES]));
        let request = Request::builder()
            .uri("/api/v1/agents")
            .header("host", "opsfloor.localhost:8822")
            .header("cookie", format!("opsfloor-8822={}", rules.secret.reveal()))
            .body(Body::empty())
            .unwrap();
        let app = Router::new()
            .fallback(async || "Got through")
            .layer(from_fn_with_state(Arc::new(rules), stand));
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
}
