use astral_mirror::{Notice, SERVER_ID};
use astral_world::{Act, Crowd, Pace, Part, World};
use serde_json::{Value, json};

const ME: &str = "1300000000020000100";
const SOL: &str = "1300000000020000103";
const CHAT: &str = "1580000000000001002";
const NOW: i64 = 1_797_310_000_000;
const DAY_MS: i64 = 24 * 60 * 60_000;
const TICK_MS: i64 = 500;

fn lounge() -> (World, World) {
    let mut world = World::lounge(ME, None, NOW);
    let client = world.clone();
    world.take_events();

    (world, client)
}

fn act(world: &mut World, act: Act) -> Value {
    world.act(SOL, SERVER_ID, CHAT, act).expect("it was done")
}

fn poll(world: &mut World) -> String {
    let sent = act(
        world,
        Act::Share {
            part: Part::Poll,
            content: "Tea?".to_owned(),
            reply: String::new(),
        },
    );

    sent["id"].as_str().expect("an id").to_owned()
}

fn hear(world: &mut World, client: &mut World) -> Vec<Value> {
    let events = world.take_events();

    for event in &events {
        client.receive(event);
    }

    events
}

fn vote(world: &mut World, id: &str, answers: &Value) -> u16 {
    let route = format!("/channels/{CHAT}/polls/{id}/answers/@me");

    world
        .request("PUT", &route, &json!({ "answer_ids": answers }))
        .status
}

#[test]
fn votes_are_counted_for_everyone_and_can_be_taken_back() {
    let (mut world, mut client) = lounge();
    let id = poll(&mut world);
    act(
        &mut world,
        Act::Vote {
            message: id.clone(),
            answers: vec![2],
        },
    );
    assert_eq!(vote(&mut world, &id, &json!(["2"])), 204);
    let events = hear(&mut world, &mut client);
    assert_eq!(events.last().expect("a vote")["t"], "MESSAGE_POLL_VOTE_ADD");
    assert!(events[0]["d"]["poll_votes"].is_null());

    for side in [&world, &client] {
        let shown = side.shown_message(side.message(CHAT, &id).expect("the poll"));
        let shown = shown.poll.expect("a poll");
        assert_eq!((shown.answers[1].votes, shown.answers[1].percent), (2, 100));
        assert!(shown.answers[1].voted);
    }

    let voters = world.request(
        "GET",
        &format!("/channels/{CHAT}/polls/{id}/answers/2"),
        &Value::Null,
    );
    assert_eq!(voters.body["users"].as_array().map(Vec::len), Some(2));

    assert_eq!(vote(&mut world, &id, &json!([])), 204);
    let events = hear(&mut world, &mut client);
    assert_eq!(events[0]["t"], "MESSAGE_POLL_VOTE_REMOVE");
    let left = client.shown_message(client.message(CHAT, &id).expect("the poll"));
    assert_eq!(left.poll.expect("a poll").votes(), 1);
    assert_eq!(vote(&mut world, &id, &json!([1, 2])), 400);
}

#[test]
fn a_poll_closes_when_its_time_is_up() {
    let (mut world, _) = lounge();
    let id = poll(&mut world);
    act(
        &mut world,
        Act::Vote {
            message: id.clone(),
            answers: vec![1],
        },
    );
    assert_eq!(world.next_promise_ms(), Some(NOW + DAY_MS));
    world.now_ms = NOW + DAY_MS;
    world.keep_promises();

    let shown = world.shown_message(world.message(CHAT, &id).expect("the poll"));
    assert!(shown.poll.expect("a poll").is_closed);
    assert!(!shown.edited);
    assert_eq!(vote(&mut world, &id, &json!([1])), 400);
    let last = world.messages[CHAT].values().last().expect("the result");

    let Some(Notice::Poll(of, question, winner)) = world.shown_message(last).notice else {
        panic!("{last}");
    };

    assert_eq!((of, question.as_str()), (id, "Tea?"));
    assert!(winner.ends_with("(100%)"), "{winner}");
}

#[test]
fn the_crowd_votes_in_a_poll() {
    let (mut world, _) = lounge();
    let mut crowd = Crowd::new(7, Pace::Normal, false);
    let mut id = String::new();

    for step in 0..240 {
        world.now_ms = NOW + step * TICK_MS;

        if step == 60 {
            id = poll(&mut world);
        }

        while let Some(deed) = crowd.due(&world, CHAT) {
            let outcome = world.act(&deed.user, &deed.guild, &deed.channel, deed.act.clone());
            crowd.did(world.now_ms, &deed, &outcome);
        }

        for event in world.take_events() {
            crowd.heard(&world, &event);
        }
    }

    let shown = world.shown_message(world.message(CHAT, &id).expect("the poll"));
    assert!(shown.poll.expect("a poll").votes() > 0);
}
