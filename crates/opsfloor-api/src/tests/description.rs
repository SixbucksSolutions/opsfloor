//! Compares what the API really answers with `api/openapi.json`, from which the page's types are made.
//!
//! It goes both ways. An answer that the description does not allow is a mistake, and so is something that the description allows and
//! no answer has: the page would be built for what never comes.

use std::{collections::BTreeSet, time::Duration};

use axum::{Router, body::to_bytes, http::Method};
use opsfloor_core::{
    agent::{Owner, ParentFrom, Speed, WaitingFor},
    card::{CardFacts, Signature},
    description::LIGHT,
    fake::{Director, FakeSource, Step, key, laptop},
    light::LightState,
    place::{SiteId, SiteKind},
    source::{AgentKind, Facts, Parent, Report, Source, SourceInfo, SourceSite, State},
};
use serde_json::{Value, from_slice, from_str, json};
use tokio::time::{Instant, timeout_at};

use super::{
    calls, cards,
    clock::start,
    directed, directed_cards,
    page::{Page, ask},
    snapshot,
};

/// Where in the description the parts are that a value can have, or not.
type Parts = BTreeSet<String>;

/// The description, and which of its choices the answers had so far.
struct Description {
    all: Value,
    used: Parts,
}

impl Description {
    fn read() -> Self {
        Self {
            all: from_str(include_str!("../../../../api/openapi.json")).unwrap(),
            used: Parts::new(),
        }
    }

    fn at(&self, pointer: &str) -> &Value {
        self.all.pointer(pointer).unwrap()
    }

    /// Checks a value against the schema at `pointer`, and remembers which choices it made.
    fn check(&mut self, pointer: &str, value: &Value) {
        let mut used = Parts::new();
        assert_eq!(
            self.mistakes(pointer, value, "It", &mut used),
            Vec::<String>::new()
        );
        self.used.extend(used);
    }

    /// Says where `value` is not as the schema at `pointer` describes it. It stops at a word of the description that it does not
    /// know, so that nothing is passed over. A field that is not described counts as a mistake too: the page's types would lack it.
    fn mistakes(&self, pointer: &str, value: &Value, place: &str, used: &mut Parts) -> Vec<String> {
        let wrong = |what: &str| vec![format!("{place} {what}: {value}")];
        let mut found = Vec::new();
        for (word, says) in self.at(pointer).as_object().unwrap() {
            let below = format!("{pointer}/{word}");
            match word.as_str() {
                "$ref" => found.extend(self.mistakes(target(says), value, place, used)),
                "oneOf" => {
                    let mut fits = 0;
                    for choice in choices(&below, says) {
                        let mut inside = Parts::from([choice.clone()]);
                        if self.mistakes(&choice, value, place, &mut inside).is_empty() {
                            fits += 1;
                            used.append(&mut inside);
                        }
                    }
                    if fits != 1 {
                        found.extend(wrong(&format!("fits {fits} of the choices")));
                    }
                }
                "type" => {
                    let is = |name: &Value| is_a(value, name.as_str().unwrap());
                    match says.as_array() {
                        Some(names) => match names.iter().position(is) {
                            Some(at) => drop(used.insert(format!("{below}/{at}"))),
                            None => found.extend(wrong(&format!("is not {says}"))),
                        },
                        None if is(says) => {}
                        None => found.extend(wrong(&format!("is not {says}"))),
                    }
                }
                "enum" => match says.as_array().unwrap().iter().position(|one| one == value) {
                    Some(at) => drop(used.insert(format!("{below}/{at}"))),
                    None => found.extend(wrong(&format!("is none of {says}"))),
                },
                "minimum" => {
                    if value.is_number() && value.as_f64() < says.as_f64() {
                        found.extend(wrong("is too small"));
                    }
                }
                "format" => match (says.as_str().unwrap(), value.as_str()) {
                    ("uuid", Some(text)) if text.len() != 36 => found.extend(wrong("is no UUID")),
                    ("date-time", Some(text)) if text.parse::<jiff::Timestamp>().is_err() => {
                        found.extend(wrong("is no time"));
                    }
                    ("uuid" | "date-time" | "int32", _) => {}
                    (other, _) => panic!("The test does not know the format {other}"),
                },
                "items" => {
                    for (at, item) in value.as_array().into_iter().flatten().enumerate() {
                        found.extend(self.mistakes(&below, item, &format!("{place}[{at}]"), used));
                    }
                }
                "required" => {
                    for name in says.as_array().unwrap() {
                        if value.is_object() && value.get(name.as_str().unwrap()).is_none() {
                            found.extend(wrong(&format!("lacks {name}")));
                        }
                    }
                }
                "properties" => {
                    for (name, field) in value.as_object().into_iter().flatten() {
                        if says.get(name).is_some() {
                            let below = format!("{below}/{name}");
                            let place = format!("{place}.{name}");
                            found.extend(self.mistakes(&below, field, &place, used));
                        } else {
                            found.extend(wrong(&format!("has {name}, which is not described")));
                        }
                    }
                }
                "description" | "examples" => {}
                other => panic!("The test does not know the word {other}"),
            }
        }
        found
    }

    /// Adds to `seen` every choice that the schema at `pointer` leaves, and every field that it does not promise.
    fn possible(&self, pointer: &str, seen: &mut Parts) {
        let schema = self.at(pointer);
        for (word, says) in schema.as_object().unwrap() {
            let below = format!("{pointer}/{word}");
            match word.as_str() {
                "$ref" => self.possible(target(says), seen),
                "oneOf" => {
                    for choice in choices(&below, says) {
                        self.possible(&choice, seen);
                        seen.insert(choice);
                    }
                }
                "type" if says.is_array() => seen.extend(choices(&below, says)),
                "enum" => seen.extend(choices(&below, says)),
                "items" => self.possible(&below, seen),
                "properties" => {
                    for name in says.as_object().unwrap().keys() {
                        self.possible(&format!("{below}/{name}"), seen);
                        let required = schema["required"].as_array().into_iter().flatten();
                        if !required.into_iter().any(|one| one == name) {
                            seen.insert(format!("{below}/{name} can be left out"));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// What the schemas at these places allow, and no value had.
    fn unused(&self, pointers: &[String]) -> Vec<String> {
        let mut possible = Parts::new();
        for pointer in pointers {
            self.possible(pointer, &mut possible);
        }
        possible.difference(&self.used).cloned().collect()
    }
}

/// The place that a `$ref` names.
fn target(reference: &Value) -> &str {
    reference.as_str().unwrap().strip_prefix('#').unwrap()
}

/// The places of the items in a list of the description.
fn choices(pointer: &str, list: &Value) -> Vec<String> {
    (0..list.as_array().unwrap().len())
        .map(|at| format!("{pointer}/{at}"))
        .collect()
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

/// Agents that together have every value that a field can have.
fn every_value() -> Vec<Facts> {
    let session = |name: &str, state| Facts {
        state: Some(state),
        ..Facts::new(key("anthropic", name), AgentKind::Session)
    };
    let started_by = |from| {
        Some(Parent {
            key: key("openai", "elsewhere"),
            from,
        })
    };
    vec![
        Facts {
            parent: started_by(ParentFrom::Person),
            model: Some("opus".to_owned()),
            effort: Some("high".to_owned()),
            speed: Some(Speed::Fast),
            prompts_unseen: true,
            project: Some("Lighthouse".to_owned()),
            folder: Some("/work/lighthouse".to_owned()),
            title: Some("Two\nlines, \"quotes\" and \u{2028}".to_owned()),
            commands: Some(2),
            owner: Some(Owner::Other),
            open_url: Some("https://example.com/chat".to_owned()),
            ..session("architect", State::Waiting(Some(WaitingFor::Permission)))
        },
        Facts {
            state: Some(State::Working),
            parent: started_by(ParentFrom::Lab),
            ..Facts::new(
                key("anthropic", "architect/helper"),
                AgentKind::Subagent {
                    session: key("anthropic", "architect"),
                },
            )
        },
        Facts {
            parent: started_by(ParentFrom::Opsfloor),
            owner: Some(Owner::Opsfloor),
            ..session("asks", State::Waiting(Some(WaitingFor::Answer)))
        },
        session("waits", State::Waiting(Some(WaitingFor::Other))),
        session("waits for something", State::Waiting(None)),
        Facts {
            speed: Some(Speed::Standard),
            ..session("idle", State::Idle)
        },
        Facts {
            speed: Some(Speed::Ultrafast),
            ..session("ended", State::Ended)
        },
        session("unknown", State::Unknown),
    ]
}

/// A card that the architect works on and calls with, and one that nobody signed.
fn every_card() -> Vec<CardFacts> {
    let link = "https://example.com/chat";
    let signature = Signature {
        link: link.to_owned(),
        at: "2026-01-01T12:00:00Z".parse().unwrap(),
    };
    vec![
        CardFacts {
            worked_on: vec![signature],
            ..calls(7, Some(link))
        },
        calls(8, None),
    ]
}

/// The light when nobody watches, when nobody calls, and when the cards are silent.
async fn every_light() -> Vec<Value> {
    let light = async |router: &Router| body(router, Method::GET, LIGHT, 200).await;
    let mut lights = vec![light(&start(Vec::new())).await];
    let (source, director) = directed("sessions");
    let (boards, on_boards) = directed_cards();
    let router = start(vec![source, boards]);
    director.tell(snapshot(Vec::new()));
    on_boards.tell(cards(Vec::new()));
    let mut page = Page::open(&router).await;
    page.until(|page| page.light.state == LightState::Calm)
        .await;
    lights.push(light(&router).await);
    on_boards.tell(Step::GoSilent);
    page.until(|page| page.light.state == LightState::Unknown)
        .await;
    lights.push(light(&router).await);
    lights
}

/// A source on a machine of another sort.
fn elsewhere(kind: SiteKind, id: &str) -> (Box<dyn Source>, Director) {
    let site = SourceSite {
        id: SiteId::new(id),
        kind,
        ..laptop()
    };
    let (source, director) = FakeSource::directed(SourceInfo::new("sessions", site));
    (Box::new(source), director)
}

/// The place in the description of what a call answers.
fn answer(path: &str, content_type: &str) -> String {
    let escaped = |text: &str| text.replace('/', "~1");
    let (path, content_type) = (escaped(path), escaped(content_type));
    format!("/paths/{path}/get/responses/200/content/{content_type}/schema")
}

/// Asks a path, and gives the answer's body.
async fn body(router: &Router, method: Method, path: &str, status: u16) -> Value {
    let response = ask(router, method, path).await;
    assert_eq!(response.status(), status, "{path}");
    assert_eq!(response.headers()["content-type"], "application/json");
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    from_slice(&body).unwrap()
}

#[tokio::test(start_paused = true)]
async fn the_answers_are_as_described_and_nothing_described_is_missing() {
    const PROBLEM: &str = "/components/schemas/Problem";
    let mut description = Description::read();
    let (source, director) = directed("sessions");
    let (aws, on_aws) = elsewhere(SiteKind::Aws, "aws");
    let (other, on_other) = elsewhere(SiteKind::Other, "other");
    let (boards, on_boards) = directed_cards();
    let router = start(vec![source, aws, other, boards]);

    let events = answer("/api/v1/events", "text/event-stream");
    let mut page = Page::open(&router).await;
    let mut late = None;
    director.tell(snapshot(every_value()));
    director.tell(Step::Say(Report::Gone(key("anthropic", "idle"))));
    on_aws.tell(snapshot(Vec::new()));
    on_other.tell(snapshot(Vec::new()));
    on_boards.tell(cards(every_card()));
    let mut kinds = BTreeSet::new();
    // For all of them together, since a heartbeat comes every 10 seconds, however many kinds are missing.
    let until = Instant::now() + Duration::from_secs(20);
    while kinds.len() < 6 {
        let text = timeout_at(until, page.next_text()).await;
        let text = text.unwrap_or_else(|_late| panic!("Only these came: {kinds:?}"));
        let event: Value = from_str(&text.unwrap()).unwrap();
        description.check(&events, &event);
        let kind = event["type"].as_str().unwrap();
        kinds.insert(kind.to_owned());
        if kind == "agent_left" && late.is_none() {
            // The first snapshot was empty, and this one is full.
            let mut page = Page::open(&router).await;
            let everything: Value = from_str(&page.next_text().await.unwrap()).unwrap();
            assert_ne!(everything["agents"], json!([]));
            description.check(&events, &everything);
            late = Some(page);
        }
    }

    let mut answers = Vec::new();
    let paths = description.at("/paths").as_object().unwrap().clone();
    for (path, calls) in &paths {
        assert_eq!(calls.as_object().unwrap().len(), 1, "Only GET is there");
        let content = calls["get"]["responses"]["200"]["content"].as_object();
        for content_type in content.unwrap().keys() {
            let place = answer(path, content_type);
            if content_type == "application/json" {
                let answer = body(&router, Method::GET, path, 200).await;
                assert_ne!(answer, json!([]), "An empty list shows nothing of {path}");
                description.check(&place, &answer);
            } else {
                let response = ask(&router, Method::GET, path).await;
                assert_eq!(response.status(), 200, "{path}");
                assert_eq!(response.headers()["content-type"], content_type.as_str());
            }
            answers.push(place);
        }
        let refused = body(&router, Method::POST, path, 405).await;
        description.check(PROBLEM, &refused);
    }
    for path in [
        "/api",
        "/api/",
        "/api/v1",
        "/api/v1/agents/",
        "/api/v2/agents",
    ] {
        for method in [Method::GET, Method::POST] {
            let missing = body(&router, method, path, 404).await;
            description.check(PROBLEM, &missing);
        }
    }

    for light in every_light().await {
        description.check(&answer(LIGHT, "application/json"), &light);
    }

    answers.push(PROBLEM.to_owned());
    assert_eq!(description.unused(&answers), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn what_lies_outside_of_the_api_is_left_to_others() {
    let router = start(Vec::new());
    for path in ["/", "/index.html", "/apis"] {
        let response = ask(&router, Method::GET, path).await;
        assert_eq!(response.status(), 404);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert!(body.is_empty(), "{path}");
    }
}

#[test]
fn the_comparison_finds_mistakes() {
    const SITE: &str = "/components/schemas/Site";
    let good = json!({
        "id": "laptop", "kind": "laptop", "name": "Laptop", "reporting": true, "seen_at": null
    });
    let description = Description::read();
    let mistakes = |change: fn(&mut Value)| {
        let mut site = good.clone();
        change(&mut site);
        let mut used = Parts::new();
        description.mistakes(SITE, &site, "Site", &mut used).len()
    };
    assert_eq!(mistakes(|_| {}), 0);
    assert_eq!(mistakes(|site| site["kind"] = json!("ship")), 1);
    assert_eq!(mistakes(|site| site["reporting"] = json!("yes")), 1);
    assert_eq!(mistakes(|site| site["seen_at"] = json!("yesterday")), 1);
    assert_eq!(mistakes(|site| site["new"] = json!(1)), 1);
    let without = |site: &mut Value| drop(site.as_object_mut().unwrap().remove("seen_at"));
    assert_eq!(mistakes(without), 1);

    // The same the other way round: the description allows more than there is.
    let unused = |change: fn(&mut Value)| {
        let mut description = Description::read();
        change(&mut description.all);
        for kind in ["laptop", "aws", "other"] {
            for seen_at in [json!(null), json!("2026-01-01T12:00:00Z")] {
                let mut site = good.clone();
                site["kind"] = json!(kind);
                site["seen_at"] = seen_at;
                description.check(SITE, &site);
            }
        }
        description.unused(&[SITE.to_owned()])
    };
    assert_eq!(unused(|_| {}), Vec::<String>::new());
    let one_more_kind = |all: &mut Value| {
        let kinds = &mut all["components"]["schemas"]["SiteKind"]["enum"];
        kinds.as_array_mut().unwrap().push(json!("ship"));
    };
    assert_eq!(unused(one_more_kind).len(), 1);
    let name_or_null = |all: &mut Value| {
        all["components"]["schemas"]["Site"]["properties"]["name"]["type"] =
            json!(["string", "null"]);
    };
    assert_eq!(unused(name_or_null).len(), 1);
    let not_promised = |all: &mut Value| {
        let required = &mut all["components"]["schemas"]["Site"]["required"];
        required
            .as_array_mut()
            .unwrap()
            .retain(|name| name != "name");
    };
    assert_eq!(unused(not_promised).len(), 1);
}
