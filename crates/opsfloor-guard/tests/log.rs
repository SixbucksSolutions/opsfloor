//! What the log says of a request that was refused. It is in a program of its own, since a log is one for all tests of a program.

use std::{fs, net::SocketAddr};

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode},
};
use opsfloor_guard::Guard;
use tempfile::TempDir;
use tower::{Service as _, ServiceExt as _};

#[tokio::test]
async fn it_says_why_and_nothing_of_the_request() {
    let folder = TempDir::new().unwrap();
    let log = folder.path().join("log");
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(fs::File::create(&log).unwrap())
        .init();

    let guard = Guard::new(&folder.path().join("guard"), 8822).unwrap();
    let secret = fs::read_to_string(guard.door().with_file_name("secret")).unwrap();
    let mut service = guard.around(Router::new(), []).unwrap();
    let to = |method: Method, path: &str| {
        Request::builder()
            .method(method)
            .uri(path)
            .header("host", "opsfloor.localhost:8822")
    };
    let from_another_site = to(Method::GET, "/api/v1/agents?words-of-a-stranger")
        .header("origin", "https://stranger.example")
        .header("cookie", format!("opsfloor-8822={secret}"))
        .body(Body::empty())
        .unwrap();
    let with_a_wrong_secret = to(Method::POST, "/open")
        .header("origin", "null")
        .body(Body::from(format!("secret={secret}x")))
        .unwrap();
    let with_the_right_one = to(Method::POST, "/open")
        .header("origin", "null")
        .body(Body::from(format!("secret={secret}")))
        .unwrap();
    for (request, status) in [
        (from_another_site, StatusCode::FORBIDDEN),
        (with_a_wrong_secret, StatusCode::FORBIDDEN),
        (with_the_right_one, StatusCode::SEE_OTHER),
    ] {
        let peer = SocketAddr::from(([127, 0, 0, 1], 50_000));
        let connection = service.call(peer).await.unwrap();
        assert_eq!(connection.oneshot(request).await.unwrap().status(), status);
    }

    // Another website asks as often as it can, and gets one line.
    for _ in 0..100 {
        let request = to(Method::POST, "/api/v1/agents")
            .body(Body::empty())
            .unwrap();
        let peer = SocketAddr::from(([127, 0, 0, 1], 50_000));
        let connection = service.call(peer).await.unwrap();
        drop(connection.oneshot(request).await.unwrap());
    }

    let said = fs::read_to_string(&log).unwrap();
    assert_eq!(said.matches("AnotherSite").count(), 1);
    assert!(said.contains("Refused a request"));
    assert!(said.contains("AnotherSite") && said.contains("NoSecret"));
    assert!(!said.contains("stranger"));
    assert!(!said.contains(&secret));
}
