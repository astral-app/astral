use std::sync::{Mutex, MutexGuard, PoisonError};

use astral_wire::backdrop::{
    LivingLayer, astral_wire_refresh_backdrop, set_living, wire_observe_app_gradient,
};

use astral_wire::chat_pulse::{self, Happening, Pulse};
use astral_wire::format::{MAX_SPANS, Span, scan};
use astral_wire::ids::wire_set_current_channel;
use astral_wire::insert::InsertMotion;
use astral_wire::loops;
use astral_wire::out::{AstralWireBuffer, Out, PropertyOut};
use astral_wire::properties::{NAMES, current, resolve_names};
use astral_wire::rewrite::astral_wire_buffer_free;
use astral_wire::shader::Painting;
use astral_wire::springs;

use astral_wire::tween::{
    astral_wire_tween_frame, wire_tween_calm, wire_tween_fade, wire_tween_forget,
    wire_tween_motion, wire_tween_pulse, wire_tween_sweep,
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
        loops::set_saving(false);
        loops::note_touch();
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
    name_properties_and(&[]);
}

fn name_properties_and(more: &[&str]) {
    let mut names: Vec<Option<String>> = vec![None; usize::from(WORKLET) + 1];

    for (index, name) in NAMES.iter().enumerate() {
        names[usize::from(current().get(index).unwrap())] = Some((*name).to_owned());
    }

    names[usize::from(WORKLET)] = Some("worklet".to_owned());
    names.extend(more.iter().map(|name| Some((*name).to_owned())));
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

fn drifting() -> InsertMotion {
    InsertMotion {
        x: 40.0,
        scale: 1.4,
        duration_ms: 5000.0,
        looping: true,
        ..InsertMotion::REST
    }
}

#[test]
fn a_calm_loop_rests_while_the_phone_saves_power_and_others_go_on() {
    let mut phone = Phone::with_engine();
    let mut out = Out::batch();
    wire_tween_calm(&mut out, ZOOM, drifting());
    out.discard();
    assert!((2..=3).contains(&phone.updates_in(TEN_SECONDS)));

    loops::set_saving(true);
    assert_eq!(phone.updates_in(TEN_SECONDS), 1);
    assert_eq!(phone.updates_in(TEN_SECONDS), 0);
    wire_tween_pulse(DOT, 1000.0, 200.0);
    assert!(phone.updates_in(TEN_SECONDS) > 10);

    wire_tween_forget(DOT);
    loops::set_saving(false);
    loops::note_touch();
    assert!(phone.updates_in(TEN_SECONDS) >= 2);
}

#[test]
fn a_calm_loop_pauses_when_nobody_touches_the_phone_and_goes_on_after() {
    let mut phone = Phone::with_engine();
    let mut out = Out::batch();
    wire_tween_calm(&mut out, ZOOM, drifting());
    out.discard();
    assert!(phone.updates_in(3.0 * TEN_SECONDS) > 3);
    phone.updates_in(2.0 * TEN_SECONDS);
    assert_eq!(phone.updates_in(6.0 * TEN_SECONDS), 0);
    wire_tween_pulse(DOT, 1000.0, 200.0);
    assert!(phone.updates_in(TEN_SECONDS) > 10);

    wire_tween_forget(DOT);
    assert!(loops::note_touch());
    assert!(!loops::note_touch());
    assert!((2..=3).contains(&phone.updates_in(TEN_SECONDS)));
}

#[test]
fn a_calm_loop_without_the_engine_moves_at_most_twenty_times_a_second() {
    let mut phone = Phone::new();
    let mut out = Out::batch();
    wire_tween_calm(&mut out, ZOOM, drifting());
    out.discard();
    assert!((150..=201).contains(&phone.updates_in(TEN_SECONDS)));
}

fn observed(batch: &Out) -> Vec<u8> {
    let bytes = batch.to_vec();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let used = scan(&bytes, &mut spans).expect("a readable batch");
    let mut out = Out::default();
    let mut changed = 0;

    unsafe {
        wire_observe_app_gradient(
            bytes.as_ptr(),
            spans.as_ptr(),
            used,
            &mut out,
            &mut changed,
            bytes.len(),
        );
    }

    let sent = if changed == 0 { bytes } else { out.to_vec() };
    out.discard();
    sent
}

fn chat(body: i32) -> Out {
    let mut out = Out::batch();
    out.create(body, b"view", 1);
    out.prop_string(current().accessibility_id, b"chat-body");
    out.put_op(astral_wire::tag::Op::SetChildren);
    out.put(&body.to_le_bytes());
    out.put32(1);
    out.put(&(body + 1).to_le_bytes());
    out
}

fn moving() -> i32 {
    astral_wire::tween::astral_wire_tweens_active()
}

#[test]
fn a_living_background_moves_only_while_its_chat_exists() {
    let _phone = Phone::with_engine();
    name_properties_and(&["clip"]);
    let before = moving();

    let layer = |name: &str| LivingLayer {
        picture: format!("res://{name}"),
        motion: drifting(),
    };

    set_living(vec![layer("one"), layer("two")], None, 0.5);

    let shown = observed(&chat(500));
    let text = String::from_utf8_lossy(&shown).into_owned();
    assert!(text.contains("res://one") && text.contains("res://two"));
    assert_eq!(moving(), before + 2);

    let mut gone = Out::batch();
    gone.put_op(astral_wire::tag::Op::Remove);
    gone.put32(1);
    gone.put(&500i32.to_le_bytes());
    observed(&gone);
    assert_eq!(moving(), before);

    observed(&chat(600));
    assert_eq!(moving(), before + 2);
    set_living(Vec::new(), None, 1.0);
    assert_eq!(moving(), before);

    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    assert_ne!(unsafe { astral_wire_refresh_backdrop(&mut buffer) }, 0);
    unsafe { astral_wire_buffer_free(&mut buffer) };
    assert_eq!(unsafe { astral_wire_refresh_backdrop(&mut buffer) }, 0);
}

fn stripes() -> Painting {
    Painting {
        source: "the shader".to_owned(),
        inputs: vec![0.0; 24],
        speed: 1.0,
        listens: false,
        wakes: false,
    }
}

const OPEN_CHAT: u64 = 709_062_739_581_992_968;
const TEN_MINUTES: usize = 600;
const SECOND: f64 = 1000.0;

fn waiting() -> Painting {
    Painting {
        listens: true,
        wakes: true,
        ..stripes()
    }
}

/// The pictures drawn while somebody reads for ten minutes, scrolling every few seconds.
fn pictures_while_reading(
    phone: &mut Phone,
    body: i32,
    painting: Painting,
    message_every: usize,
) -> usize {
    set_living(Vec::new(), Some(painting), 1.0);
    observed(&chat(body));
    let mut pictures = 0;

    for second in 0..TEN_MINUTES {
        if second % 8 == 0 {
            loops::note_touch();
        }

        if second % message_every == 0 {
            chat_pulse::note(OPEN_CHAT, Happening::Message { author: 1 });
        }

        pictures += phone.updates_in(SECOND);
    }

    set_living(Vec::new(), None, 1.0);
    pictures
}

#[test]
fn a_shader_that_waits_for_messages_draws_far_fewer_pictures() {
    let mut phone = Phone::with_engine();
    name_properties_and(&["clip", "shaderSource", "uniforms"]);
    wire_set_current_channel(OPEN_CHAT);

    for (name, body, message_every, most) in [("quiet", 900, 60, 1100), ("busy", 920, 2, 5000)] {
        let always = pictures_while_reading(&mut phone, body, stripes(), message_every);
        let woken = pictures_while_reading(&mut phone, body + 10, waiting(), message_every);
        println!("{name}: {always} pictures always moving, {woken} when woken by messages");
        assert!(always > 12_000, "{name}: {always}");
        assert!((500..most).contains(&woken), "{name}: {woken}");
        assert!(woken * 10 <= always * 3, "{name}: {woken} of {always}");
    }

    wire_set_current_channel(0);
}

#[test]
fn a_message_moves_a_waiting_shader_for_three_seconds() {
    let mut phone = Phone::with_engine();
    name_properties_and(&["clip", "shaderSource", "uniforms"]);
    wire_set_current_channel(OPEN_CHAT);
    set_living(Vec::new(), Some(waiting()), 1.0);
    observed(&chat(950));
    loops::note_touch();
    phone.updates_in(SECOND);
    assert_eq!(phone.updates_in(SECOND), 0);

    let message = Happening::Message { author: 1 };
    assert!(!chat_pulse::note(OPEN_CHAT + 1, message));
    assert!(!chat_pulse::note(OPEN_CHAT, Happening::Typing { user: 2 }));
    assert_eq!(phone.updates_in(SECOND), 0);
    assert!(chat_pulse::note(OPEN_CHAT, message));
    assert!(phone.updates_in(3.0 * SECOND) > 60);
    phone.updates_in(SECOND);
    assert_eq!(phone.updates_in(SECOND), 0);

    loops::set_reduced(true);
    chat_pulse::note(OPEN_CHAT, message);
    assert_eq!(phone.updates_in(SECOND), 0);
    loops::set_reduced(false);
    set_living(Vec::new(), None, 1.0);
    assert!(!chat_pulse::note(OPEN_CHAT, message));
    wire_set_current_channel(0);
}

#[test]
fn the_pulse_counts_messages_and_typing_people_of_one_chat() {
    let mut pulse = Pulse::new();
    assert_eq!(pulse.numbers(OPEN_CHAT, 0.0), [0.0, 3600.0, 0.0]);

    pulse.note(OPEN_CHAT, Happening::Typing { user: 1 }, 0.0);
    pulse.note(OPEN_CHAT, Happening::Typing { user: 1 }, 500.0);
    pulse.note(OPEN_CHAT, Happening::Typing { user: 2 }, 500.0);
    assert_eq!(pulse.numbers(OPEN_CHAT, 600.0)[2], 2.0);
    pulse.note(OPEN_CHAT, Happening::Message { author: 1 }, 1000.0);
    let [lively, quiet, typing] = pulse.numbers(OPEN_CHAT, 3000.0);
    assert!(lively > 0.0 && lively < 0.3);
    assert_eq!((quiet, typing), (2.0, 1.0));
    assert_eq!(pulse.numbers(OPEN_CHAT, 20_000.0)[2], 0.0);

    for index in 0..60 {
        let now = 20_000.0 + f64::from(index) * 500.0;
        pulse.note(OPEN_CHAT, Happening::Message { author: 1 }, now);
    }

    assert!(pulse.numbers(OPEN_CHAT, 50_000.0)[0] > 0.9);
    assert!(pulse.numbers(OPEN_CHAT, 500_000.0)[0] < 0.01);
    assert_eq!(pulse.numbers(OPEN_CHAT + 1, 50_000.0), [0.0, 3600.0, 0.0]);
    assert_eq!(pulse.pace(pulse.wave_end()), 0.0);
}

#[test]
fn a_shader_is_drawn_thirty_times_a_second_until_the_phone_is_left_alone() {
    let mut phone = Phone::with_engine();
    name_properties_and(&["clip", "shaderSource", "uniforms"]);
    set_living(Vec::new(), Some(stripes()), 1.0);
    let shown = String::from_utf8_lossy(&observed(&chat(700))).into_owned();
    assert!(shown.contains("shader") && shown.contains("the shader"));

    loops::note_touch();
    assert!((200..=301).contains(&phone.updates_in(TEN_SECONDS)));
    loops::set_saving(true);
    assert_eq!(phone.updates_in(TEN_SECONDS), 0);
    loops::set_saving(false);
    loops::set_hidden(true);
    assert_eq!(phone.updates_in(TEN_SECONDS), 0);
    loops::set_hidden(false);
    phone.updates_in(3.0 * TEN_SECONDS);
    assert_eq!(phone.updates_in(TEN_SECONDS), 0);
    loops::note_touch();
    assert!(phone.updates_in(TEN_SECONDS) > 200);

    set_living(Vec::new(), None, 1.0);
    assert_eq!(phone.updates_in(TEN_SECONDS), 0);
}

#[test]
fn a_discord_without_shaders_shows_the_pictures_instead() {
    let _phone = Phone::with_engine();
    name_properties_and(&["clip"]);

    let picture = LivingLayer {
        picture: "res://one".to_owned(),
        motion: drifting(),
    };

    set_living(vec![picture], Some(stripes()), 1.0);
    let shown = String::from_utf8_lossy(&observed(&chat(800))).into_owned();
    assert!(shown.contains("res://one") && !shown.contains("the shader"));
    set_living(Vec::new(), None, 1.0);
}
