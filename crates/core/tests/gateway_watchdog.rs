use astral_core::network::gateway_watchdog::{Stage, Stall, Watchdog, opcode};

const HELLO: &[u8] = br#"{"t":null,"s":null,"op":10,"d":{"heartbeat_interval":41250}}"#;
const IDENTIFY: &[u8] = br#"{"op":2,"d":{"token":"x"}}"#;
const RESUME: &[u8] = br#"{"op":6,"d":{"session_id":"x","seq":4}}"#;
const READY: &[u8] = br#"{"t":"READY","s":1,"op":0,"d":{"v":10}}"#;
const RESUMED: &[u8] = br#"{"t":"RESUMED","s":5,"op":0,"d":{}}"#;
const ACK: &[u8] = br#"{"op":11}"#;

#[test]
fn reads_the_opcode_from_either_end_of_a_frame() {
    assert_eq!(opcode(HELLO), Some(10));
    assert_eq!(opcode(ACK), Some(11));
    let late = format!(
        r#"{{"d":{{"x":"{}"}},"op":0,"t":"MESSAGE_CREATE"}}"#,
        "y".repeat(500)
    );
    assert_eq!(opcode(late.as_bytes()), Some(0));
    assert_eq!(opcode(b"not json"), None);
}

#[test]
fn a_socket_that_never_identifies_after_hello_is_stalled() {
    let mut watchdog = Watchdog::new();
    watchdog.inbound(HELLO, 1_000);

    assert_eq!(watchdog.check(9_000), None);
    assert_eq!(watchdog.check(12_000), Some(Stall::NeverIdentified));

    watchdog.outbound(IDENTIFY, 5_000);
    assert_eq!(watchdog.stage, Stage::Identifying);
    assert_eq!(watchdog.check(12_000), None);
}

#[test]
fn an_identify_without_ready_is_stalled_and_ready_goes_live() {
    let mut watchdog = Watchdog::new();
    watchdog.inbound(HELLO, 0);
    watchdog.outbound(RESUME, 1_000);

    assert_eq!(watchdog.check(32_000), Some(Stall::NoReady));

    watchdog.inbound(RESUMED, 2_000);
    assert_eq!(watchdog.stage, Stage::Live);
    assert_eq!(watchdog.check(32_000), None);
}

#[test]
fn a_gateway_whose_answers_cannot_be_read_is_left_alone() {
    let mut watchdog = Watchdog::new();
    watchdog.outbound(IDENTIFY, 1_000);
    assert_eq!(watchdog.check(500_000), None);

    watchdog.inbound(HELLO, 600_000);
    watchdog.inbound(READY, 601_000);
    watchdog.outbound(RESUME, 602_000);
    assert_eq!(watchdog.check(900_000), None);
}

#[test]
fn a_live_gateway_that_stops_answering_heartbeats_is_silent() {
    let mut watchdog = Watchdog::new();
    watchdog.inbound(HELLO, 0);
    watchdog.outbound(IDENTIFY, 0);
    watchdog.inbound(READY, 1_000);
    watchdog.inbound(ACK, 40_000);

    assert_eq!(watchdog.check(140_000), None);
    assert_eq!(watchdog.check(150_000), Some(Stall::Silent));

    watchdog.restarted();
    assert_eq!(watchdog.check(500_000), None);
}

#[test]
fn a_watchdog_started_mid_session_goes_live_on_traffic() {
    let mut watchdog = Watchdog::new();
    watchdog.inbound(ACK, 10_000);

    assert_eq!(watchdog.stage, Stage::Live);
}

#[test]
fn time_spent_suspended_does_not_count_as_silence() {
    let mut watchdog = Watchdog::new();
    watchdog.inbound(HELLO, 1_000);
    watchdog.outbound(RESUME, 2_000);
    watchdog.inbound(RESUMED, 3_000);

    watchdog.foregrounded(600_000);
    assert_eq!(watchdog.check(605_000), None);
    assert_eq!(watchdog.check(720_000), Some(Stall::Silent));
}

#[test]
fn a_handshake_paused_by_suspension_gets_a_fresh_grace_period() {
    let mut watchdog = Watchdog::new();
    watchdog.inbound(HELLO, 1_000);
    watchdog.outbound(IDENTIFY, 2_000);

    watchdog.foregrounded(400_000);
    assert_eq!(watchdog.check(405_000), None);
    assert_eq!(watchdog.check(440_000), Some(Stall::NoReady));
}

#[test]
fn a_handshake_sent_before_hello_goes_live_on_the_answer() {
    for (handshake, answer) in [(IDENTIFY, READY), (RESUME, RESUMED)] {
        let mut watchdog = Watchdog::new();
        watchdog.outbound(handshake, 1_000);
        watchdog.inbound(HELLO, 1_200);
        assert_eq!(watchdog.check(15_000), None);

        watchdog.inbound(answer, 1_500);
        assert_eq!(watchdog.stage, Stage::Live);
        assert_eq!(watchdog.check(40_000), None);
    }
}

#[test]
fn an_answer_to_an_unseen_handshake_goes_live() {
    let mut watchdog = Watchdog::new();
    watchdog.inbound(HELLO, 1_000);
    watchdog.inbound(READY, 2_000);

    assert_eq!(watchdog.stage, Stage::Live);
    assert_eq!(watchdog.check(40_000), None);
}

#[test]
fn a_new_session_is_forced_only_when_discord_resumes() {
    let mut watchdog = Watchdog::new();
    watchdog.outbound(RESUME, 0);
    assert!(!watchdog.take_invalid_session());

    watchdog.request_new_session();
    assert!(!watchdog.take_invalid_session());
    watchdog.outbound(IDENTIFY, 1_000);
    assert!(!watchdog.take_invalid_session());

    watchdog.request_new_session();
    watchdog.outbound(RESUME, 2_000);
    assert!(watchdog.take_invalid_session());
    assert!(!watchdog.take_invalid_session());
}

#[test]
fn a_poll_that_slept_with_the_app_does_not_count_the_gap_as_silence() {
    let mut watchdog = Watchdog::new();
    watchdog.inbound(HELLO, 1_000);
    watchdog.outbound(IDENTIFY, 2_000);
    watchdog.inbound(READY, 3_000);
    assert_eq!(watchdog.poll(5_000), None);

    assert_eq!(watchdog.poll(600_000), None);

    let stalled = (1..40)
        .map(|step| 600_000 + step * 5_000)
        .find(|now| watchdog.poll(*now).is_some());
    assert_eq!(stalled, Some(705_000));
}
