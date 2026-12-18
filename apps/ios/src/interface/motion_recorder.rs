use core::cell::RefCell;
use core::time::Duration;
use std::collections::{HashMap, HashSet};
use std::io::Write;

use dispatch2::{DispatchQoS, DispatchQueue, DispatchTime, GlobalQueueIdentifier};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObject};
use objc2::{AllocAnyThread, DefinedClass, MainThreadMarker, class, define_class, msg_send, sel};
use objc2_core_foundation::{CGFloat, CGPoint, CGRect};
use objc2_foundation::NSString;
use serde_json::json;

use crate::phoenix::image::window;

const MARKER: &str = "record-motion";
const OUTPUT: &str = "motion.jsonl";
const MOST_LAYERS: usize = 6000;
const FLUSH_FRAMES: usize = 60;
const FASTEST_RATE: f32 = 120.0;
const STILL: f64 = 0.01;
const WINDOW_ATTEMPTS: u32 = 30;
const RETRY_DELAY: Duration = Duration::from_secs(1);
const FIRST_CONTROL: usize = 1;
const SECOND_CONTROL: usize = 2;

unsafe extern "C" {
    static NSRunLoopCommonModes: &'static NSString;
    fn CACurrentMediaTime() -> f64;
    fn NSStringFromClass(class: &AnyClass) -> *mut NSString;
}

#[derive(Clone, Copy, PartialEq)]
struct Pose {
    time: f64,
    values: [f64; 5],
}

#[derive(Default)]
struct Recording {
    link: RefCell<Option<Retained<AnyObject>>>,
    seen: RefCell<HashMap<usize, Pose>>,
    moving: RefCell<HashSet<usize>>,
    described: RefCell<HashSet<usize>>,
    lines: RefCell<Vec<String>>,
    ticks: core::cell::Cell<usize>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "AstralMotionRecorder"]
    #[ivars = Recording]
    struct MotionRecorder;

    impl MotionRecorder {
        #[unsafe(method(tick:))]
        fn tick(&self, _link: &AnyObject) {
            if let Some(window) = window() {
                let root: Retained<AnyObject> = unsafe { msg_send![&*window, layer] };
                record_frame(self.ivars(), &root);
            }
        }
    }
);

thread_local! {
    static RECORDER: RefCell<Option<Retained<MotionRecorder>>> = const { RefCell::new(None) };
}

fn output_path() -> String {
    format!("{}/{OUTPUT}", crate::launch::bootstrap::state_directory())
}

fn marker_path() -> String {
    format!("{}/{MARKER}", crate::launch::bootstrap::state_directory())
}

fn pose_of(layer: &AnyObject, time: f64) -> Pose {
    let shown: Option<Retained<AnyObject>> = unsafe { msg_send![layer, presentationLayer] };
    let source = shown.as_deref().unwrap_or(layer);
    let position: CGPoint = unsafe { msg_send![source, position] };
    let bounds: CGRect = unsafe { msg_send![source, bounds] };
    let opacity: f32 = unsafe { msg_send![source, opacity] };
    let turned: AffineTransform = unsafe { msg_send![source, affineTransform] };

    Pose {
        time,
        values: [
            position.x + turned.shift_x,
            position.y + turned.shift_y,
            bounds.size.width * turned.scale_x,
            bounds.size.height * turned.scale_y,
            f64::from(opacity),
        ],
    }
}

fn moved(before: &Pose, after: &Pose) -> bool {
    before
        .values
        .iter()
        .zip(after.values)
        .any(|(left, right)| (left - right).abs() > STILL)
}

fn frame_line(layer: usize, pose: &Pose) -> String {
    let [x, y, width, height, opacity] = pose.values;

    json!({
        "kind": "frame", "time": pose.time, "layer": layer,
        "x": x, "y": y, "width": width, "height": height, "opacity": opacity,
    })
    .to_string()
}

fn class_name(object: &AnyObject) -> String {
    let name = unsafe { NSStringFromClass(object.class()) };

    unsafe { name.as_ref() }.map_or_else(String::new, ToString::to_string)
}

fn control_point(timing: &AnyObject, index: usize) -> [f32; 2] {
    let mut point = [0.0_f32; 2];
    let _: () =
        unsafe { msg_send![timing, getControlPointAtIndex: index, values: point.as_mut_ptr()] };

    point
}

fn animation_line(layer: usize, key: &NSString, animation: &AnyObject, time: f64) -> String {
    let duration: f64 = unsafe { msg_send![animation, duration] };
    let timing: Option<Retained<AnyObject>> = unsafe { msg_send![animation, timingFunction] };
    let is_spring: bool = unsafe { msg_send![animation, respondsToSelector: sel!(stiffness)] };
    let curve = timing.map(|timing| {
        let [first_x, first_y] = control_point(&timing, FIRST_CONTROL);
        let [second_x, second_y] = control_point(&timing, SECOND_CONTROL);

        [first_x, first_y, second_x, second_y].map(f64::from)
    });
    let mut line = json!({
        "kind": "animation", "time": time, "layer": layer, "key": key.to_string(),
        "class": class_name(animation), "duration": duration, "timing": curve,
    });

    if is_spring {
        let stiffness: CGFloat = unsafe { msg_send![animation, stiffness] };
        let damping: CGFloat = unsafe { msg_send![animation, damping] };
        let mass: CGFloat = unsafe { msg_send![animation, mass] };
        line["stiffness"] = json!(stiffness);
        line["damping"] = json!(damping);
        line["mass"] = json!(mass);
    }

    line.to_string()
}

fn describe_animations(recording: &Recording, layer: &AnyObject, id: usize, time: f64) {
    let keys: Option<Retained<objc2_foundation::NSArray<NSString>>> =
        unsafe { msg_send![layer, animationKeys] };

    for key in keys.iter().flat_map(|keys| keys.iter()) {
        let animation: Option<Retained<AnyObject>> =
            unsafe { msg_send![layer, animationForKey: &*key] };

        if let Some(animation) = animation {
            let address = Retained::as_ptr(&animation) as usize;

            if recording.described.borrow_mut().insert(address) {
                recording
                    .lines
                    .borrow_mut()
                    .push(animation_line(id, &key, &animation, time));
            }
        }
    }
}

fn visit(recording: &Recording, layer: &AnyObject, time: f64, budget: &mut usize) {
    if *budget == 0 {
        return;
    }

    *budget -= 1;
    let id = core::ptr::from_ref(layer) as usize;
    let pose = pose_of(layer, time);
    let before = recording.seen.borrow_mut().insert(id, pose);

    if let Some(before) = before {
        let was_moving = recording.moving.borrow().contains(&id);

        if moved(&before, &pose) {
            let mut lines = recording.lines.borrow_mut();

            if !was_moving {
                lines.push(frame_line(id, &before));
                recording.moving.borrow_mut().insert(id);
            }

            lines.push(frame_line(id, &pose));
        } else if was_moving {
            recording.moving.borrow_mut().remove(&id);
        }
    }

    describe_animations(recording, layer, id, time);

    let children: Option<Retained<objc2_foundation::NSArray<AnyObject>>> =
        unsafe { msg_send![layer, sublayers] };

    for child in children.iter().flat_map(|children| children.iter()) {
        visit(recording, &child, time, budget);
    }
}

fn record_frame(recording: &Recording, root: &AnyObject) {
    let time = unsafe { CACurrentMediaTime() };
    let mut budget = MOST_LAYERS;
    visit(recording, root, time, &mut budget);
    recording.ticks.set(recording.ticks.get() + 1);

    if recording.ticks.get().is_multiple_of(FLUSH_FRAMES) {
        flush(recording);
    }
}

fn flush(recording: &Recording) {
    let lines = core::mem::take(&mut *recording.lines.borrow_mut());

    if lines.is_empty() {
        return;
    }

    DispatchQueue::global_queue(GlobalQueueIdentifier::QualityOfService(
        DispatchQoS::Utility,
    ))
    .exec_async(move || {
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(output_path())
        {
            let _ = file.write_all((lines.join("\n") + "\n").as_bytes());
        }
    });
}

fn start() -> Retained<MotionRecorder> {
    let recorder = MotionRecorder::alloc().set_ivars(Recording::default());
    let recorder: Retained<MotionRecorder> = unsafe { msg_send![super(recorder), init] };
    let link: Retained<AnyObject> = unsafe {
        msg_send![class!(CADisplayLink), displayLinkWithTarget: &*recorder, selector: sel!(tick:)]
    };
    let range = frame_rate_range(FASTEST_RATE);
    let _: () = unsafe { msg_send![&*link, setPreferredFrameRateRange: range] };
    let run_loop: Retained<AnyObject> = unsafe { msg_send![class!(NSRunLoop), mainRunLoop] };
    let _: () =
        unsafe { msg_send![&*link, addToRunLoop: &*run_loop, forMode: NSRunLoopCommonModes] };
    recorder.ivars().link.replace(Some(link));

    recorder
}

fn stop(recorder: &MotionRecorder) {
    if let Some(link) = recorder.ivars().link.take() {
        let _: () = unsafe { msg_send![&*link, invalidate] };
    }

    flush(recorder.ivars());
}

fn frame_rate_range(rate: f32) -> FrameRateRange {
    FrameRateRange {
        minimum: rate,
        maximum: rate,
        preferred: rate,
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FrameRateRange {
    minimum: f32,
    maximum: f32,
    preferred: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AffineTransform {
    scale_x: CGFloat,
    shear_y: CGFloat,
    shear_x: CGFloat,
    scale_y: CGFloat,
    shift_x: CGFloat,
    shift_y: CGFloat,
}

unsafe impl objc2::Encode for AffineTransform {
    const ENCODING: objc2::Encoding =
        objc2::Encoding::Struct("CGAffineTransform", &[CGFloat::ENCODING; 6]);
}

unsafe impl objc2::Encode for FrameRateRange {
    const ENCODING: objc2::Encoding = objc2::Encoding::Struct(
        "CAFrameRateRange",
        &[f32::ENCODING, f32::ENCODING, f32::ENCODING],
    );
}

fn watch_marker() {
    let later = DispatchTime::try_from(RETRY_DELAY).unwrap_or(DispatchTime::NOW);
    let _ = DispatchQueue::main().after(later, || {
        if std::path::Path::new(&marker_path()).exists() {
            watch_marker();
            return;
        }

        RECORDER.with_borrow_mut(|recorder| {
            if let Some(recorder) = recorder.take() {
                stop(&recorder);
            }
        });
    });
}

fn begin(attempts: u32) {
    if MainThreadMarker::new().is_none() {
        return;
    }

    if window().is_none() {
        if attempts > 0 {
            let later = DispatchTime::try_from(RETRY_DELAY).unwrap_or(DispatchTime::NOW);
            let _ = DispatchQueue::main().after(later, move || begin(attempts - 1));
        }

        return;
    }

    let _ = std::fs::remove_file(output_path());
    RECORDER.with_borrow_mut(|recorder| *recorder = Some(start()));
    watch_marker();
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralStartMotionRecorder() {
    if std::path::Path::new(&marker_path()).exists() {
        begin(WINDOW_ATTEMPTS);
    }
}
