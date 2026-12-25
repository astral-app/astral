use astral_core::lua::host::haptics::{HapticEvent, core_haptics_pattern, normalized, waveform};

fn event(time: f64, intensity: f64, duration: f64) -> HapticEvent {
    HapticEvent {
        time,
        intensity,
        sharpness: 0.5,
        duration,
    }
}

#[test]
fn a_waveform_fills_gaps_with_silence_and_pulses_transients() {
    let events = [
        event(0.0, 1.0, 0.0),
        event(100.0, 0.5, 200.0),
        event(250.0, 0.2, 0.0),
    ];
    let (timings, amplitudes) = waveform(&events);
    assert_eq!(timings, [20, 80, 200]);
    assert_eq!(amplitudes, [255, 0, 128]);
}

#[test]
fn a_waveform_keeps_a_quiet_event_audible() {
    let (timings, amplitudes) = waveform(&[event(50.0, 0.0, 0.0)]);
    assert_eq!(timings, [50, 20]);
    assert_eq!(amplitudes, [0, 1]);
}

#[test]
fn a_tap_inside_a_longer_rumble_is_felt_at_its_own_strength() {
    let rumble = event(0.0, 0.3, 500.0);
    let (timings, amplitudes) = waveform(&[rumble, event(100.0, 1.0, 0.0)]);
    assert_eq!(timings, [100, 20, 380]);
    assert_eq!(amplitudes, [77, 255, 77]);

    let (timings, amplitudes) = waveform(&[rumble, event(400.0, 0.8, 300.0)]);
    assert_eq!(timings, [400, 300]);
    assert_eq!(amplitudes, [77, 204]);
}

#[test]
fn a_core_haptics_pattern_marks_continuous_events_with_seconds() {
    let pattern = core_haptics_pattern(&[event(0.0, 1.0, 0.0), event(500.0, 0.3, 250.0)]);
    let entries = pattern["Pattern"].as_array().unwrap();
    assert_eq!(entries[0]["Event"]["EventType"], "HapticTransient");
    assert!(entries[0]["Event"].get("EventDuration").is_none());
    assert_eq!(entries[1]["Event"]["EventType"], "HapticContinuous");
    assert_eq!(entries[1]["Event"]["Time"], 0.5);
    assert_eq!(entries[1]["Event"]["EventDuration"], 0.25);
    assert_eq!(
        entries[1]["Event"]["EventParameters"][0]["ParameterValue"],
        0.3
    );
}

#[test]
fn normalizing_sorts_clamps_and_refuses_long_patterns() {
    let events = normalized(&[event(300.0, 2.0, 0.0), event(10.0, -1.0, 0.0)]).unwrap();
    assert_eq!((events[0].time, events[0].intensity), (10.0, 0.0));
    assert_eq!(events[1].intensity, 1.0);
    assert!(normalized(&[]).is_err());
    assert!(normalized(&[event(f64::NAN, 1.0, 0.0)]).is_err());
    assert!(normalized(&[event(0.0, 1.0, 6000.0)]).is_err());
}
