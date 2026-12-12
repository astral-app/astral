use std::collections::BTreeMap;

use astral_lua::host::shared_gets::SharedGets;
use serde_json::{Value, json};
use shuttle::sync::{Arc, Mutex};

const CLIENTS: u64 = 3;
const ITERATIONS: usize = 4000;

#[derive(Default)]
struct World {
    gets: SharedGets,
    sent: Vec<u64>,
    cancelled: Vec<u64>,
    answered: Vec<u64>,
    delivered: BTreeMap<u64, usize>,
    left: Vec<u64>,
}

fn options() -> Value {
    json!({"url": "https://example.com/feed", "method": "GET"})
}

fn answer() -> Value {
    json!({"status": 200, "ok": true, "body": "feed"})
}

fn client(world: &Arc<Mutex<World>>, request: u64, cancels: bool) {
    {
        let mut world = world.lock().unwrap();

        if world.gets.start(request, &options()).is_some() {
            world.sent.push(request);
        }
    }

    shuttle::thread::yield_now();

    if cancels {
        let mut world = world.lock().unwrap();
        world.left.push(request);

        if world.gets.leave(request) {
            world.cancelled.push(request);
        }
    }
}

fn network(world: &Arc<Mutex<World>>) {
    loop {
        let mut world = world.lock().unwrap();
        let next = world.sent.iter().copied().find(|request| {
            !world.answered.contains(request) && !world.cancelled.contains(request)
        });
        let Some(request) = next else {
            return;
        };

        world.answered.push(request);
        let (_, recipients) = world.gets.finish(request, &answer());

        for recipient in recipients {
            *world.delivered.entry(recipient).or_default() += 1;
        }

        drop(world);
        shuttle::thread::yield_now();
    }
}

fn scenario(cancelling: &'static [bool]) {
    let world = Arc::new(Mutex::new(World::default()));
    let clients: Vec<_> = (1..=CLIENTS)
        .map(|request| {
            let world = world.clone();
            let cancels = cancelling[(request - 1) as usize];
            shuttle::thread::spawn(move || client(&world, request, cancels))
        })
        .collect();

    for joined in clients {
        joined.join().unwrap();
    }

    network(&world);

    let world = world.lock().unwrap();

    for request in 1..=CLIENTS {
        let delivered = world.delivered.get(&request).copied().unwrap_or(0);
        assert!(
            delivered <= 1,
            "request {request} delivered {delivered} times"
        );

        if !world.left.contains(&request) {
            assert_eq!(delivered, 1, "waiting request {request} never answered");
        }
    }

    for cancelled in &world.cancelled {
        let waiting = (1..=CLIENTS).filter(|request| !world.left.contains(request));

        for request in waiting {
            assert_eq!(
                world.delivered.get(&request).copied().unwrap_or(0),
                1,
                "cancelling {cancelled} starved request {request}"
            );
        }
    }
}

#[test]
fn joined_gets_answer_every_waiter_exactly_once() {
    shuttle::check_random(|| scenario(&[false, false, false]), ITERATIONS);
}

#[test]
fn a_leaving_leader_never_strands_its_followers() {
    shuttle::check_random(|| scenario(&[true, false, false]), ITERATIONS);
    shuttle::check_random(|| scenario(&[false, true, true]), ITERATIONS);
    shuttle::check_pct(|| scenario(&[true, true, false]), ITERATIONS, 3);
}
