use std::sync::{Mutex, MutexGuard, PoisonError};

use astral_wire::format::{MAX_SPANS, Span, scan};
use astral_wire::insert::InsertMotion;
use astral_wire::loops;
use astral_wire::out::{AstralWireBuffer, Out};
use astral_wire::properties::{NAMES, current, resolve_names};
use astral_wire::rewrite::astral_wire_buffer_free;
use astral_wire::springs;

use astral_wire::tween::{
    astral_wire_tween_frame, wire_tween_fade, wire_tween_forget, wire_tween_motion,
    wire_tween_pulse, wire_tween_sweep,
};

const WORKLET: u16 = 1000;
const TEN_SECONDS: f64 = 10_000.0;
const DOT: i32 = 0x7a00_0001;
const SHINE: i32 = 0x7a00_0002;
const ZOOM: i32 = 0x7a00_0003;

const PROGRAM: [u32; 12] = [
    0x9524_55ed,
    1,
    7,
    0,
    75,
    75,
    75,
    75,
    0,
    0x3f80_0000,
    0x42c8_0000,
    0x4120_0000,
];

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

struct Phone {
    now: f64,
    _alone: MutexGuard<'static, ()>,
}

impl Phone {
    fn new() -> Phone {
        let alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        springs::reset();
        loops::set_hidden(false);
        loops::set_reduced(false);
        [DOT, SHINE, ZOOM].into_iter().for_each(wire_tween_forget);
        name_properties();

        Phone {
            now: 1000.0,
            _alone: alone,
        }
    }

    fn with_engine() -> Phone {
        let phone = Phone::new();
        let mut out = Out::batch();
        out.create(10, b"view", 1);
        out.prop_words(WORKLET, &PROGRAM);
        let batch = out.to_vec();
        out.discard();
        let mut spans = vec![Span::default(); MAX_SPANS];
        let used = scan(&batch, &mut spans).expect("a readable batch");
        springs::observe(&batch, &spans[..used], WORKLET);

        phone
    }

    /// How many updates astral sends Discord while `duration` milliseconds pass.
    fn updates_in(&mut self, duration: f64) -> usize {
        let end = self.now + duration;
        let mut sent = 0;

        while let Some(plan) = loops::plan(self.now) {
            assert!(loops::begin(plan.ticket));

            if self.now + plan.delay_ms > end {
                break;
            }

            self.now += plan.delay_ms;
            sent += usize::from(sends_frame(self.now));
        }

        self.now = end;
        sent
    }
}

fn name_properties() {
    let mut names: Vec<Option<String>> = vec![None; usize::from(WORKLET) + 1];

    for (index, name) in NAMES.iter().enumerate() {
        names[usize::from(current().get(index).unwrap())] = Some((*name).to_owned());
    }

    names[usize::from(WORKLET)] = Some("worklet".to_owned());
    resolve_names(&names);
}

fn sends_frame(now: f64) -> bool {
    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    let framed = unsafe { astral_wire_tween_frame(&mut buffer, now) } != 0;
    unsafe { astral_wire_buffer_free(&mut buffer) };
    let sprung = unsafe { springs::astral_wire_take_springs(&mut buffer) } != 0;
    unsafe { astral_wire_buffer_free(&mut buffer) };

    framed || sprung
}

#[test]
fn discords_engine_moves_a_shine_and_a_pulse() {
    let mut phone = Phone::with_engine();
    wire_tween_sweep(SHINE, 60.0, 18.0);
    assert!((6..=8).contains(&phone.updates_in(TEN_SECONDS)));

    wire_tween_forget(SHINE);
    wire_tween_pulse(DOT, 1000.0, 200.0);
    assert!((19..=21).contains(&phone.updates_in(TEN_SECONDS)));
}

#[test]
fn astral_moves_loops_until_discord_sent_an_animation() {
    let mut phone = Phone::new();
    wire_tween_sweep(SHINE, 60.0, 18.0);
    assert!(phone.updates_in(TEN_SECONDS) > 590);
}

#[test]
fn loops_rest_while_discord_is_hidden_and_go_on_after() {
    let makers: [fn() -> Phone; 2] = [Phone::new, Phone::with_engine];

    for make in makers {
        let mut phone = make();
        wire_tween_sweep(SHINE, 60.0, 18.0);
        phone.updates_in(TEN_SECONDS);
        loops::set_hidden(true);
        assert_eq!(phone.updates_in(TEN_SECONDS), 0);
        loops::set_hidden(false);
        assert!(phone.updates_in(TEN_SECONDS) >= 6);
    }
}

#[test]
fn loops_stop_after_one_update_when_the_phone_asks_for_less_motion() {
    let mut phone = Phone::with_engine();

    let zooming = InsertMotion {
        scale: 0.8,
        looping: true,
        ..InsertMotion::REST
    };

    let mut out = Out::batch();
    wire_tween_motion(&mut out, ZOOM, zooming);
    out.discard();
    phone.updates_in(TEN_SECONDS);

    loops::set_reduced(true);
    assert_eq!(phone.updates_in(TEN_SECONDS), 1);
    assert_eq!(phone.updates_in(TEN_SECONDS), 0);
}

#[test]
fn a_short_animation_does_not_wait_for_a_loop() {
    let mut phone = Phone::with_engine();
    wire_tween_sweep(SHINE, 60.0, 18.0);
    phone.updates_in(100.0);
    let slow = loops::plan(phone.now).expect("the next swing");
    assert!(slow.delay_ms > 1000.0);
    assert_eq!(loops::plan(phone.now), None);

    wire_tween_fade(DOT);
    let soon = loops::plan(phone.now).expect("the fade");
    assert!(soon.delay_ms < 20.0);
    assert!(!loops::begin(slow.ticket));
    assert!(loops::begin(soon.ticket));
}
