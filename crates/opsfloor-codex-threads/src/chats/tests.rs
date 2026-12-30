//! A made-up disk stands in for Codex's files, and each piece of news can come before or after any other.

use opsfloor_codex::thread::{Failure, Question, Turn};
use uuid::Uuid;

use super::*;

/// When the made-up day begins.
const BASE: i64 = 1_800_000_000_000;

const WORKS: State = State::Working;
const CALLS: State = State::Waiting(Some(WaitingFor::Permission));

fn at(milliseconds: i64) -> Timestamp {
    Timestamp::from_millisecond(BASE + milliseconds).unwrap()
}

/// The ID of a thread that was made at this time.
fn id(milliseconds: i64) -> Uuid {
    let time = u128::try_from(BASE + milliseconds).unwrap() << 80;
    Uuid::from_u128(time | 0x7000_8000_0000_0000_0000)
}

fn thread(made: i64, sort: Sort, turns: Vec<Turn>) -> Thread {
    Thread {
        turns,
        ..Thread::new(id(made).to_string(), sort)
    }
}

fn turn(began: i64, ended: Option<i64>) -> Turn {
    Turn {
        id: id(began).to_string(),
        began_at: at(began),
        ended_at: ended.map(at),
        started_by_a_person: true,
        failed: None,
    }
}

fn chat(turns: Vec<Turn>) -> Thread {
    thread(LEAD, Sort::Chat, turns)
}

fn subagent(turns: Vec<Turn>) -> Thread {
    let sort = Sort::Subagent {
        session: id(LEAD).to_string(),
        parent: id(LEAD).to_string(),
    };
    thread(SUBAGENT, sort, turns)
}

fn reviewer(of: i64, turns: Vec<Turn>) -> Thread {
    let sort = Sort::Reviewer {
        of: id(of).to_string(),
    };
    thread(REVIEWER, sort, turns)
}

fn note(kind: Kind, milliseconds: i64) -> Note {
    Note {
        at: at(milliseconds),
        kind,
        chat: id(LEAD),
        subagent: None,
        turn: None,
        process: 1,
    }
}

/// Made at 0, 10 and 20 ms.
const LEAD: i64 = 0;
const SUBAGENT: i64 = 10;
const REVIEWER: i64 = 20;

/// What a read of one file gives.
#[derive(Clone, Debug)]
struct OnFile {
    path: PathBuf,
    says: Result<Option<Thread>, ErrorKind>,
}

/// All that is around the source.
#[derive(Debug)]
struct World {
    chats: Chats,
    start: Instant,
    now: i64,
    /// How far somebody has set the clock back, which the other clock does not notice.
    set_back_by: i64,
    files: BTreeMap<String, OnFile>,
    notes: Vec<Note>,
    is_hook_heard: bool,
    /// When the files said something that ends every prompt that was asked before it.
    outputs: BTreeSet<Timestamp>,
    /// Every state in which a thread was seen, and when that began.
    seen: BTreeMap<String, Vec<(i64, Option<State>)>>,
}

impl World {
    /// It has watched since before the first thread was made.
    fn new(now: i64) -> Self {
        let mut world = Self {
            chats: Chats::default(),
            start: Instant::now(),
            now: -10,
            set_back_by: 0,
            files: BTreeMap::new(),
            notes: Vec::new(),
            is_hook_heard: true,
            outputs: BTreeSet::new(),
            seen: BTreeMap::new(),
        };
        world.find_open(&[], None);
        world.now = now;
        world
    }

    fn now(&self) -> Now {
        let passed = Duration::from_millis(u64::try_from(self.now + 1_000_000).unwrap());
        Now {
            wall: at(self.now - self.set_back_by),
            instant: self.start + passed,
        }
    }

    /// Does what the loop does until nothing is left to do now.
    fn settle(&mut self) -> Agents {
        loop {
            let now = self.now();
            self.chats.keep_up(now);
            let order = self.chats.order();
            let reads = self.chats.reads(now);
            if order.is_none() && reads.is_empty() {
                break;
            }
            if let Some(order) = order {
                let seen = self.look(&order);
                self.chats.see(seen, now.instant, now);
            }
            for read in reads {
                let on_file = self.files.get(&read.thread);
                let on_file = on_file.filter(|on_file| on_file.path == read.file);
                let says = on_file.map_or(Err(ErrorKind::NotFound), |on_file| on_file.says.clone());
                let judge = |asks: Asks| {
                    let is_over = self.outputs.iter().any(|at| *at >= asks.prompt().asked_at);
                    (asks, is_over)
                };
                let done = Done {
                    thread: read.thread,
                    visit: read.visit,
                    result: says.map_err(Unreadable),
                    judged: read.prompts.into_iter().map(judge).collect(),
                };
                self.chats.take_read(done, now);
            }
        }
        let agents = self.chats.agents(self.now());
        let known: BTreeSet<String> = agents.all.keys().chain(self.seen.keys()).cloned().collect();
        for id in known {
            let state = agents.all.get(&id).and_then(|facts| facts.state);
            let seen = self.seen.entry(id).or_default();
            if seen.last().is_none_or(|(_, last)| *last != state) {
                seen.push((self.now, state));
            }
        }
        agents
    }

    fn look(&self, order: &Order) -> Seen {
        let files = self.files.iter();
        Seen {
            sought: order.near.clone(),
            files: files
                .filter(|(id, _)| order.near.contains(*id))
                .map(|(id, on_file)| (id.clone(), on_file.path.clone()))
                .collect(),
            notes: order.notes.then(|| {
                if self.is_hook_heard {
                    Heard::Notes(self.notes.clone())
                } else {
                    Heard::Nothing
                }
            }),
            names: None,
        }
    }

    /// Lets time pass until this moment, and wakes up when the source asked for it.
    fn until(&mut self, moment: i64) -> Agents {
        loop {
            let agents = self.settle();
            let next = agents.next.map_or(moment, |next| {
                let wait = next.duration_since(self.now().instant).as_millis();
                self.now + i64::try_from(wait).unwrap().max(1)
            });
            if self.now >= moment {
                return agents;
            }
            self.now = next.min(moment);
        }
    }

    fn does(&mut self, made: i64) -> Option<State> {
        let agents = self.settle();
        agents.all.get(&id(made).to_string())?.state
    }

    fn was_ever(&self, made: i64, state: State) -> bool {
        let seen = self.seen.get(&id(made).to_string());
        seen.is_some_and(|seen| seen.iter().any(|(_, was)| *was == Some(state)))
    }

    /// Puts it into the file, and the system reports that.
    fn write(&mut self, thread: &Thread) {
        let path = self.put(thread);
        self.chats.written(&thread.id, &path, self.now());
    }

    /// Puts it into the file. Nobody reports it.
    fn put(&mut self, thread: &Thread) -> PathBuf {
        let path = PathBuf::from(format!("{}.jsonl", thread.id));
        let on_file = OnFile {
            path: path.clone(),
            says: Ok(Some(thread.clone())),
        };
        self.files.insert(thread.id.clone(), on_file);
        path
    }

    fn note(&mut self, note: Note) {
        self.notes.push(note);
        self.chats.want_notes();
    }

    fn open(&mut self, made: i64, process: Option<u32>) {
        let thread = OpenThread {
            thread: id(made),
            process,
        };
        self.chats.open(thread, None, self.now());
    }

    fn close(&mut self, made: i64) {
        self.chats.close(&id(made).to_string(), self.now());
    }

    /// The first look at what is open: each thread, with the program that has it.
    fn find_open(&mut self, threads: &[(i64, Option<u32>)], began: Option<i64>) {
        let threads: Vec<_> = threads
            .iter()
            .map(|(made, process)| OpenThread {
                thread: id(*made),
                process: *process,
            })
            .collect();
        self.chats
            .take_all(&threads, |_process| began.map(at), self.now());
    }
}

/// One piece of news.
type News<'a> = &'a dyn Fn(&mut World);

/// Every order in which this news can come.
fn orders<'a>(news: &[News<'a>]) -> Vec<Vec<News<'a>>> {
    let Some((last, others)) = news.split_last() else {
        return vec![Vec::new()];
    };
    let mut all = Vec::new();
    for order in orders(others) {
        for place in 0..=order.len() {
            let mut order = order.clone();
            order.insert(place, *last);
            all.push(order);
        }
    }
    all
}

/// Tells the news in each order, with some time between two pieces, and has the end looked at.
fn in_every_order(begin: i64, apart: i64, news: &[News<'_>], look: impl Fn(World)) {
    for order in orders(news) {
        let mut world = World::new(begin);
        for piece in order {
            piece(&mut world);
            world.settle();
            let next = world.now + apart;
            world.until(next);
        }
        look(world);
    }
}

#[test]
fn a_prompt_for_a_person_is_a_call_in_whatever_order_it_is_heard_of() {
    let news: [News<'_>; 4] = [
        &|world| world.open(LEAD, Some(7)),
        &|world| world.write(&chat(vec![turn(100, None)])),
        &|world| world.note(note(Kind::Turn, 150)),
        &|world| world.note(note(Kind::Asks, 1000)),
    ];
    for apart in [0, 40, 700] {
        in_every_order(1010, apart, &news, |mut world| {
            world.until(6000);
            assert_eq!(world.does(LEAD), Some(CALLS));
            let seen = &world.seen[&id(LEAD).to_string()];
            let (since, _) = seen.last().unwrap();
            let latest = 2000.max(1010 + 4 * apart);
            assert!((2000..=latest).contains(since), "{since}: {seen:?}");
        });
    }
}

#[test]
fn what_the_reviewer_answers_is_nobodys_call_in_whatever_order_it_is_heard_of() {
    let news: [News<'_>; 5] = [
        &|world| world.open(LEAD, Some(7)),
        &|world| world.write(&chat(vec![turn(100, None)])),
        &|world| world.note(note(Kind::Asks, 1000)),
        &|world| world.open(REVIEWER, Some(7)),
        &|world| world.write(&reviewer(LEAD, vec![turn(1015, None)])),
    ];
    for apart in [0, 40, 180] {
        in_every_order(1020, apart, &news, |mut world| {
            world.until(8000);
            assert_eq!(world.does(LEAD), Some(WORKS));
            // The reviewer has answered, and what it allowed runs for long.
            world.write(&reviewer(LEAD, vec![turn(1015, Some(8000))]));
            world.until(90_000);
            assert_eq!(world.does(LEAD), Some(WORKS));
            assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
            let reviewer = id(REVIEWER).to_string();
            assert!(!world.seen.contains_key(&reviewer), "It is no agent");
        });
    }
}

#[test]
fn a_reviewer_whose_line_nobody_reported_is_found_before_the_call() {
    let mut world = World::new(500);
    world.find_open(&[(LEAD, Some(7)), (REVIEWER, Some(7))], Some(-9000));
    world.write(&chat(vec![turn(100, None)]));
    world.write(&reviewer(LEAD, vec![]));
    world.until(1000);
    world.note(note(Kind::Asks, 1000));
    world.until(1100);
    world.put(&reviewer(LEAD, vec![turn(1010, None)]));
    world.until(5000);
    assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
}

#[test]
fn a_review_that_fails_makes_it_a_call_and_an_answer_ends_that() {
    let news: [News<'_>; 5] = [
        &|world| world.open(LEAD, Some(7)),
        &|world| world.write(&chat(vec![turn(100, None)])),
        &|world| world.note(note(Kind::Asks, 1000)),
        &|world| world.open(REVIEWER, Some(7)),
        &|world| world.write(&reviewer(LEAD, vec![turn(1015, None)])),
    ];
    let failed = Turn {
        failed: Some(Failure::ForGood),
        ..turn(1015, Some(7000))
    };
    for is_closed in [false, true] {
        in_every_order(1020, 40, &news, |mut world| {
            world.until(7000);
            assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
            // Codex lets go of a reviewer that failed, right after its last line.
            if is_closed {
                world.put(&reviewer(LEAD, vec![failed.clone()]));
                world.close(REVIEWER);
            } else {
                world.write(&reviewer(LEAD, vec![failed.clone()]));
            }
            assert_eq!(world.does(LEAD), Some(CALLS), "It turns at that moment");
            world.until(60_000);
            assert_eq!(world.does(LEAD), Some(CALLS));

            world.outputs.insert(at(60_000));
            world.write(&chat(vec![turn(100, None)]));
            assert_eq!(world.does(LEAD), Some(WORKS), "A person answered");
        });
    }
}

#[test]
fn an_answer_that_is_on_file_before_its_note_is_heard_of_makes_no_call() {
    let news: [News<'_>; 3] = [
        &|world| world.open(LEAD, Some(7)),
        &|world| {
            world.outputs.insert(at(1500));
            world.write(&chat(vec![turn(100, None)]));
        },
        &|world| world.note(note(Kind::Asks, 1000)),
    ];
    in_every_order(4000, 100, &news, |mut world| {
        world.until(9000);
        assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
    });
}

#[test]
fn a_chat_that_was_killed_while_its_prompt_waits_is_calm_when_it_is_opened_again() {
    for process in [Some(8), None] {
        let mut world = World::new(500);
        world.open(LEAD, process.map(|_| 7));
        world.write(&chat(vec![turn(100, None)]));
        world.note(note(Kind::Asks, 1000));
        world.until(5000);
        assert_eq!(world.does(LEAD), Some(CALLS));
        world.close(LEAD);
        assert_eq!(world.does(LEAD), None, "Nobody has it open");
        world.until(9000);
        world.open(LEAD, process);
        world.until(20_000);
        assert_eq!(world.does(LEAD), Some(State::Idle));
        // And it can call again.
        world.write(&chat(vec![turn(100, Some(20_000)), turn(20_000, None)]));
        world.note(note(Kind::Asks, 21_000));
        world.until(23_000);
        assert_eq!(world.does(LEAD), Some(CALLS));
    }
}

#[test]
fn a_chat_that_was_killed_before_we_started_is_calm_by_the_age_of_its_program() {
    let start = |began: i64| {
        let mut world = World::new(90_000);
        world.put(&chat(vec![turn(100, None)]));
        world.note(note(Kind::Asks, 1000));
        world.find_open(&[(LEAD, Some(7))], Some(began));
        world.until(95_000);
        world.does(LEAD)
    };
    assert_eq!(start(80_000), Some(State::Idle));
    assert_eq!(start(-5000), Some(CALLS), "This program asked itself");
}

#[test]
fn a_program_that_took_a_chat_over_while_nobody_looked_did_not_ask() {
    let mut world = World::new(500);
    world.find_open(&[(LEAD, Some(7))], Some(-9000));
    world.write(&chat(vec![turn(100, None)]));
    world.note(note(Kind::Asks, 1000));
    world.until(5000);
    assert_eq!(world.does(LEAD), Some(CALLS));
    // The same one goes on.
    world.find_open(&[(LEAD, Some(7))], Some(-9000));
    assert_eq!(world.does(LEAD), Some(CALLS));
    world.until(9000);
    // This one is older than the turn, but was not the one that had it.
    world.find_open(&[(LEAD, Some(8))], Some(-9000));
    world.until(12_000);
    assert_eq!(world.does(LEAD), Some(State::Idle));
}

#[test]
fn what_a_closed_reviewer_allowed_goes_on_until_the_chat_is_closed_too() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    world.open(REVIEWER, Some(7));
    world.write(&chat(vec![turn(100, None)]));
    world.write(&reviewer(LEAD, vec![turn(1010, Some(4000))]));
    world.note(note(Kind::Asks, 1000));
    world.until(5000);
    world.close(REVIEWER);
    world.until(90_000);
    assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
    world.close(LEAD);
    world.settle();
    assert!(world.chats.is_empty());
}

/// Its first line was not read yet when it closed, so nobody knew that it was one.
#[test]
fn a_reviewer_that_closes_before_its_file_was_read_counts() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    world.write(&chat(vec![turn(100, None)]));
    world.note(note(Kind::Asks, 1000));
    world.until(1100);
    world.open(REVIEWER, Some(7));
    world.put(&reviewer(LEAD, vec![turn(1010, Some(1050))]));
    world.close(REVIEWER);
    world.until(90_000);
    assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
}

/// A slow disk must not hide a call, and one that never answers is not calm either.
#[test]
fn a_file_that_cannot_be_read_hides_no_call_of_another_chat() {
    let mut world = World::new(500);
    world.find_open(&[(LEAD, Some(7)), (SUBAGENT, Some(7))], Some(-9000));
    world.write(&chat(vec![turn(100, None)]));
    world.write(&subagent(vec![]));
    world.files.get_mut(&id(SUBAGENT).to_string()).unwrap().says = Err(ErrorKind::PermissionDenied);
    world.note(note(Kind::Asks, 1000));
    let agents = world.until(3001);
    assert_eq!(world.does(LEAD), Some(CALLS));
    assert!(agents.is_settling);
    let agents = world.until(3600);
    assert!(!agents.is_settling, "It is given up on");
    assert_eq!(world.does(SUBAGENT), Some(State::Unknown));

    world.write(&subagent(vec![turn(200, None)]));
    world.until(20_000);
    assert_eq!(world.does(SUBAGENT), Some(WORKS));
}

#[test]
fn a_chat_that_could_be_read_and_now_cannot_is_unknown_and_not_calm() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    world.write(&chat(vec![turn(100, Some(400))]));
    assert_eq!(world.does(LEAD), Some(State::Idle));
    let path = world.put(&chat(vec![]));
    let lead = id(LEAD).to_string();
    world.files.get_mut(&lead).unwrap().says = Err(ErrorKind::PermissionDenied);
    world.chats.written(&lead, &path, world.now());
    world.until(3400);
    assert_eq!(world.does(LEAD), Some(State::Idle), "It may be one moment");
    world.until(3600);
    assert_eq!(world.does(LEAD), Some(State::Unknown));
}

#[test]
fn a_chat_shows_with_its_first_line_and_leaves_when_its_file_is_gone_for_good() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    assert_eq!(world.does(LEAD), None, "Nobody wrote into it");
    let path = world.put(&chat(vec![]));
    let lead = id(LEAD).to_string();
    let whole = world.files[&lead].clone();
    world.files.get_mut(&lead).unwrap().says = Ok(None);
    world.chats.written(&lead, &path, world.now());
    world.until(5000);
    assert_eq!(world.does(LEAD), None, "Its first line is not whole");
    world.files.insert(lead.clone(), whole.clone());
    world.chats.written(&lead, &path, world.now());
    assert_eq!(world.does(LEAD), Some(State::Idle));

    world.files.remove(&lead);
    world.chats.written(&lead, &path, world.now());
    world.until(5500);
    assert_eq!(world.does(LEAD), Some(State::Idle), "Another one may come");
    world.until(6100);
    assert_eq!(world.does(LEAD), None);
    world.files.insert(lead.clone(), whole);
    world.chats.written(&lead, &path, world.now());
    assert_eq!(world.does(LEAD), Some(State::Idle));
}

/// Codex begins another file for a chat whose last turns were taken back. What waits in the old one is over.
#[test]
fn the_newer_one_of_two_files_counts() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    let asks = Question {
        id: "question".to_owned(),
        asked_at: at(200),
    };
    world.write(&Thread {
        questions: vec![asks],
        ..chat(vec![turn(100, None)])
    });
    world.note(note(Kind::Asks, 1000));
    world.until(5000);
    assert_eq!(world.does(LEAD), Some(CALLS));
    let lead = id(LEAD).to_string();
    let newer = OnFile {
        path: PathBuf::from("newer.jsonl"),
        says: Ok(Some(chat(vec![turn(50, Some(90))]))),
    };
    let path = newer.path.clone();
    world.files.insert(lead.clone(), newer);
    world.chats.written(&lead, &path, world.now());
    assert_eq!(world.does(LEAD), Some(State::Idle));
}

#[test]
fn a_subagent_calls_by_itself_and_leaves_with_its_turn_or_its_chat() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    world.open(SUBAGENT, Some(7));
    world.write(&chat(vec![turn(100, Some(300))]));
    world.write(&subagent(vec![turn(200, None)]));
    assert_eq!(world.does(SUBAGENT), Some(WORKS));
    world.note(Note {
        subagent: Some(id(SUBAGENT)),
        ..note(Kind::Asks, 1000)
    });
    world.until(3000);
    assert_eq!(world.does(SUBAGENT), Some(CALLS));
    assert_eq!(world.does(LEAD), Some(State::Idle));

    // The reviewer of the chat answers nothing for its subagent.
    world.open(REVIEWER, Some(7));
    world.write(&reviewer(LEAD, vec![turn(1010, None)]));
    assert_eq!(world.does(SUBAGENT), Some(CALLS));
    world.write(&reviewer(SUBAGENT, vec![turn(1010, None)]));
    assert_eq!(world.does(SUBAGENT), Some(WORKS));

    world.write(&subagent(vec![turn(200, Some(3000))]));
    assert_eq!(world.does(SUBAGENT), None);
    world.write(&subagent(vec![turn(200, Some(3000)), turn(3100, None)]));
    assert_eq!(world.does(SUBAGENT), Some(WORKS));
    world.close(LEAD);
    world.close(SUBAGENT);
    world.close(REVIEWER);
    assert!(world.until(9000).all.is_empty());
}

#[test]
fn a_subagent_whose_chat_nobody_has_open_can_still_call() {
    let mut world = World::new(500);
    world.open(SUBAGENT, Some(7));
    world.write(&subagent(vec![turn(200, None)]));
    world.note(Note {
        subagent: Some(id(SUBAGENT)),
        ..note(Kind::Asks, 1000)
    });
    world.until(2400);
    assert_eq!(world.does(SUBAGENT), None, "Its chat may be on its way");
    world.until(2600);
    assert_eq!(world.does(SUBAGENT), Some(CALLS));
    assert_eq!(world.does(LEAD), Some(State::Idle));
    world.open(LEAD, Some(7));
    world.write(&chat(vec![turn(100, None)]));
    assert_eq!(world.does(LEAD), Some(WORKS));
    assert_eq!(world.does(SUBAGENT), Some(CALLS));
}

fn is_unseen(world: &mut World, made: i64) -> bool {
    world.settle().all[&id(made).to_string()].prompts_unseen
}

#[test]
fn a_chat_in_which_the_hook_does_not_speak_says_so_after_its_time() {
    let mut world = World::new(150);
    world.open(LEAD, Some(7));
    world.open(SUBAGENT, Some(7));
    world.write(&chat(vec![turn(100, None)]));
    world.write(&subagent(vec![turn(200, None)]));
    world.until(5050);
    assert!(!is_unseen(&mut world, LEAD), "It may still speak");
    world.until(5100);
    assert!(is_unseen(&mut world, LEAD));
    assert!(is_unseen(&mut world, SUBAGENT), "It goes by its chat");
    world.note(note(Kind::Turn, 5200));
    assert!(!is_unseen(&mut world, LEAD));
    assert!(!is_unseen(&mut world, SUBAGENT));
    // Its next turn begins, and the hook is late.
    world.write(&chat(vec![turn(100, Some(8000)), turn(9000, None)]));
    world.until(11_300);
    world.note(note(Kind::Turn, 11_300));
    world.until(20_000);
    assert!(!is_unseen(&mut world, LEAD));
}

#[test]
fn an_idle_chat_and_one_that_answers_itself_miss_nothing() {
    for (answers_itself, ended) in [(true, None), (false, Some(300))] {
        let mut world = World::new(500);
        world.is_hook_heard = false;
        world.open(LEAD, Some(7));
        world.write(&Thread {
            answers_itself,
            ..chat(vec![turn(100, ended)])
        });
        world.note(note(Kind::Asks, 200));
        world.until(20_000);
        assert!(!is_unseen(&mut world, LEAD));
        assert!(!world.was_ever(LEAD, CALLS));
    }
}

#[test]
fn notes_that_cannot_be_read_are_missed_at_once_and_the_known_call_stays() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    world.write(&chat(vec![turn(100, None)]));
    world.note(note(Kind::Turn, 150));
    world.note(note(Kind::Asks, 1000));
    world.until(4000);
    assert_eq!(world.does(LEAD), Some(CALLS));
    world.is_hook_heard = false;
    world.chats.want_notes();
    assert!(is_unseen(&mut world, LEAD));
    assert_eq!(world.does(LEAD), Some(CALLS));
}

#[test]
fn a_clock_that_was_set_back_delays_no_call_for_long() {
    let mut world = World::new(1000);
    world.open(LEAD, Some(7));
    world.write(&chat(vec![turn(100, None)]));
    // The note is an hour ahead.
    world.note(note(Kind::Asks, 3_600_000));
    world.until(2100);
    assert_eq!(world.does(LEAD), Some(CALLS));
}

#[test]
fn an_old_thread_is_looked_for_everywhere_and_a_new_one_is_not() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    assert!(world.chats.order().unwrap().everywhere.is_empty());
    let mut world = World::new(3_600_000);
    world.open(LEAD, Some(7));
    let order = world.chats.order().unwrap();
    assert_eq!(order.everywhere, BTreeSet::from([id(LEAD).to_string()]));
    assert_eq!(world.chats.order(), None, "Once is enough");
}

#[test]
fn a_read_from_before_a_new_opening_is_passed_over() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    world.write(&chat(vec![turn(100, None)]));
    let order = world.chats.order().unwrap();
    let seen = world.look(&order);
    let now = world.now();
    world.chats.see(seen, now.instant, now);
    let old = world.chats.reads(now).pop().unwrap();
    world.close(LEAD);
    world.open(LEAD, Some(8));
    let done = Done {
        thread: old.thread,
        visit: old.visit,
        result: Ok(Some(chat(vec![turn(100, None)]))),
        judged: Vec::new(),
    };
    // The read of the new opening runs already.
    let order = world.chats.order().unwrap();
    let seen = world.look(&order);
    world.chats.see(seen, now.instant, now);
    assert_eq!(world.chats.reads(now).len(), 1);
    world.chats.take_read(done, now);
    assert!(world.chats.agents(now).all.is_empty());
}

/// The reviewer's file cannot be read for a moment, right when the prompt's second is over.
#[test]
fn a_call_waits_a_little_for_a_file_that_may_say_who_answers() {
    let mut world = World::new(500);
    world.find_open(&[(LEAD, Some(7)), (REVIEWER, Some(7))], Some(-9000));
    world.write(&chat(vec![turn(100, None)]));
    world.write(&reviewer(LEAD, vec![]));
    world.until(1000);
    world.note(note(Kind::Asks, 1000));
    world.until(1100);
    world.put(&reviewer(LEAD, vec![turn(1010, None)]));
    let reviewer = id(REVIEWER).to_string();
    let file = world.files[&reviewer].clone();
    world.files.get_mut(&reviewer).unwrap().says = Err(ErrorKind::PermissionDenied);
    world.until(2400);
    world.files.insert(reviewer, file);
    world.until(9000);
    assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
}

#[test]
fn a_program_ends_the_turns_from_before_it_however_fast_it_opens_the_chat_again() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    world.write(&chat(vec![turn(4000, None)]));
    world.note(note(Kind::Asks, 4100));
    world.now = 4500;
    world.close(LEAD);
    world.now = 4700;
    let thread = OpenThread {
        thread: id(LEAD),
        process: Some(8),
    };
    world.chats.open(thread, Some(at(4550)), world.now());
    world.until(9000);
    assert_eq!(world.does(LEAD), Some(State::Idle));
    assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
}

#[test]
fn a_review_from_before_the_chat_was_opened_again_answers_no_new_prompt() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    world.open(REVIEWER, Some(7));
    world.write(&chat(vec![turn(100, None)]));
    world.write(&reviewer(LEAD, vec![turn(1010, None)]));
    world.until(5000);
    world.close(LEAD);
    world.until(9000);
    world.open(LEAD, Some(7));
    world.write(&chat(vec![turn(100, Some(9100)), turn(9100, None)]));
    world.note(note(Kind::Asks, 10_000));
    world.until(12_000);
    assert_eq!(world.does(LEAD), Some(CALLS));
}

#[test]
fn a_chat_from_before_we_watched_has_only_the_turns_of_its_last_opening() {
    for (watched_since, state) in [(-10, WORKS), (1000, State::Idle)] {
        let mut world = World::new(watched_since);
        world.find_open(&[], None);
        world.put(&chat(vec![turn(100, None)]));
        world.now = 4000;
        world.open(LEAD, None);
        assert_eq!(world.does(LEAD), Some(state));
    }
}

/// What another command says while the reviewer decides is no answer of a person, and may look like one.
#[test]
fn an_output_during_a_review_that_fails_hides_no_call() {
    let news: [News<'_>; 5] = [
        &|world| world.open(LEAD, Some(7)),
        &|world| {
            world.outputs.insert(at(4000));
            world.write(&chat(vec![turn(100, None)]));
        },
        &|world| world.note(note(Kind::Asks, 1000)),
        &|world| world.open(REVIEWER, Some(7)),
        &|world| world.write(&reviewer(LEAD, vec![turn(1015, None)])),
    ];
    in_every_order(4000, 40, &news, |mut world| {
        world.until(7000);
        assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
        let failed = Turn {
            failed: Some(Failure::ForGood),
            ..turn(1015, Some(7000))
        };
        world.write(&reviewer(LEAD, vec![failed]));
        assert_eq!(world.does(LEAD), Some(CALLS), "{:?}", world.seen);
        world.until(60_000);
        assert_eq!(world.does(LEAD), Some(CALLS));
        world.outputs.insert(at(60_000));
        world.write(&chat(vec![turn(100, None)]));
        world.until(90_000);
        assert_eq!(world.does(LEAD), Some(WORKS));
    });
}

/// OpsFloor may start after all of it, and then reads every file at once.
#[test]
fn a_review_that_failed_and_was_answered_long_ago_makes_no_call() {
    for (answered_at, state) in [(4000, CALLS), (9000, WORKS)] {
        let mut world = World::new(90_000);
        world.outputs.insert(at(answered_at));
        world.put(&chat(vec![turn(100, None)]));
        let failed = Turn {
            failed: Some(Failure::ForGood),
            ..turn(1015, Some(7000))
        };
        world.put(&reviewer(LEAD, vec![failed]));
        world.note(note(Kind::Asks, 1000));
        world.find_open(&[(LEAD, Some(7)), (REVIEWER, Some(7))], Some(-9000));
        world.until(95_000);
        assert_eq!(world.does(LEAD), Some(state));
        assert_eq!(world.was_ever(LEAD, CALLS), state == CALLS);
    }
}

/// The reviewer's end is read first, and the file of the chat has yet to be asked whether a person has answered since.
#[test]
fn a_prompt_is_not_decided_before_the_file_was_asked_about_the_time_after_the_review() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    world.open(REVIEWER, Some(7));
    world.write(&chat(vec![turn(100, None)]));
    world.write(&reviewer(LEAD, vec![turn(1015, None)]));
    world.note(note(Kind::Asks, 1000));
    world.until(7000);
    let failed = Turn {
        failed: Some(Failure::ForGood),
        ..turn(1015, Some(7000))
    };
    world.write(&reviewer(LEAD, vec![failed.clone()]));
    let now = world.now();
    let read = world.chats.reads(now).pop().unwrap();
    let done = Done {
        thread: read.thread,
        visit: read.visit,
        result: Ok(Some(reviewer(LEAD, vec![failed]))),
        judged: Vec::new(),
    };
    world.chats.take_read(done, now);
    world.chats.keep_up(now);
    let agents = world.chats.agents(now);
    assert!(agents.is_settling);
    assert_eq!(
        agents.all[&id(LEAD).to_string()].state,
        Some(WORKS),
        "It is a call only when nobody has answered"
    );
    assert_eq!(world.does(LEAD), Some(CALLS));
}

/// Codex tries again after some errors, and each time it can be in another thread of its reviewer.
#[test]
fn a_review_that_is_tried_again_is_no_call_until_the_last_one_fails() {
    const NEXT: i64 = 30;
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    world.open(REVIEWER, Some(7));
    world.write(&chat(vec![turn(100, None)]));
    world.write(&reviewer(LEAD, vec![turn(1015, None)]));
    world.note(note(Kind::Asks, 1000));
    world.until(3000);
    let fails = |failure, began, ended| Turn {
        failed: Some(failure),
        ..turn(began, Some(ended))
    };
    world.write(&reviewer(
        LEAD,
        vec![fails(Failure::TriedAgain, 1015, 3000)],
    ));
    world.close(REVIEWER);
    world.until(3500);
    let next = |turn: Turn| Thread {
        id: id(NEXT).to_string(),
        ..reviewer(LEAD, vec![turn])
    };
    world.open(NEXT, Some(7));
    world.write(&next(turn(3300, None)));
    world.until(6000);
    assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
    world.write(&next(fails(Failure::ForGood, 3300, 6000)));
    assert_eq!(world.does(LEAD), Some(CALLS));
}

/// Seen with a real Codex on 2026-12-30: another chat was opened right after the call, and the light was calm for 6 milliseconds.
#[test]
fn a_thread_that_is_opened_later_takes_no_call_back() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    world.write(&chat(vec![turn(100, None)]));
    world.until(1000);
    world.note(note(Kind::Asks, 1000));
    world.until(2100);
    assert_eq!(world.does(LEAD), Some(CALLS));
    world.open(REVIEWER, Some(8));
    let now = world.now();
    world.chats.keep_up(now);
    let agents = world.chats.agents(now);
    assert_eq!(agents.all[&id(LEAD).to_string()].state, Some(CALLS));
}

/// That review failed.
fn failed(began: i64, ended: i64) -> Turn {
    Turn {
        failed: Some(Failure::ForGood),
        ..turn(began, Some(ended))
    }
}

/// Seen with a real Codex on 2026-12-30: a review outlives the turn that asked, and when it fails, Codex asks the person in the turn that runs then.
/// When none runs, it asks nobody.
#[test]
fn after_a_review_that_outlives_its_turn_the_person_is_asked_in_the_next_one() {
    for fails_at in [1023, 9015, 16_015] {
        for (next_turn, calls_from) in [
            (None, None),
            (Some(fails_at - 3), Some(fails_at)),
            (Some(fails_at), Some(fails_at)),
            (Some(fails_at + 1), None),
            (Some(40_000), None),
        ] {
            let mut world = World::new(500);
            world.open(LEAD, Some(7));
            world.open(REVIEWER, Some(7));
            world.write(&chat(vec![turn(100, None)]));
            world.write(&reviewer(LEAD, vec![turn(1015, None)]));
            world.until(1000);
            world.note(note(Kind::Asks, 1000));
            // The turn that asked is over before its review.
            world.write(&chat(vec![turn(100, Some(1018))]));
            let mut news = vec![(fails_at, None)];
            news.extend(next_turn.map(|began| (began, Some(began))));
            news.sort_unstable();
            for (moment, began) in news {
                world.until(moment);
                if let Some(began) = began {
                    world.write(&chat(vec![turn(100, Some(1018)), turn(began, None)]));
                } else {
                    world.write(&reviewer(LEAD, vec![failed(1015, moment)]));
                }
            }
            world.until(60_000);
            let seen = &world.seen[&id(LEAD).to_string()];
            let called = seen.iter().find(|(_, state)| *state == Some(CALLS));
            // Within the first second after the note a reviewer may still take it.
            let calls_from = calls_from.map(|from: i64| from.max(2000));
            assert_eq!(
                called.map(|(from, _)| *from),
                calls_from,
                "Failed at {fails_at}, next turn {next_turn:?}: {seen:?}"
            );
            if let Some(began) = next_turn.filter(|_| calls_from.is_some()) {
                world.outputs.insert(at(60_000));
                world.write(&chat(vec![turn(100, Some(1018)), turn(began, None)]));
                assert_eq!(world.does(LEAD), Some(WORKS), "A person answered");
            }
        }
    }
}

#[test]
fn a_prompt_after_a_review_that_failed_is_found_in_whatever_order_it_is_heard_of() {
    for (began, does) in [(6999, CALLS), (7001, WORKS)] {
        let next = chat(vec![turn(100, Some(6000)), turn(began, None)]);
        let news: [News<'_>; 5] = [
            &|world| world.open(LEAD, Some(7)),
            &|world| world.write(&next),
            &|world| world.note(note(Kind::Asks, 1000)),
            &|world| world.open(REVIEWER, Some(7)),
            &|world| world.write(&reviewer(LEAD, vec![failed(1015, 7000)])),
        ];
        for apart in [0, 40, 700] {
            in_every_order(8002, apart, &news, |mut world| {
                world.until(20_000);
                assert_eq!(world.does(LEAD), Some(does), "{began}: {:?}", world.seen);
            });
        }
    }
}

/// A long chat has hundreds of them, and to ask about each one after each line took a whole core.
#[test]
fn nobody_asks_again_about_a_prompt_that_the_reviewer_has_answered() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    world.open(REVIEWER, Some(7));
    world.write(&chat(vec![turn(100, None)]));
    world.write(&reviewer(LEAD, vec![turn(1010, None)]));
    world.note(note(Kind::Asks, 1000));
    world.until(3000);
    let is_passed_over = |world: &World| {
        let notes = &world.chats.asked[&id(LEAD).to_string()];
        notes.values().all(|asked| asked.is_reviewed)
    };
    assert!(!is_passed_over(&world));
    world.write(&reviewer(LEAD, vec![turn(1010, Some(3000))]));
    world.settle();
    assert!(is_passed_over(&world));
    // The next one is asked about all the same.
    world.until(4000);
    world.note(note(Kind::Asks, 4000));
    world.until(6000);
    assert!(!is_passed_over(&world));
    assert_eq!(world.does(LEAD), Some(CALLS));
}

#[test]
fn a_look_that_failed_is_made_again_everywhere() {
    let mut world = World::new(3_600_000);
    world.open(LEAD, Some(7));
    let all = BTreeSet::from([id(LEAD).to_string()]);
    assert_eq!(world.chats.order().unwrap().everywhere, all);
    world.chats.begin_afresh(world.now());
    let order = world.chats.order().unwrap();
    assert!(order.afresh);
    assert_eq!((order.near, order.everywhere), (all.clone(), all));
}

/// It can be in the folder of a later day, and an older one where the ID says.
#[test]
fn a_file_that_was_gone_is_looked_for_everywhere() {
    let mut world = World::new(500);
    world.open(LEAD, Some(7));
    world.write(&chat(vec![turn(100, None)]));
    world.settle();
    world.chats.look_again(world.now());
    assert!(world.chats.order().unwrap().everywhere.is_empty());

    world.files.clear();
    world.chats.look_again(world.now());
    assert!(world.until(5000).all.is_empty());
    world.chats.look_again(world.now());
    let order = world.chats.order().unwrap();
    assert_eq!(order.everywhere, BTreeSet::from([id(LEAD).to_string()]));
}

/// Somebody closes a chat, sets the clock back by an hour, and goes on with that chat.
#[test]
fn a_clock_that_was_set_back_ends_no_turn_that_is_still_to_come() {
    let hour = 3_600_000;
    for is_seen_closing in [true, false] {
        let mut world = World::new(500);
        world.find_open(&[(LEAD, Some(7))], None);
        world.write(&chat(vec![turn(100, Some(200))]));
        world.until(10_000);
        world.chats.hear_the_same(world.now());
        if is_seen_closing {
            world.close(LEAD);
        }
        world.set_back_by = hour;
        world.until(11_000);
        if is_seen_closing {
            world.open(LEAD, Some(8));
        } else {
            world.find_open(&[(LEAD, Some(8))], None);
        }
        world.until(20_000);
        let began = 20_000 - hour;
        world.write(&chat(vec![turn(100, Some(200)), turn(began, None)]));
        world.note(note(Kind::Asks, began + 100));
        world.until(30_000);
        assert_eq!(world.does(LEAD), Some(CALLS), "{is_seen_closing}");
    }
}

/// Somebody opens the chat of a subagent that calls, and its file cannot be read for a while.
#[test]
fn a_subagent_goes_on_calling_while_its_chat_is_opened() {
    let mut world = World::new(500);
    world.open(SUBAGENT, Some(7));
    world.write(&subagent(vec![turn(200, None)]));
    world.note(Note {
        subagent: Some(id(SUBAGENT)),
        ..note(Kind::Asks, 1000)
    });
    world.until(5000);
    assert_eq!(world.does(SUBAGENT), Some(CALLS));
    let before = world.seen[&id(SUBAGENT).to_string()].len();

    world.put(&chat(vec![turn(100, None)]));
    let lead = id(LEAD).to_string();
    let file = world.files[&lead].clone();
    world.files.get_mut(&lead).unwrap().says = Err(ErrorKind::PermissionDenied);
    world.open(LEAD, Some(7));
    // The look is not done yet.
    let agents = world.chats.agents(world.now());
    assert!(agents.all.contains_key(&id(SUBAGENT).to_string()));
    world.until(7000);
    assert_eq!(world.does(LEAD), Some(State::Idle));
    world.until(9000);
    assert_eq!(world.does(LEAD), Some(State::Unknown));
    world.files.insert(lead, file);
    world.until(20_000);
    assert_eq!(world.does(LEAD), Some(WORKS));
    let seen = &world.seen[&id(SUBAGENT).to_string()];
    assert_eq!(seen.len(), before, "It called all the time: {seen:?}");
}

/// The lead's or the subagent's thread with an open call for more access from this moment.
fn asking(thread: Thread, called_at: i64) -> Thread {
    asking_for(AsksFor::Access, thread, called_at)
}

fn asking_for(what: AsksFor, thread: Thread, called_at: i64) -> Thread {
    Thread {
        asking: vec![Asking {
            id: format!("call-{called_at}"),
            asked_at: at(called_at),
            what,
            sure_after: SignedDuration::ZERO,
        }],
        ..thread
    }
}

#[test]
fn an_open_call_for_more_access_is_a_call_without_any_hook() {
    let news: [News<'_>; 2] = [&|world| world.open(LEAD, Some(7)), &|world| {
        world.write(&asking(chat(vec![turn(100, None)]), 1000));
    }];
    for is_hook_heard in [true, false] {
        for apart in [0, 40, 700] {
            in_every_order(1010, apart, &news, |mut world| {
                world.is_hook_heard = is_hook_heard;
                world.until(60_000);
                assert_eq!(world.does(LEAD), Some(CALLS));
                let seen = &world.seen[&id(LEAD).to_string()];
                let (since, _) = seen.last().unwrap();
                assert_eq!(*since, 2000, "{seen:?}");
                // Another note takes nothing from it
                world.note(note(Kind::Turn, 150));
                assert_eq!(world.does(LEAD), Some(CALLS));
                // Its output is there, and the script or the turn goes on
                world.write(&chat(vec![turn(100, None)]));
                assert_eq!(world.does(LEAD), Some(WORKS));
            });
        }
    }
}

#[test]
fn a_call_for_more_access_that_nobody_is_asked_about_never_flashes() {
    let mut world = World::new(1000);
    world.open(LEAD, Some(7));
    world.write(&asking(chat(vec![turn(100, None)]), 1000));
    world.until(1900);
    // Its output came, and nobody reported that
    world.put(&chat(vec![turn(100, None)]));
    world.until(20_000);
    assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
}

#[test]
fn a_subagent_that_asks_for_more_access_calls_by_itself() {
    let mut world = World::new(1000);
    world.open(LEAD, Some(7));
    world.open(SUBAGENT, Some(7));
    world.write(&chat(vec![turn(100, None)]));
    world.write(&asking(subagent(vec![turn(200, None)]), 1000));
    world.until(3000);
    assert_eq!(world.does(SUBAGENT), Some(CALLS));
    assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
}

#[test]
fn the_hook_and_the_file_tell_of_one_wait() {
    let news: [News<'_>; 3] = [
        &|world| world.open(LEAD, Some(7)),
        &|world| world.write(&asking(chat(vec![turn(100, None)]), 1000)),
        &|world| world.note(note(Kind::Asks, 1005)),
    ];
    in_every_order(1010, 40, &news, |mut world| {
        world.until(9000);
        assert_eq!(world.does(LEAD), Some(CALLS));
        // The answer ends both at once
        world.outputs.insert(at(9000));
        world.write(&chat(vec![turn(100, None)]));
        world.until(20_000);
        assert_eq!(world.does(LEAD), Some(WORKS));
        let calls = &world.seen[&id(LEAD).to_string()];
        let calls = calls.iter().filter(|(_, state)| *state == Some(CALLS));
        assert_eq!(calls.count(), 1, "{:?}", world.seen);
    });
}

#[test]
fn more_access_that_the_reviewer_answers_is_nobodys_call() {
    let news: [News<'_>; 4] = [
        &|world| world.open(LEAD, Some(7)),
        &|world| world.write(&asking(chat(vec![turn(100, None)]), 1000)),
        &|world| world.open(REVIEWER, Some(7)),
        &|world| world.write(&reviewer(LEAD, vec![turn(1006, None)])),
    ];
    in_every_order(1010, 40, &news, |mut world| {
        world.until(4000);
        world.write(&reviewer(LEAD, vec![turn(1006, Some(4000))]));
        // The script goes on for long
        world.until(90_000);
        assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
    });
}

#[test]
fn more_access_goes_to_the_person_when_the_review_fails() {
    let mut world = World::new(1000);
    world.open(LEAD, Some(7));
    world.open(REVIEWER, Some(7));
    world.write(&asking(chat(vec![turn(100, None)]), 1000));
    world.write(&reviewer(LEAD, vec![turn(1006, None)]));
    world.until(5000);
    assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
    world.write(&reviewer(LEAD, vec![failed(1006, 5000)]));
    world.until(5010);
    assert_eq!(world.does(LEAD), Some(CALLS));
}

#[test]
fn a_script_that_works_before_it_asks_the_reviewer_calls_only_until_then() {
    let mut world = World::new(1000);
    world.open(LEAD, Some(7));
    world.open(REVIEWER, Some(7));
    world.write(&asking(chat(vec![turn(100, None)]), 1000));
    world.write(&reviewer(LEAD, vec![turn(200, Some(300))]));
    world.until(8000);
    // Nothing on file says that nobody is asked yet
    assert_eq!(world.does(LEAD), Some(CALLS));
    for ended_at in [None, Some(9000)] {
        let turns = vec![turn(200, Some(300)), turn(8000, ended_at)];
        world.write(&reviewer(LEAD, turns));
        assert_eq!(world.does(LEAD), Some(WORKS));
    }
    world.until(60_000);
    assert_eq!(world.does(LEAD), Some(WORKS));
}

#[test]
fn a_chat_that_was_killed_while_it_asked_for_more_access_is_calm_when_it_is_opened_again() {
    let mut world = World::new(1000);
    world.open(LEAD, Some(7));
    // The output never comes
    let killed = asking(chat(vec![turn(100, None)]), 1000);
    world.write(&killed);
    world.until(5000);
    assert_eq!(world.does(LEAD), Some(CALLS));
    world.close(LEAD);
    assert_eq!(world.does(LEAD), None);
    world.until(9000);
    world.open(LEAD, Some(8));
    world.until(20_000);
    assert_eq!(world.does(LEAD), Some(State::Idle));
    let again = chat(vec![turn(100, Some(20_000)), turn(20_000, None)]);
    world.write(&asking(again, 21_000));
    world.until(23_000);
    assert_eq!(world.does(LEAD), Some(CALLS));
}

#[test]
fn a_question_on_which_the_turn_waits_calls_for_an_answer() {
    let answer = Some(State::Waiting(Some(WaitingFor::Answer)));
    let news: [News<'_>; 3] = [
        &|world| world.open(LEAD, Some(7)),
        &|world| {
            let chat = chat(vec![turn(100, None)]);
            world.write(&asking_for(AsksFor::Question, chat, 1000));
        },
        // It answers prompts, and never a question
        &|world| {
            world.open(REVIEWER, Some(7));
            world.write(&reviewer(LEAD, vec![turn(900, None)]));
        },
    ];
    in_every_order(1010, 40, &news, |mut world| {
        world.until(60_000);
        assert_eq!(world.does(LEAD), answer);
        let (since, _) = *world.seen[&id(LEAD).to_string()].last().unwrap();
        assert_eq!(since, 2000, "{:?}", world.seen);
        world.write(&reviewer(LEAD, vec![turn(900, Some(60_000))]));
        world.until(61_000);
        assert_eq!(world.does(LEAD), answer);
        world.write(&chat(vec![turn(100, None)]));
        assert_eq!(world.does(LEAD), Some(WORKS));
        assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
    });
}

#[test]
fn a_question_and_a_prompt_are_one_call_for_permission() {
    let mut world = World::new(1000);
    world.open(LEAD, Some(7));
    let mut both = asking_for(AsksFor::Question, chat(vec![turn(100, None)]), 1000);
    both.asking.extend(asking(chat(vec![]), 1000).asking);
    world.write(&both);
    world.until(3000);
    assert_eq!(world.does(LEAD), Some(CALLS));
}

#[test]
fn a_question_that_codex_refuses_never_flashes() {
    let mut world = World::new(1000);
    world.open(LEAD, Some(7));
    let refused = chat(vec![turn(100, None)]);
    world.write(&asking_for(AsksFor::Question, refused, 1000));
    world.until(1010);
    world.write(&chat(vec![turn(100, None)]));
    world.until(20_000);
    let seen = &world.seen[&id(LEAD).to_string()];
    assert_eq!(seen.as_slice(), [(1000, Some(WORKS))]);
}

/// A `wait` for a script that does more than to ask gives back what there is after 11 seconds, and longer only while a person is asked.
#[test]
fn a_wait_that_outlasts_its_time_is_a_call_and_one_that_does_not_never_flashes() {
    let waits = || {
        let mut thread = asking(chat(vec![turn(100, None)]), 1000);
        for call in &mut thread.asking {
            call.sure_after = SignedDuration::from_secs(11);
        }
        thread
    };
    let mut world = World::new(1000);
    world.open(LEAD, Some(7));
    world.write(&waits());
    // Nobody waits with the first report for that
    assert!(!world.settle().is_settling);
    // Its output comes with the end of its time, and the line a moment later
    world.until(12_400);
    world.write(&chat(vec![turn(100, None)]));
    world.until(40_000);
    assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);

    let news: [News<'_>; 2] = [&|world| world.open(LEAD, Some(7)), &|world| {
        world.write(&waits());
    }];
    in_every_order(1010, 40, &news, |mut world| {
        world.until(60_000);
        assert_eq!(world.does(LEAD), Some(CALLS));
        let (since, _) = *world.seen[&id(LEAD).to_string()].last().unwrap();
        assert_eq!(since, 13_000, "{:?}", world.seen);
        world.write(&chat(vec![turn(100, None)]));
        assert_eq!(world.does(LEAD), Some(WORKS));
    });
}

#[test]
fn one_review_that_fails_among_others_of_a_script_is_a_call() {
    // One that passed before it, one that passed after it, and one that still goes on
    for others in [
        vec![turn(1006, Some(3000))],
        vec![turn(6100, Some(7000))],
        vec![turn(1006, Some(3000)), turn(6100, None)],
    ] {
        let mut world = World::new(1000);
        world.open(LEAD, Some(7));
        world.open(REVIEWER, Some(7));
        world.write(&asking(chat(vec![turn(100, None)]), 1000));
        let mut turns = others;
        turns.push(failed(3100, 6000));
        turns.sort_by_key(|turn| turn.began_at);
        world.until(1010);
        world.write(&reviewer(LEAD, turns.clone()));
        world.until(7010);
        assert_eq!(world.does(LEAD), Some(CALLS), "{turns:?}");
        world.write(&chat(vec![turn(100, None)]));
        assert_eq!(world.does(LEAD), Some(WORKS));
    }
}

#[test]
fn a_review_from_before_the_wait_that_is_open_answers_for_it() {
    let mut world = World::new(31_000);
    world.open(LEAD, Some(7));
    world.open(REVIEWER, Some(7));
    // The script went on without its first call while the reviewer was at work
    world.write(&reviewer(LEAD, vec![turn(25_000, None)]));
    world.write(&asking(chat(vec![turn(100, None)]), 31_000));
    world.until(40_000);
    world.write(&reviewer(LEAD, vec![turn(25_000, Some(40_000))]));
    world.until(60_000);
    assert!(!world.was_ever(LEAD, CALLS), "{:?}", world.seen);
}
