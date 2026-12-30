//! The token goes to localswim alone, whatever the environment or an answer says. `client` shows that it is not printed either.

use std::{env, process::Command, sync::Arc};

use tokio::task::spawn_blocking;

use super::{
    made_up::MadeUp,
    watched::{LIMIT, two_boards},
};
use crate::{Credential, client::Client, problem::Problem, wire::BoardsPage};

#[tokio::test]
async fn it_does_not_follow_an_answer_to_another_address() {
    let localswim = MadeUp::start(two_boards()).await;
    let other = MadeUp::start(two_boards()).await;
    localswim.world().leads_to = Some(other.credential().base().to_owned());
    let client = Client::new(&localswim.credential(), LIMIT).unwrap();
    for refused in [
        client.list::<BoardsPage>("boards", &[]).await.err(),
        client.events().await.err(),
    ] {
        assert!(
            matches!(refused, Some(Problem::Status { status: 307, .. })),
            "{refused:?}"
        );
    }
    assert_eq!(localswim.asked().len(), 2);
    assert_eq!(other.asked(), [""; 0]);
}

/// This test starts itself again as another program, since only that can have a proxy in its environment.
#[tokio::test]
async fn it_passes_by_a_proxy_of_the_environment() {
    const BASE: &str = "OPSFLOOR_TEST_BASE";
    const TOKEN: &str = "OPSFLOOR_TEST_TOKEN";
    if let (Ok(base), Ok(token)) = (env::var(BASE), env::var(TOKEN)) {
        let client = Client::new(&Credential::new(&base, &token).unwrap(), LIMIT).unwrap();
        let boards = client.list::<BoardsPage>("boards", &[]).await;
        assert_eq!(boards.unwrap().len(), 2);
        return;
    }

    let localswim = MadeUp::start(two_boards()).await;
    let proxy = MadeUp::start(two_boards()).await;
    let named = Arc::clone(&localswim);
    let address = proxy.credential().base().to_owned();
    let output = spawn_blocking(move || {
        let credential = named.credential();
        let mut again = Command::new(env::current_exe().unwrap());
        again
            .args([
                "--exact",
                "tests::token::it_passes_by_a_proxy_of_the_environment",
            ])
            .env(BASE, credential.base())
            .env(TOKEN, credential.token());
        for name in ["HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] {
            again.env(name, &address);
        }
        // Each of them would keep the proxy from being used.
        for name in ["NO_PROXY", "no_proxy", "REQUEST_METHOD"] {
            again.env_remove(name);
        }
        again.output().unwrap()
    })
    .await
    .unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert_eq!(proxy.asked(), [""; 0], "The proxy got something");
    assert!(output.status.success(), "{said}");
    assert!(said.contains("1 passed"), "{said}");
    assert_eq!(localswim.asked().len(), 1);
}
