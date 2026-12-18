use astral_devices::motion::{
    self, Fit, Frame, Property, bezier_progress, fit, spring_progress, tracks,
};

const FRAME: f64 = 1.0 / 120.0;
const LAYER: u64 = 0x1234;

fn recorded(
    seconds: f64,
    curve: impl Fn(f64) -> f64,
    from: f64,
    to: f64,
    along_x: bool,
) -> Vec<Frame> {
    let count = (seconds / FRAME).ceil() as usize + 1;

    (0..=count)
        .map(|index| {
            let progress = curve(index as f64 * FRAME);
            let value = from + (to - from) * progress;

            Frame {
                time: 10.0 + index as f64 * FRAME,
                layer: LAYER,
                x: if along_x { value } else { 0.0 },
                y: if along_x { 0.0 } else { value },
                width: 375.0,
                height: 600.0,
                opacity: 1.0,
            }
        })
        .collect()
}

#[test]
fn a_sheet_spring_is_found_again() {
    let frames = recorded(
        0.6,
        |seconds| spring_progress(480.0, 34.0, seconds),
        800.0,
        200.0,
        false,
    );
    let found = tracks(&frames);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].property, Property::Vertical);

    let motion = fit(found[0].clone());
    let Fit::Spring {
        stiffness,
        damping,
        error,
    } = motion.best()
    else {
        panic!("expected a spring, got {:?}", motion.best());
    };
    assert!(
        (stiffness - 480.0).abs() / 480.0 < 0.06,
        "stiffness {stiffness}"
    );
    assert!((damping - 34.0).abs() / 34.0 < 0.06, "damping {damping}");
    assert!(error < 0.01, "error {error}");
}

#[test]
fn a_page_curve_is_found_again() {
    let easing = [0.4, 0.0, 0.2, 1.0];
    let frames = recorded(
        0.25,
        |seconds| bezier_progress(easing, seconds / 0.25),
        0.0,
        375.0,
        true,
    );
    let found = tracks(&frames);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].property, Property::Horizontal);

    let motion = fit(found[0].clone());
    let Fit::Timing {
        duration_ms, error, ..
    } = motion.timing
    else {
        panic!("expected timing");
    };
    assert!((duration_ms - 250.0).abs() <= 9.0, "duration {duration_ms}");
    assert!(error < 0.01, "error {error}");
}

#[test]
fn still_layers_and_pauses_make_no_track_or_split_it() {
    let mut frames = recorded(0.25, |seconds| (seconds / 0.25).min(1.0), 0.0, 100.0, true);
    let later: Vec<Frame> = recorded(0.25, |seconds| (seconds / 0.25).min(1.0), 100.0, 0.0, true)
        .into_iter()
        .map(|frame| Frame {
            time: frame.time + 2.0,
            ..frame
        })
        .collect();
    frames.extend(later);
    frames.push(Frame {
        time: 10.0,
        layer: 7,
        opacity: 1.0,
        ..Frame::default()
    });
    frames.push(Frame {
        time: 10.1,
        layer: 7,
        opacity: 1.0,
        ..Frame::default()
    });

    let found = tracks(&frames);
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|track| track.layer == LAYER));
    assert_eq!((found[1].from, found[1].to), (100.0, 0.0));
}

#[test]
fn recordings_read_frames_and_each_animation_once() {
    let line = r#"{"kind":"animation","time":1.0,"layer":5,"key":"position","class":"CASpringAnimation","duration":0.5,"stiffness":300.0,"damping":30.0,"mass":1.0}"#;
    let text = format!(
        "{line}\n{line}\n{}\nnot json\n",
        r#"{"kind":"frame","time":1.0,"layer":5,"x":1,"y":2,"width":3,"height":4,"opacity":1}"#
    );
    let (frames, animations) = motion::parse(&text);
    assert_eq!(frames.len(), 1);
    assert_eq!(animations.len(), 1);
    assert_eq!(animations[0].stiffness, Some(300.0));
}

#[test]
fn a_report_keeps_the_largest_motions_and_names_their_fits() {
    let small = recorded(0.25, |seconds| (seconds / 0.25).min(1.0), 0.0, 10.0, true)
        .into_iter()
        .map(|frame| Frame { layer: 1, ..frame });
    let large = recorded(0.25, |seconds| (seconds / 0.25).min(1.0), 0.0, 300.0, true);
    let text: String = small
        .chain(large)
        .map(|frame| {
            format!(
                r#"{{"kind":"frame","time":{},"layer":{},"x":{},"y":0,"width":1,"height":1,"opacity":1}}"#,
                frame.time, frame.layer, frame.x
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    let report = motion::report(&text, 1);
    assert_eq!(report.motions.len(), 1);
    assert_eq!(report.motions[0].track.layer, LAYER);
    assert!(motion::summary(&report).contains("cubic-bezier"));
}
