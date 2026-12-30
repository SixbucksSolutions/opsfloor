//! Compares what the API really answers with `api/openapi.json`, from which the page's types are made.

use std::{collections::BTreeSet, time::Duration};

use axum::{Router, body::to_bytes, http::Method};
use opsfloor_core::{
    agent::{Owner, ParentFrom, WaitingFor},
    fake::{Step, key},
    source::{AgentKind, Facts, Parent, Report, State},
};
use serde_json::{Map, Value, from_slice, from_str, json};
use tokio::time::timeout;

use super::{
    clock::start,
    directed,
    page::{Page, ask},
    snapshot,
};

fn described() -> Value {
    from_str(include_str!("../../../../api/openapi.json")).unwrap()
}

/// Says where `value` is not as `schema` describes it. It stops at a word of the description that it does not know, so that nothing
/// is passed over. A field that is not described counts as a mistake too: the page's types would lack it.
fn mistakes(all: &Value, schema: &Value, value: &Value, place: &str) -> Vec<String> {
    let wrong = |what: &str| vec![format!("{place} {what}: {value}")];
    let mut found = Vec::new();
    for (word, says) in schema.as_object().unwrap() {
        found.extend(match word.as_str() {
            "$ref" => {
                let path = says.as_str().unwrap().strip_prefix('#').unwrap();
                mistakes(all, all.pointer(path).unwrap(), value, place)
            }
            "oneOf" => {
                let fits = says
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|one| mistakes(all, one, value, place).is_empty())
                    .count();
                if fits == 1 {
                    Vec::new()
                } else {
                    wrong(&format!("fits {fits} of the choices"))
                }
            }
            "type" => {
                let types = says.as_array().cloned().unwrap_or(vec![says.clone()]);
                if types.iter().any(|one| is_a(value, one.as_str().unwrap())) {
                    Vec::new()
                } else {
                    wrong(&format!("is not {says}"))
                }
            }
            "enum" if !says.as_array().unwrap().contains(value) => {
                wrong(&format!("is none of {says}"))
            }
            "minimum" if value.is_number() && value.as_f64() < says.as_f64() => {
                wrong("is too small")
            }
            "format" => match (says.as_str().unwrap(), value.as_str()) {
                ("uuid", Some(text)) if text.len() != 36 => wrong("is no UUID"),
                ("date-time", Some(text)) if text.parse::<jiff::Timestamp>().is_err() => {
                    wrong("is no time")
                }
                ("uuid" | "date-time" | "int32", _) => Vec::new(),
                (other, _) => panic!("The test does not know the format {other}"),
            },
            "items" => value
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .flat_map(|(at, item)| mistakes(all, says, item, &format!("{place}[{at}]")))
                .collect(),
            "required" => says
                .as_array()
                .unwrap()
                .iter()
                .filter(|name| value.is_object() && value.get(name.as_str().unwrap()).is_none())
                .flat_map(|name| wrong(&format!("lacks {name}")))
                .collect(),
            "properties" => value
                .as_object()
                .unwrap_or(&Map::new())
                .iter()
                .flat_map(|(name, field)| {
                    says.get(name).map_or_else(
                        || wrong(&format!("has {name}, which is not described")),
                        |schema| mistakes(all, schema, field, &format!("{place}.{name}")),
                    )
                })
                .collect(),
            "description" | "examples" | "enum" | "minimum" => Vec::new(),
            other => panic!("The test does not know the word {other}"),
        });
    }
    found
}

fn is_a(value: &Value, name: &str) -> bool {
    match name {
        "array" => value.is_array(),
        "boolean" => value.is_boolean(),
        "integer" => value.is_i64() || value.is_u64(),
        "null" => value.is_null(),
        "object" => value.is_object(),
        "string" => value.is_string(),
        other => panic!("The test does not know the type {other}"),
    }
}

/// Agents that together have a value in every field, and `null` in every field that can have it.
fn every_field() -> Vec<Facts> {
    let session = |name: &str, state| Facts {
        state: Some(state),
        ..Facts::new(key("anthropic", name), AgentKind::Session)
    };
    let architect = key("anthropic", "architect");
    vec![
        Facts {
            parent: Some(Parent {
                key: key("openai", "elsewhere"),
                from: ParentFrom::Person,
            }),
            model: Some("opus".to_owned()),
            effort: Some("high".to_owned()),
            project: Some("Lighthouse".to_owned()),
            folder: Some("/work/lighthouse".to_owned()),
            ticket: Some("#0007".to_owned()),
            title: Some("Two\nlines, \"quotes\" and \u{2028}".to_owned()),
            commands: Some(2),
            owner: Some(Owner::Other),
            open_url: Some("https://example.com/chat".to_owned()),
            ..session("architect", State::Waiting(Some(WaitingFor::Permission)))
        },
        Facts {
            state: Some(State::Working),
            ..Facts::new(
                key("anthropic", "architect/helper"),
                AgentKind::Subagent { session: architect },
            )
        },
        session("asks", State::Waiting(None)),
        session("idle", State::Idle),
        session("ended", State::Ended),
        session("unknown", State::Unknown),
    ]
}

/// Asks a path, and checks the answer. Gives its body.
async fn checked(all: &Value, router: &Router, path: &str) -> Value {
    let response = ask(router, Method::GET, path).await;
    assert_eq!(response.status(), 200, "{path}");
    assert_eq!(response.headers()["content-type"], "application/json");
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body = from_slice(&body).unwrap();
    let schema = &all["paths"][path]["get"]["responses"]["200"]["content"]["application/json"];
    assert_eq!(
        mistakes(all, &schema["schema"], &body, path),
        Vec::<String>::new()
    );
    body
}

#[tokio::test(start_paused = true)]
async fn every_answer_is_as_described() {
    let all = described();
    let (source, director) = directed("sessions");
    let router = start(vec![source]);
    let mut page = Page::open(&router).await;
    director.tell(snapshot(every_field()));
    page.until(|page| page.agents.len() == every_field().len())
        .await;
    for (path, calls) in all["paths"].as_object().unwrap() {
        assert_eq!(calls.as_object().unwrap().len(), 1, "Only GET is there");
        let content = calls["get"]["responses"]["200"]["content"]
            .as_object()
            .unwrap();
        if content.contains_key("text/event-stream") {
            let response = ask(&router, Method::GET, path).await;
            assert_eq!(response.status(), 200, "{path}");
            assert_eq!(response.headers()["content-type"], "text/event-stream");
        } else {
            let body = checked(&all, &router, path).await;
            assert_ne!(body, json!([]), "An empty list shows nothing of {path}");
        }
        let response = ask(&router, Method::POST, path).await;
        assert_eq!(response.status(), 405, "{path}");
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let problem = &all["components"]["schemas"]["Problem"];
        assert_eq!(
            mistakes(&all, problem, &from_slice(&body).unwrap(), path),
            Vec::<String>::new()
        );
    }
}

#[tokio::test(start_paused = true)]
async fn every_kind_of_event_is_as_described() {
    let all = described();
    let events = &all["paths"]["/api/v1/events"]["get"]["responses"]["200"]["content"];
    let schema = &events["text/event-stream"]["schema"];
    let (source, director) = directed("sessions");
    let router = start(vec![source]);
    let mut page = Page::open(&router).await;
    director.tell(snapshot(every_field()));
    director.tell(Step::Say(Report::Gone(key("anthropic", "idle"))));
    let mut late = None;
    let mut missing = BTreeSet::from(["snapshot", "agent", "agent_left", "site", "heartbeat"]);
    while !missing.is_empty() {
        let text = timeout(Duration::from_secs(20), page.next_text())
            .await
            .unwrap()
            .unwrap();
        let event: Value = from_str(&text).unwrap();
        assert_eq!(
            mistakes(&all, schema, &event, "Event"),
            Vec::<String>::new()
        );
        let kind = event["type"].as_str().unwrap();
        missing.remove(kind);
        if kind == "agent_left" && late.is_none() {
            // Its snapshot is full, and the first one was empty.
            let mut page = Page::open(&router).await;
            let text = page.next_text().await.unwrap();
            let everything: Value = from_str(&text).unwrap();
            assert_ne!(everything["agents"], json!([]));
            assert_eq!(
                mistakes(&all, schema, &everything, "Event"),
                Vec::<String>::new()
            );
            late = Some(page);
        }
    }
}

#[test]
fn the_comparison_finds_mistakes() {
    let all = described();
    let site = |change: fn(&mut Value)| {
        let mut site = json!({
            "id": "laptop", "kind": "laptop", "name": "Laptop", "reporting": true, "seen_at": null
        });
        change(&mut site);
        mistakes(&all, &all["components"]["schemas"]["Site"], &site, "Site").len()
    };
    assert_eq!(site(|_| {}), 0);
    assert_eq!(site(|site| site["kind"] = json!("ship")), 1);
    assert_eq!(site(|site| site["reporting"] = json!("yes")), 1);
    assert_eq!(site(|site| site["seen_at"] = json!("yesterday")), 1);
    assert_eq!(site(|site| site["new"] = json!(1)), 1);
    assert_eq!(
        site(|site| {
            site.as_object_mut().unwrap().remove("seen_at");
        }),
        1
    );
}
