//! What `#0050` promises: each kind of stranger is refused, and `OpsFloor`'s own page is let in.

#![expect(
    clippy::unwrap_used,
    reason = "A test stops at a surprise. Clippy knows that of the tests, and not of what they share"
)]

use std::{
    fs, io,
    net::{Ipv4Addr, SocketAddr},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use axum::{
    Router,
    body::Body,
    extract::connect_info::IntoMakeServiceWithConnectInfo,
    http::{HeaderMap, Method, Request, Response, StatusCode},
    routing::{any, get},
};
use futures::StreamExt as _;
use http_body_util::BodyExt as _;
use opsfloor_guard::{Guard, GuardError};
use tempfile::TempDir;
use tower::{Service as _, ServiceExt as _};

const PORT: u16 = 8822;
const OURS: &str = "opsfloor.localhost:8822";
const OUR_ORIGIN: &str = "http://opsfloor.localhost:8822";
const TERRY: &str = "127.0.0.1:50000";

/// A program behind the guard. It counts what got through to it.
struct Program {
    /// It is there as long as the program is.
    _folder: TempDir,
    service: IntoMakeServiceWithConnectInfo<Router, SocketAddr>,
    /// As whoever can read Terry's files gets it.
    secret: String,
    reached: Arc<AtomicU64>,
}

impl Program {
    fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let reached = Arc::new(AtomicU64::new(0));
        let count = Arc::clone(&reached);
        // It answers with the headers that it was given, so a test sees what the guard passes on.
        let api = any(async move |headers: HeaderMap| {
            count.fetch_add(1, Ordering::SeqCst);
            format!("{headers:?}")
        });
        let app = Router::new()
            .route("/", get(async || "The page"))
            .route("/api/v1/agents", api);
        let guard = Guard::new(folder.path(), PORT).unwrap();
        Self {
            secret: secret_in(folder.path()),
            service: guard.around(app, ["/".to_owned()]).unwrap(),
            _folder: folder,
            reached,
        }
    }

    fn cookie(&self) -> String {
        format!("opsfloor-8822={}", self.secret)
    }

    async fn ask_from(&self, peer: &str, request: Request<Body>) -> Response<Body> {
        let peer: SocketAddr = peer.parse().unwrap();
        let connection = self.service.clone().call(peer).await.unwrap();
        connection.oneshot(request).await.unwrap()
    }

    async fn ask(&self, request: Request<Body>) -> Response<Body> {
        self.ask_from(TERRY, request).await
    }

    fn reached(&self) -> u64 {
        self.reached.load(Ordering::SeqCst)
    }
}

fn secret_in(folder: &Path) -> String {
    fs::read_to_string(folder.join("secret")).unwrap()
}

/// The secret after `OpsFloor` was started again.
fn after_a_restart(folder: &Path) -> String {
    drop(Guard::new(folder, PORT).unwrap());
    secret_in(folder)
}

/// A request with these headers. The Host is ours, unless one is named.
fn request(method: Method, path: &str, headers: &[(&str, &str)]) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(path);
    if !headers.iter().any(|(name, _)| *name == "host") {
        builder = builder.header("host", OURS);
    }
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    builder.body(Body::empty()).unwrap()
}

/// A request for the API with the right secret, and with these headers beside it.
fn with_secret(
    program: &Program,
    method: Method,
    headers: &[(&'static str, &'static str)],
) -> Request<Body> {
    let mut request = request(method, "/api/v1/agents", headers);
    request
        .headers_mut()
        .insert("cookie", program.cookie().parse().unwrap());
    request
}

fn door(origin: Option<&str>, body: String) -> Request<Body> {
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri("/open")
        .header("host", OURS)
        .header("sec-fetch-site", "cross-site")
        .header("content-type", "application/x-www-form-urlencoded");
    if let Some(origin) = origin {
        builder = builder.header("origin", origin);
    }
    builder.body(Body::from(body)).unwrap()
}

async fn text(response: Response<Body>) -> String {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// Shows that the guard refused, that it says why as a `Problem`, and that it gives nothing away.
async fn is_refused(program: &Program, response: Response<Body>, says: &str) {
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert!(!response.headers().contains_key("set-cookie"));
    assert!(
        !response
            .headers()
            .contains_key("access-control-allow-origin")
    );
    let body = text(response).await;
    let problem: serde_json::Value = serde_json::from_str(&body).unwrap();
    let message = problem.get("message").unwrap().as_str().unwrap();
    assert!(message.contains(says), "It says: {message}");
    assert!(!body.contains(&program.secret));
    assert_eq!(program.reached(), 0, "It got through to the program");
}

#[tokio::test]
async fn our_own_page_is_let_in() {
    let program = Program::new();
    // What a browser sends for a fetch and for an EventSource of our page, and for an order.
    let reads = with_secret(
        &program,
        Method::GET,
        &[
            ("sec-fetch-site", "same-origin"),
            ("sec-fetch-mode", "cors"),
        ],
    );
    let order = with_secret(
        &program,
        Method::POST,
        &[("sec-fetch-site", "same-origin"), ("origin", OUR_ORIGIN)],
    );
    for (count, request) in [(1, reads), (2, order)] {
        assert_eq!(program.ask(request).await.status(), StatusCode::OK);
        assert_eq!(program.reached(), count);
    }
}

#[tokio::test]
async fn the_page_comes_without_the_secret_and_a_link_leads_to_it() {
    let program = Program::new();
    for headers in [
        vec![],
        vec![("sec-fetch-site", "none")],
        vec![
            ("sec-fetch-site", "cross-site"),
            ("sec-fetch-mode", "navigate"),
            ("sec-fetch-dest", "document"),
        ],
    ] {
        let response = program.ask(request(Method::GET, "/", &headers)).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert!(!response.headers().contains_key("set-cookie"));
        assert_eq!(response.headers()["x-frame-options"], "DENY");
        assert_eq!(text(response).await, "The page");
    }
}

#[tokio::test]
async fn another_site_in_the_same_browser_is_refused_even_with_the_cookie() {
    let program = Program::new();
    // The cookie would not be sent from most of these. The guard does not rely on that.
    let stranger = ("origin", "https://stranger.example");
    let attempts: [(Method, &[(&str, &str)]); 12] = [
        // A fetch, and the question that a browser asks before some of them.
        (Method::GET, &[stranger, ("sec-fetch-site", "cross-site")]),
        (Method::OPTIONS, &[stranger]),
        // A form, also from a frame that hides where it is from.
        (
            Method::POST,
            &[
                stranger,
                ("content-type", "application/x-www-form-urlencoded"),
            ],
        ),
        (Method::POST, &[("origin", "null")]),
        // An image or a script. A browser names no origin for those.
        (
            Method::GET,
            &[
                ("sec-fetch-site", "cross-site"),
                ("sec-fetch-dest", "image"),
            ],
        ),
        // A link to the API. Only the page may be opened so.
        (
            Method::GET,
            &[
                ("sec-fetch-site", "cross-site"),
                ("sec-fetch-mode", "navigate"),
                ("sec-fetch-dest", "document"),
            ],
        ),
        // A WebSocket.
        (
            Method::GET,
            &[
                stranger,
                ("connection", "upgrade"),
                ("upgrade", "websocket"),
            ],
        ),
        // Another port of our own name. The browser sends the cookie there and back.
        (Method::GET, &[("sec-fetch-site", "same-site")]),
        (
            Method::POST,
            &[("origin", "http://opsfloor.localhost:9999")],
        ),
        // An order that does not say where it is from.
        (Method::POST, &[]),
        // Two origins or two sites, of which one is ours.
        (Method::GET, &[("origin", OUR_ORIGIN), stranger]),
        (
            Method::GET,
            &[
                ("sec-fetch-site", "same-origin"),
                ("sec-fetch-site", "cross-site"),
            ],
        ),
    ];
    for (method, headers) in attempts {
        let response = program.ask(with_secret(&program, method, headers)).await;
        is_refused(&program, response, "own page").await;
    }
}

#[tokio::test]
async fn another_site_cannot_put_the_page_into_a_frame_or_load_it_as_a_script() {
    let program = Program::new();
    for (mode, destination) in [
        ("navigate", "iframe"),
        ("no-cors", "script"),
        ("no-cors", "image"),
        ("cors", "empty"),
        // No browser sends these two. A window needs both of its marks.
        ("navigate", "script"),
        ("no-cors", "document"),
    ] {
        let headers = [
            ("sec-fetch-site", "cross-site"),
            ("sec-fetch-mode", mode),
            ("sec-fetch-dest", destination),
        ];
        let response = program.ask(request(Method::GET, "/", &headers)).await;
        is_refused(&program, response, "own page").await;
    }
}

#[tokio::test]
async fn a_name_that_is_pointed_at_this_machine_is_refused() {
    let program = Program::new();
    for host in [
        "stranger.example:8822",
        "opsfloor.localhost.stranger.example:8822",
        "stranger.opsfloor.localhost:8822",
        "opsfloor.localhost:9999",
        "opsfloor.localhost:88220",
        "opsfloor.localhost",
        "localhost:8822",
        "127.0.0.1:8822",
        "",
    ] {
        let mut asked = with_secret(&program, Method::GET, &[]);
        asked.headers_mut().insert("host", host.parse().unwrap());
        is_refused(&program, program.ask(asked).await, "nowhere else").await;

        // Not even the page itself, which has no secret.
        let page = request(Method::GET, "/", &[("host", host)]);
        is_refused(&program, program.ask(page).await, "nowhere else").await;
    }
}

#[tokio::test]
async fn our_name_is_ours_in_capitals_too() {
    let program = Program::new();
    let asked = request(Method::GET, "/", &[("host", "OpsFloor.LocalHost:8822")]);
    assert_eq!(program.ask(asked).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn every_answer_tells_the_browser_to_keep_other_sites_out() {
    // The program says something else about each, and has one rule of its own that has to stay.
    let own = [
        ("x-frame-options", "SAMEORIGIN"),
        ("x-content-type-options", "other"),
        ("cross-origin-resource-policy", "cross-origin"),
        ("cross-origin-opener-policy", "unsafe-none"),
        ("content-security-policy", "default-src 'self'"),
    ];
    let folder = TempDir::new().unwrap();
    let app = Router::new().route("/", get(async move || (own, "The page")));
    let guard = Guard::new(folder.path(), PORT).unwrap();
    let mut service = guard.around(app, ["/".to_owned()]).unwrap();
    for (path, own_policy) in [("/", Some("default-src 'self'")), ("/api/v1/agents", None)] {
        let peer: SocketAddr = TERRY.parse().unwrap();
        let connection = service.call(peer).await.unwrap();
        let asked = request(Method::GET, path, &[]);
        let response = connection.oneshot(asked).await.unwrap();
        for (name, value) in [
            ("x-frame-options", "DENY"),
            ("x-content-type-options", "nosniff"),
            ("cross-origin-resource-policy", "same-origin"),
            ("cross-origin-opener-policy", "same-origin"),
        ] {
            let said: Vec<_> = response.headers().get_all(name).iter().collect();
            assert_eq!(said, [value], "{name} of {path}");
        }
        let policies: Vec<_> = response
            .headers()
            .get_all("content-security-policy")
            .iter()
            .map(|policy| policy.to_str().unwrap())
            .collect();
        let expected: Vec<_> = own_policy
            .into_iter()
            .chain(["frame-ancestors 'none'"])
            .collect();
        assert_eq!(policies, expected);
    }
}

#[tokio::test]
async fn a_request_that_names_two_places_or_none_is_refused() {
    let program = Program::new();
    let mut twice = with_secret(&program, Method::GET, &[]);
    twice
        .headers_mut()
        .append("host", "stranger.example:8822".parse().unwrap());
    let mut never = with_secret(&program, Method::GET, &[]);
    never.headers_mut().remove("host");
    let mut in_the_address = with_secret(&program, Method::GET, &[]);
    *in_the_address.uri_mut() = "http://stranger.example:8822/api/v1/agents"
        .parse()
        .unwrap();
    for request in [twice, never, in_the_address] {
        is_refused(&program, program.ask(request).await, "nowhere else").await;
    }
}

#[tokio::test]
async fn another_machine_is_refused_whatever_it_knows() {
    let program = Program::new();
    for peer in [
        "192.0.2.7:50000",
        "[2001:db8::7]:50000",
        "[::ffff:192.0.2.7]:50000",
        "0.0.0.0:50000",
    ] {
        let api = with_secret(&program, Method::GET, &[]);
        is_refused(
            &program,
            program.ask_from(peer, api).await,
            "Only the computer",
        )
        .await;
        let body = format!("secret={}", program.secret);
        let response = program.ask_from(peer, door(Some("null"), body)).await;
        is_refused(&program, response, "Only the computer").await;
    }
}

#[tokio::test]
async fn each_address_of_this_machine_is_let_in() {
    let program = Program::new();
    for peer in [
        "127.0.0.1:1",
        "127.9.9.9:1",
        "[::1]:1",
        "[::ffff:127.0.0.1]:1",
    ] {
        let api = with_secret(&program, Method::GET, &[]);
        assert_eq!(program.ask_from(peer, api).await.status(), StatusCode::OK);
    }
}

#[tokio::test]
async fn a_request_without_the_right_secret_is_refused() {
    let program = Program::new();
    let right = program.secret.clone();
    let (_, short) = right.split_at(1);
    let cookies = [
        None,
        Some(String::new()),
        Some("opsfloor-8822=".to_owned()),
        Some(format!("opsfloor-8822={short}")),
        Some(format!("opsfloor-8822={right}0")),
        Some(format!("opsfloor-8822={}", "0".repeat(right.len()))),
        // The right secret, and no cookie of ours.
        Some(format!("opsfloor-9999={right}")),
        Some(format!("opsfloor-8822x={right}")),
        Some(right),
    ];
    for cookie in cookies {
        let mut asked = request(Method::GET, "/api/v1/agents", &[]);
        if let Some(cookie) = cookie {
            asked
                .headers_mut()
                .insert("cookie", cookie.parse().unwrap());
        }
        is_refused(&program, program.ask(asked).await, "not let in yet").await;
    }
}

#[tokio::test]
async fn a_path_that_nobody_named_needs_the_secret() {
    let program = Program::new();
    for path in [
        "/api/v2/new",
        "/anything",
        "//",
        "/%2e%2e/",
        "/index.html",
        "/open",
        "/api/v1/agents?page=/",
    ] {
        let response = program.ask(request(Method::GET, path, &[])).await;
        is_refused(&program, response, "not let in yet").await;
    }
    // The page can be read without the secret, and nothing else can be done with it.
    let order = request(Method::POST, "/", &[("origin", OUR_ORIGIN)]);
    is_refused(&program, program.ask(order).await, "not let in yet").await;
}

#[tokio::test]
async fn one_right_cookie_among_several_is_enough() {
    let program = Program::new();
    let cookies = format!("theme=dark; opsfloor-8822=wrong; {}; a=b", program.cookie());
    let mut asked = request(Method::GET, "/api/v1/agents", &[]);
    asked
        .headers_mut()
        .insert("cookie", cookies.parse().unwrap());
    assert_eq!(program.ask(asked).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn the_program_behind_the_guard_never_sees_the_secret() {
    let program = Program::new();
    let response = program
        .ask(with_secret(&program, Method::GET, &[("x-seen", "yes")]))
        .await;
    let seen = text(response).await;
    assert!(seen.contains("x-seen"));
    assert!(!seen.contains("cookie"));
    assert!(!seen.contains(&program.secret));
}

#[tokio::test]
async fn the_door_gives_the_cookie_to_who_brings_the_secret() {
    let program = Program::new();
    let body = format!("secret={}", program.secret);
    for origin in ["null", OUR_ORIGIN] {
        let response = program.ask(door(Some(origin), body.clone())).await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()["location"], "/");
        assert_eq!(response.headers()["cache-control"], "no-store");
        let given = &response.headers()["set-cookie"];
        assert!(given.is_sensitive());
        assert_eq!(
            given.to_str().unwrap(),
            format!(
                "{}; Path=/; Max-Age=34560000; HttpOnly; SameSite=Strict",
                program.cookie()
            )
        );
    }
}

#[tokio::test]
async fn the_door_stays_shut_without_the_secret() {
    let program = Program::new();
    let right = program.secret.clone();
    let (_, short) = right.split_at(1);
    for body in [
        String::new(),
        "secret=".to_owned(),
        right.clone(),
        format!("secret={short}"),
        format!("secret={right}&more=1"),
        format!("secret={right}{}", "0".repeat(1_000_000)),
    ] {
        let response = program.ask(door(Some("null"), body)).await;
        is_refused(&program, response, "not let in yet").await;
    }
    let body = format!("secret={right}");
    for origin in [None, Some("https://stranger.example")] {
        let response = program.ask(door(origin, body.clone())).await;
        is_refused(&program, response, "own page").await;
    }
}

#[tokio::test]
async fn the_door_reads_no_more_than_a_form_has() {
    let program = Program::new();
    let read = Arc::new(AtomicU64::new(0));
    let count = Arc::clone(&read);
    let pieces = futures::stream::repeat_with(move || {
        count.fetch_add(1, Ordering::SeqCst);
        Ok::<_, io::Error>("0".repeat(100))
    });
    let (parts, _) = door(Some("null"), String::new()).into_parts();
    let endless = Request::from_parts(parts, Body::from_stream(pieces.take(10_000)));
    is_refused(&program, program.ask(endless).await, "not let in yet").await;
    assert!(read.load(Ordering::SeqCst) < 10);
}

#[tokio::test(start_paused = true)]
async fn the_door_does_not_wait_forever() {
    let program = Program::new();
    let (parts, _) = door(Some("null"), String::new()).into_parts();
    let never = futures::stream::pending::<Result<String, io::Error>>();
    let start = tokio::time::Instant::now();
    let asked = Request::from_parts(parts, Body::from_stream(never));
    is_refused(&program, program.ask(asked).await, "not let in yet").await;
    assert_eq!(start.elapsed().as_secs(), 5);
}

#[tokio::test]
async fn a_visit_keeps_the_cookie_for_longer() {
    let program = Program::new();
    let mut visit = request(Method::GET, "/", &[]);
    visit
        .headers_mut()
        .insert("cookie", program.cookie().parse().unwrap());
    let response = program.ask(visit).await;
    let given = response.headers()["set-cookie"].to_str().unwrap();
    assert!(given.starts_with(&program.cookie()));
}

#[test]
fn the_secret_stays_over_a_restart_and_is_new_when_its_file_is_gone() {
    let folder = TempDir::new().unwrap();
    let first = after_a_restart(folder.path());
    assert_eq!(after_a_restart(folder.path()), first);
    fs::remove_file(folder.path().join("secret")).unwrap();
    let guard = Guard::new(folder.path(), PORT).unwrap();
    let second = secret_in(folder.path());
    assert_ne!(second, first);

    let page = fs::read_to_string(guard.door()).unwrap();
    assert!(page.contains(&second));
    assert!(page.contains(r#"action="http://opsfloor.localhost:8822/open""#));
    // What the program may print about its guard does not have it.
    assert!(!format!("{guard:?}{}", guard.address()).contains(&second));
}

#[test]
fn the_api_is_never_taken_for_the_page() {
    let folder = TempDir::new().unwrap();
    for wrong in ["/api", "/api/v1/agents", "index.html"] {
        let guard = Guard::new(folder.path(), PORT).unwrap();
        let refused = guard.around(Router::new(), [wrong.to_owned()]);
        assert!(matches!(refused, Err(GuardError::NotOfThePage(_))));
    }
}

#[tokio::test]
async fn a_long_answer_comes_through_piece_by_piece() {
    use tokio::{net::TcpListener, sync::mpsc};
    use tokio_stream::wrappers::UnboundedReceiverStream;

    let folder = TempDir::new().unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    let guard = Guard::new(folder.path(), address.port()).unwrap();
    let secret = fs::read_to_string(folder.path().join("secret")).unwrap();

    let (say, said) = mpsc::unbounded_channel::<Result<String, io::Error>>();
    let body = Arc::new(Mutex::new(Some(UnboundedReceiverStream::new(said))));
    let app = Router::new().route(
        "/api/v1/events",
        get(async move || Body::from_stream(body.lock().unwrap().take().unwrap())),
    );
    let server = tokio::spawn(async move {
        axum::serve(listener, guard.around(app, []).unwrap())
            .await
            .unwrap();
    });

    let port = address.port();
    let mut response = reqwest::Client::new()
        .get(format!("http://{address}/api/v1/events"))
        .header("host", format!("opsfloor.localhost:{port}"))
        .header("cookie", format!("opsfloor-{port}={secret}"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    // Each piece is said only after the one before it has arrived. So a guard that waited for the end would hang here.
    for piece in ["The first piece", "The second piece"] {
        say.send(Ok(piece.to_owned())).unwrap();
        assert_eq!(response.chunk().await.unwrap().unwrap(), piece);
    }
    server.abort();
}

#[cfg(unix)]
mod who_can_read_the_files {
    use std::{
        fs::{File, Permissions},
        os::unix::fs::{PermissionsExt as _, symlink},
    };

    use super::{Guard, PORT, Path, TempDir, after_a_restart, fs, io};

    fn rights(path: &Path) -> u32 {
        fs::symlink_metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn this_user_alone() {
        let above = TempDir::new().unwrap();
        let folder = above.path().join("deeper");
        let guard = Guard::new(&folder, PORT).unwrap();
        assert_eq!(rights(&folder), 0o700);
        assert_eq!(rights(&folder.join("secret")), 0o600);
        assert_eq!(rights(guard.door()), 0o600);
    }

    #[test]
    fn a_secret_that_others_could_have_read_is_replaced() {
        let folder = TempDir::new().unwrap();
        let folder = folder.path();
        let path = folder.join("secret");
        // Everybody, the group alone, and everybody but the group.
        for (of_the_file, of_the_folder) in [(0o644, 0o755), (0o640, 0o750), (0o604, 0o705)] {
            let first = after_a_restart(folder);
            fs::set_permissions(&path, Permissions::from_mode(of_the_file)).unwrap();
            let second = after_a_restart(folder);
            assert_ne!(second, first, "The file had {of_the_file:o}");
            assert_eq!(rights(&path), 0o600);

            fs::set_permissions(folder, Permissions::from_mode(of_the_folder)).unwrap();
            let third = after_a_restart(folder);
            assert_ne!(third, second, "The folder had {of_the_folder:o}");
            assert_eq!(rights(folder), 0o700);
        }
    }

    #[test]
    fn who_has_the_old_file_open_does_not_read_the_new_secret() {
        let folder = TempDir::new().unwrap();
        let first = after_a_restart(folder.path());
        let path = folder.path().join("secret");
        fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();
        let opened = File::open(&path).unwrap();
        let second = after_a_restart(folder.path());
        assert_ne!(second, first);
        assert_eq!(io::read_to_string(opened).unwrap(), first);
    }

    #[test]
    fn a_folder_that_is_a_link_is_the_folder_that_it_leads_to() {
        let above = TempDir::new().unwrap();
        let (real, link) = (above.path().join("real"), above.path().join("link"));
        let first = after_a_restart(&real);
        symlink(&real, &link).unwrap();
        assert_eq!(after_a_restart(&link), first);

        fs::set_permissions(&real, Permissions::from_mode(0o755)).unwrap();
        assert_ne!(after_a_restart(&link), first);
        assert_eq!(rights(&real), 0o700);
    }

    #[test]
    fn a_secret_that_is_a_link_is_not_trusted_and_nothing_is_written_through_it() {
        let above = TempDir::new().unwrap();
        let folder = above.path().join("guard");
        let first = after_a_restart(&folder);
        // A secret of the right form and with the right rights, which somebody else chose.
        let planted = above.path().join("planted");
        fs::copy(folder.join("secret"), &planted).unwrap();
        for name in ["secret", "secret.new"] {
            drop(fs::remove_file(folder.join(name)));
            symlink(&planted, folder.join(name)).unwrap();
        }
        assert_ne!(after_a_restart(&folder), first);
        assert!(!folder.join("secret").is_symlink());
        assert_eq!(fs::read_to_string(&planted).unwrap(), first);
    }
}

#[cfg(windows)]
mod who_can_read_the_files {
    use std::{env, path::PathBuf, process::Command};

    use super::{Guard, GuardError, PORT, Path, TempDir, fs};

    /// Who has a right to it, each by number, as Windows says.
    fn who(path: &Path) -> Vec<String> {
        let kind = if path.is_dir() {
            "DirectoryInfo"
        } else {
            "FileInfo"
        };
        let script = format!(
            "([IO.{kind}]'{}').GetAccessControl().GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier]) | \
             ForEach-Object {{ $_.AccessControlType.ToString() + ' ' + $_.IdentityReference.Value }}",
            path.display()
        );
        lines("powershell.exe", &["-NoProfile", "-Command", &script])
    }

    fn lines(program: &str, arguments: &[&str]) -> Vec<String> {
        let output = Command::new(program).args(arguments).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|line| line.trim().to_owned())
            .filter(|line| !line.is_empty())
            .collect()
    }

    fn this_user() -> String {
        let script = "[Security.Principal.WindowsIdentity]::GetCurrent().User.Value";
        let number = lines("powershell.exe", &["-NoProfile", "-Command", script]).remove(0);
        format!("Allow {number}")
    }

    #[test]
    fn this_user_alone() {
        let above = TempDir::new().unwrap();
        let folder = above.path().join("deeper");
        fs::create_dir_all(&folder).unwrap();
        let secret = folder.join("secret");
        fs::write(&secret, "").unwrap();
        // Everybody may read it, until the guard comes.
        lines(
            "icacls.exe",
            &[secret.to_str().unwrap(), "/grant", "*S-1-1-0:R"],
        );
        assert!(who(&secret).contains(&"Allow S-1-1-0".to_owned()));

        let guard = Guard::new(&folder, PORT).unwrap();
        for path in [&*folder, &*secret, guard.door()] {
            assert_eq!(who(path), [this_user()], "{}", path.display());
        }
    }

    #[test]
    fn a_folder_outside_the_users_own_is_refused_and_not_made() {
        let own = PathBuf::from(env::var_os("LOCALAPPDATA").unwrap());
        for outside in [
            PathBuf::from("C:\\opsfloor-guard-test"),
            own.join("..\\opsfloor-guard-test"),
        ] {
            let refused = Guard::new(&outside, PORT);
            assert!(matches!(refused, Err(GuardError::Files { .. })));
            assert!(!outside.exists());
        }
    }
}
