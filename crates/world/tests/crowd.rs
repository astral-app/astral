use std::collections::BTreeMap;

use astral_mirror::SERVER_ID;
use astral_world::{Act, Crowd, Deed, Pace, World};
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const CHAT: &str = "1580000000000001002";
const START_MS: i64 = 1_797_000_000_000;
const STEP_MS: i64 = 100;
const MINUTE_MS: i64 = 60_000;

struct Run {
    world: World,
    crowd: Crowd,
    open: String,
    done: Vec<(i64, String, &'static str, String)>,
    asked: Vec<Value>,
    most_planned: usize,
}

impl Run {
    fn new(seed: u64, pace: Pace, model: bool) -> Run {
        let mut world = World::lounge(ME, None, START_MS);
        world.take_events();

        Run {
            world,
            crowd: Crowd::new(seed, pace, model),
            open: CHAT.to_owned(),
            done: Vec::new(),
            asked: Vec::new(),
            most_planned: 0,
        }
    }

    fn hear(&mut self) {
        for event in self.world.take_events() {
            self.crowd.heard(&self.world, &event);
        }
    }

    fn content(deed: &Deed) -> String {
        match &deed.act {
            Act::Message { content, .. } | Act::Edit { content, .. } => content.clone(),
            Act::React { emoji, .. } => emoji.clone(),
            _ => String::new(),
        }
    }

    fn pass(&mut self, milliseconds: i64) {
        let until = self.world.now_ms + milliseconds;

        while self.world.now_ms < until {
            self.world.now_ms += STEP_MS;
            self.world.keep_promises();
            self.hear();

            while let Some(deed) = self.crowd.due(&self.world, &self.open) {
                let outcome =
                    self.world
                        .act(&deed.user, &deed.guild, &deed.channel, deed.act.clone());
                assert!(outcome.is_ok(), "{} {:?}", deed.kind, outcome);
                self.crowd.did(self.world.now_ms, &deed, &outcome);
                self.done.push((
                    self.world.now_ms - START_MS,
                    deed.name.clone(),
                    deed.kind,
                    Run::content(&deed),
                ));
                self.hear();
            }

            self.most_planned = self.most_planned.max(self.crowd.planned());
            self.asked.append(&mut self.crowd.asked());
        }
    }

    fn say(&mut self, content: &str) -> String {
        let act = Act::Message {
            content: content.to_owned(),
            reply: String::new(),
        };

        let sent = self
            .world
            .act(ME, SERVER_ID, CHAT, act)
            .expect("my message");
        self.hear();

        sent["id"].as_str().unwrap_or_default().to_owned()
    }

    fn count(&self, kind: &str) -> usize {
        self.done
            .iter()
            .filter(|(_, _, done, _)| *done == kind)
            .count()
    }
}

#[test]
fn the_same_seed_gives_the_same_conversation() {
    let play = |seed| {
        let mut run = Run::new(seed, Pace::Normal, false);
        run.pass(MINUTE_MS);
        run.say("Does anyone know a good theme?");
        run.pass(2 * MINUTE_MS);
        run.done
    };

    assert_eq!(play(7), play(7));
    assert_ne!(play(7), play(8));
}

#[test]
fn my_messages_usually_get_an_answer_within_a_minute() {
    let answered = (0..10)
        .filter(|seed| {
            let mut run = Run::new(*seed, Pace::Normal, false);
            run.pass(10_000);
            let asked = run.say("Can someone help me?");
            run.pass(MINUTE_MS);

            run.world.messages[CHAT]
                .values()
                .any(|message| message["message_reference"]["message_id"] == asked.as_str())
        })
        .count();

    assert!(answered >= 9, "{answered}");
}

#[test]
fn everyone_types_before_writing() {
    let mut run = Run::new(3, Pace::Busy, false);
    run.pass(10 * MINUTE_MS);
    let mut typing: BTreeMap<&str, i64> = BTreeMap::new();

    for (at, name, kind, content) in &run.done {
        match *kind {
            "typing" => {
                typing.entry(name).or_insert(*at);
            }
            "message" => {
                let since = typing.remove(name.as_str()).expect("typing first");
                assert!(at - since >= 1_000, "{name} wrote {content} at once");
            }
            _ => {}
        }
    }

    assert!(run.count("message") > 20, "{}", run.count("message"));
    assert!(run.count("react") > 0);
}

#[test]
fn a_busy_hour_stays_within_its_limits() {
    let mut run = Run::new(11, Pace::Busy, false);
    run.pass(60 * MINUTE_MS);

    assert!(
        run.most_planned <= Pace::Busy.at_once() * 3 / 2,
        "{}",
        run.most_planned
    );
    assert_eq!(run.count("join"), 8);
    assert!(run.count("message") < 1_800, "{}", run.count("message"));
    assert!(run.count("edit") > 0);

    for (_, _, _, content) in &run.done {
        assert!(
            !content.contains('{') && !content.contains('@'),
            "{content}"
        );
    }
}

#[test]
fn nobody_writes_where_they_may_not() {
    let mut run = Run::new(5, Pace::Busy, false);
    run.pass(MINUTE_MS);
    let speakers: Vec<String> = run.crowd.users().into_iter().map(str::to_owned).collect();

    for user in &speakers {
        let _ = run
            .world
            .act(user, SERVER_ID, CHAT, Act::Timeout { minutes: 60 });
    }

    let before = run.count("message") + run.count("typing");
    run.pass(MINUTE_MS);

    assert_eq!(run.count("message") + run.count("typing"), before);
}

#[test]
fn only_invented_members_ever_act() {
    let mut run = Run::new(9, Pace::Busy, false);
    let known: Vec<String> = run.world.users.keys().cloned().collect();
    run.pass(5 * MINUTE_MS);

    assert_eq!(run.crowd.users().len(), 6);

    for user in run.crowd.users() {
        assert!(!known.iter().any(|before| before == user), "{user}");
    }
}

#[test]
fn a_resting_crowd_is_silent_and_wakes_as_the_same_people() {
    let mut run = Run::new(2, Pace::Busy, false);
    run.pass(MINUTE_MS);
    let people: Vec<String> = run.crowd.users().into_iter().map(str::to_owned).collect();
    let acts = run.done.len();
    run.crowd.rest();
    run.pass(MINUTE_MS);

    assert!(
        run.done[acts..]
            .iter()
            .all(|(_, _, kind, _)| ["voice", "presence"].contains(kind))
    );
    assert_eq!(run.crowd.next_ms(run.world.now_ms), None);

    let resting = std::mem::replace(&mut run.crowd, Crowd::new(4, Pace::Busy, false));
    run.crowd =
        std::mem::replace(&mut run.crowd, Crowd::new(0, Pace::Calm, false)).following(resting);
    run.pass(MINUTE_MS);

    assert!(run.done.len() > acts);
    assert!(
        people
            .iter()
            .all(|user| run.crowd.users().contains(&user.as_str()))
    );
}

#[test]
fn the_next_moment_is_never_in_the_past() {
    let mut run = Run::new(6, Pace::Normal, false);
    run.pass(20 * MINUTE_MS);
    let now = run.world.now_ms;

    assert!(run.crowd.next_ms(now).is_some_and(|due| due > now));
}

#[test]
fn a_model_writes_the_words_or_nobody_does() {
    let mut run = Run::new(1, Pace::Busy, true);
    run.pass(15_000);
    let ask = run
        .asked
        .first()
        .cloned()
        .expect("a question for the model");

    assert_eq!(run.count("message"), 0);
    assert_eq!(ask["kind"], "line");
    assert!(ask["tone"].as_str().is_some_and(|tone| !tone.is_empty()));

    let request = run
        .asked
        .last()
        .map_or(0, |ask| ask["request"].as_u64().unwrap_or_default());
    run.crowd
        .line(run.world.now_ms, request, Some("  a line from the model "));
    run.pass(STEP_MS);

    assert_eq!(run.count("message"), 1);
    assert!(
        run.done
            .iter()
            .any(|(_, _, _, content)| content == "a line from the model")
    );

    run.crowd.line(run.world.now_ms, request, Some("too late"));
    run.pass(MINUTE_MS);
    assert_eq!(run.count("message"), 1);
    assert_eq!(json!(run.crowd.is_awake()), json!(true));
}

const JUNIPER: &str = "1300000000015000101";

fn authors(run: &Run, channel: &str) -> Vec<String> {
    run.world.messages[channel]
        .values()
        .map(|message| {
            message["author"]["id"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

#[test]
fn a_direct_message_gets_an_answer_without_a_reply_line() {
    let answered = (0..10)
        .filter(|seed| {
            let mut run = Run::new(*seed, Pace::Normal, false);
            let direct = run
                .world
                .direct_with(JUNIPER)
                .expect("a channel")
                .to_owned();
            run.open.clone_from(&direct);
            run.pass(1_000);

            let act = Act::Message {
                content: "are you there?".to_owned(),
                reply: String::new(),
            };

            run.world.act(ME, "", &direct, act).expect("my message");
            run.hear();
            run.pass(MINUTE_MS);
            let last = run.world.messages[&direct]
                .values()
                .next_back()
                .expect("a message");

            last["author"]["id"] == JUNIPER && last["message_reference"].is_null()
        })
        .count();

    assert!(answered >= 8, "{answered}");
}

#[test]
fn a_blocked_friend_stays_silent() {
    let mut run = Run::new(4, Pace::Busy, false);
    run.pass(1_000);
    run.world.set_relationship(JUNIPER, Some(2));
    let direct = run
        .world
        .direct_with(JUNIPER)
        .expect("a channel")
        .to_owned();
    let before = authors(&run, &direct).len();

    let act = Act::Message {
        content: "hello?".to_owned(),
        reply: String::new(),
    };

    run.world.act(ME, "", &direct, act).expect("my message");
    run.hear();
    run.pass(10 * MINUTE_MS);

    assert_eq!(authors(&run, &direct).len(), before + 1);
}

#[test]
fn members_live_outside_the_open_channel() {
    let mut run = Run::new(11, Pace::Busy, false);
    let mut in_voice = 0;
    let mut playing = 0;

    for _ in 0..40 {
        run.pass(MINUTE_MS);
        in_voice = in_voice.max(run.world.voices.len());
        playing = playing.max(
            run.world
                .presences
                .values()
                .filter(|presence| {
                    presence["activities"]
                        .as_array()
                        .is_some_and(|activities| !activities.is_empty())
                })
                .count(),
        );
    }

    let users: Vec<String> = run.crowd.users().into_iter().map(str::to_owned).collect();
    let elsewhere = run
        .world
        .messages
        .iter()
        .filter(|(channel, _)| *channel != CHAT && run.world.guild_of(channel).is_some())
        .any(|(channel, _)| {
            authors(&run, channel)
                .iter()
                .any(|author| users.contains(author))
        });

    assert!(elsewhere);
    assert!(in_voice > 0);
    assert!(playing > 0);
    assert!(run.count("direct") > 0);
    assert!(
        users.iter().any(|user| run.world.relationship(user) == 3),
        "nobody asked to be friends"
    );
}

#[test]
fn a_friend_does_not_write_twice_without_an_answer() {
    let mut run = Run::new(6, Pace::Busy, false);
    run.pass(60 * MINUTE_MS);

    assert!(run.count("direct") <= 3, "{}", run.count("direct"));
}

#[test]
fn accepting_a_request_starts_a_direct_message() {
    let mut run = Run::new(3, Pace::Busy, false);
    let asking = (0..60)
        .find_map(|_| {
            run.pass(MINUTE_MS);
            let users = run.crowd.users();

            users
                .into_iter()
                .find(|user| run.world.relationship(user) == 3)
                .map(str::to_owned)
        })
        .expect("a friend request");

    run.world.set_relationship(&asking, Some(1));
    run.hear();
    run.pass(MINUTE_MS);
    let direct = run
        .world
        .direct_with(&asking)
        .expect("a direct message")
        .to_owned();

    assert!(authors(&run, &direct).contains(&asking));
}

#[test]
fn a_resting_crowd_hangs_up_and_stops_playing() {
    let mut run = Run::new(11, Pace::Busy, false);

    while run.world.voices.is_empty() {
        run.pass(MINUTE_MS);
    }

    run.crowd.rest();
    run.pass(STEP_MS);

    assert!(run.world.voices.is_empty());
    assert!(run.world.presences.values().all(|presence| {
        presence["activities"]
            .as_array()
            .is_none_or(std::vec::Vec::is_empty)
    }));
    assert_eq!(run.crowd.next_ms(run.world.now_ms), None);
}
