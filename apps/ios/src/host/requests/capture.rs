use core::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::time::Duration;

use astral_core::app;
use astral_core::app::host::Reply;
use astral_core::lua::host::capture::Captured;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send};
use objc2_core_foundation::{CGFloat, CGPoint, CGRect, CGSize};
use objc2_foundation::{NSData, NSDictionary, NSNumber, NSString, NSURL};

use super::main_thread::{background, main_after, main_async};
use super::ns;
use crate::phoenix::image::top_controller;
use crate::runtime::shared::Sendable;

const LIBRARY_SOURCE: isize = 0;
const CAMERA_SOURCE: isize = 1;
const REAR_CAMERA: isize = 0;
const FRONT_CAMERA: isize = 1;
const DENIED: isize = 2;
const RESTRICTED: isize = 1;
const JPEG_QUALITY: CGFloat = 0.85;
const ALERT_STYLE: isize = 1;
const DEFAULT_ACTION: isize = 0;
const CANCEL_ACTION: isize = 1;
const AAC: u32 = 0x6161_6320;
const SAMPLE_RATE: f64 = 44_100.0;
const BIT_RATE: u32 = 96_000;
const MS_PER_SECOND: f64 = 1000.0;
const SECONDS_PER_MINUTE: i64 = 60;
const TICK: Duration = Duration::from_millis(500);

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVMediaTypeVideo: &'static NSString;
    static AVMediaTypeAudio: &'static NSString;
    static AVFormatIDKey: &'static NSString;
    static AVSampleRateKey: &'static NSString;
    static AVNumberOfChannelsKey: &'static NSString;
    static AVEncoderBitRateKey: &'static NSString;
    static AVAudioSessionCategoryPlayAndRecord: &'static NSString;
    static AVAudioSessionModeVoiceChat: &'static NSString;
    static AVAudioSessionModeVideoChat: &'static NSString;
}

#[link(name = "UIKit", kind = "framework")]
unsafe extern "C" {
    static UIImagePickerControllerOriginalImage: &'static NSString;
    fn UIImageJPEGRepresentation(image: &AnyObject, quality: CGFloat) -> *mut NSData;
}

struct Shot {
    data: Vec<u8>,
    format: &'static str,
    size: CGSize,
    duration_ms: i64,
}

fn deliver(request: u64, outcome: Result<Shot, &'static str>) {
    background(move || {
        app::complete_capture(
            request,
            outcome
                .as_ref()
                .map_err(|reason| *reason)
                .map(|shot| Captured {
                    data: &shot.data,
                    format: shot.format,
                    width: shot.size.width as i64,
                    height: shot.size.height as i64,
                    duration_ms: shot.duration_ms,
                }),
        );
    });
}

struct Recording {
    request: u64,
    recorder: Retained<AnyObject>,
    alert: Retained<AnyObject>,
    file: PathBuf,
    seconds: i64,
    category: Option<Retained<NSString>>,
    options: usize,
}

thread_local! {
    static CAMERA: RefCell<Option<Retained<CameraDelegate>>> = const { RefCell::new(None) };
    static RECORDING: RefCell<Option<Recording>> = const { RefCell::new(None) };
    static ASKING: Cell<Option<u64>> = const { Cell::new(None) };
}

struct CameraState {
    request: u64,
    max_side: CGFloat,
    picker: RefCell<Option<Retained<AnyObject>>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "AstralCameraDelegate"]
    #[thread_kind = MainThreadOnly]
    #[ivars = CameraState]
    struct CameraDelegate;

    impl CameraDelegate {
        #[unsafe(method(imagePickerController:didFinishPickingMediaWithInfo:))]
        fn did_finish(&self, _picker: &AnyObject, info: &NSDictionary<NSString, AnyObject>) {
            let image = info.objectForKey(unsafe { UIImagePickerControllerOriginalImage });
            let request = self.ivars().request;
            let photo = image.and_then(|image| encoded(&image, self.ivars().max_side));
            self.close();

            match photo {
                Some((data, size)) => deliver(request, Ok(Shot {
                    data: data.to_vec(),
                    format: "jpg",
                    size,
                    duration_ms: 0,
                })),
                None => deliver(request, Err("unavailable")),
            }
        }

        #[unsafe(method(imagePickerControllerDidCancel:))]
        fn did_cancel(&self, _picker: &AnyObject) {
            self.close();
            deliver(self.ivars().request, Err("cancelled"));
        }
    }
);

impl CameraDelegate {
    fn is_shown(&self) -> bool {
        self.ivars().picker.borrow().as_ref().is_some_and(|picker| {
            let presenting: Option<Retained<AnyObject>> =
                unsafe { msg_send![&**picker, presentingViewController] };

            presenting.is_some()
        })
    }

    fn close(&self) {
        CAMERA.set(None);

        if let Some(picker) = self.ivars().picker.take() {
            dismiss(&picker);
        }
    }
}

fn dismiss(controller: &AnyObject) {
    let nothing: *const AnyObject = core::ptr::null();

    let _: () =
        unsafe { msg_send![controller, dismissViewControllerAnimated: true, completion: nothing] };
}

fn present(top: &AnyObject, controller: &AnyObject) {
    let nothing: *const AnyObject = core::ptr::null();

    let _: () = unsafe {
        msg_send![top, presentViewController: controller, animated: true, completion: nothing]
    };
}

fn encoded(image: &AnyObject, max_side: CGFloat) -> Option<(Retained<NSData>, CGSize)> {
    let size: CGSize = unsafe { msg_send![image, size] };
    let scale = (max_side / size.width.max(size.height)).min(1.0);

    let fitted = CGSize {
        width: (size.width * scale).round().max(1.0),
        height: (size.height * scale).round().max(1.0),
    };

    let format: Retained<AnyObject> =
        unsafe { msg_send![class!(UIGraphicsImageRendererFormat), defaultFormat] };

    let _: () = unsafe { msg_send![&*format, setScale: 1.0 as CGFloat] };

    let renderer: Retained<AnyObject> = unsafe {
        msg_send![msg_send![class!(UIGraphicsImageRenderer), alloc], initWithSize: fitted, format: &*format]
    };

    let drawn: Retained<AnyObject> = image_ref(image);
    let draw = RcBlock::new(move |_context: *mut AnyObject| {
        let bounds = CGRect {
            origin: CGPoint { x: 0.0, y: 0.0 },
            size: fitted,
        };

        let _: () = unsafe { msg_send![&*drawn, drawInRect: bounds] };
    });
    let resized: Retained<AnyObject> = unsafe { msg_send![&*renderer, imageWithActions: &*draw] };
    let data = unsafe { Retained::retain(UIImageJPEGRepresentation(&resized, JPEG_QUALITY)) }?;

    Some((data, fitted))
}

fn image_ref(image: &AnyObject) -> Retained<AnyObject> {
    unsafe { msg_send![image, self] }
}

fn session() -> Retained<AnyObject> {
    unsafe { msg_send![class!(AVAudioSession), sharedInstance] }
}

fn in_a_call() -> bool {
    let mode: Option<Retained<NSString>> = unsafe { msg_send![&*session(), mode] };

    mode.is_some_and(|mode| unsafe {
        mode.isEqualToString(AVAudioSessionModeVoiceChat)
            || mode.isEqualToString(AVAudioSessionModeVideoChat)
    })
}

fn busy() -> bool {
    CAMERA.with_borrow(Option::is_some)
        || RECORDING.with_borrow(Option::is_some)
        || ASKING.get().is_some()
        || in_a_call()
}

fn with_access(media: &'static NSString, request: u64, then: impl FnOnce() + Send + 'static) {
    let Some(device) = AnyClass::get(c"AVCaptureDevice") else {
        deliver(request, Err("unavailable"));
        return;
    };

    let status: isize = unsafe { msg_send![device, authorizationStatusForMediaType: media] };

    if status == DENIED || status == RESTRICTED {
        deliver(request, Err("denied"));
        return;
    }

    ASKING.set(Some(request));
    let then = Sendable(Cell::new(Some(then)));
    let answered = RcBlock::new(move |granted: Bool| {
        let then = then.0.take();
        main_async(move || {
            if ASKING.take() != Some(request) {
                return;
            }

            match then.filter(|_| granted.as_bool()) {
                Some(then) => then(),
                None => deliver(request, Err("denied")),
            }
        });
    });

    let _: () = unsafe {
        msg_send![device, requestAccessForMediaType: media, completionHandler: &*answered]
    };
}

fn open_picker(request: u64, source: isize, max_side: i64, prepare: impl FnOnce(&AnyObject)) {
    let picker_class = class!(UIImagePickerController);
    let available: bool = unsafe { msg_send![picker_class, isSourceTypeAvailable: source] };

    let (Some(marker), Some(top), true) = (MainThreadMarker::new(), top_controller(), available)
    else {
        deliver(request, Err("unavailable"));
        return;
    };

    let picker: Retained<AnyObject> = unsafe { msg_send![picker_class, new] };

    let state = CameraState {
        request,
        max_side: max_side as CGFloat,
        picker: RefCell::new(Some(picker.clone())),
    };

    let delegate: Retained<CameraDelegate> =
        unsafe { msg_send![super(CameraDelegate::alloc(marker).set_ivars(state)), init] };

    let _: () = unsafe { msg_send![&*picker, setSourceType: source] };
    prepare(&picker);
    let _: () = unsafe { msg_send![&*picker, setDelegate: &*delegate] };
    CAMERA.set(Some(delegate));
    present(&top, &picker);
}

fn open_camera(request: u64, front: bool, max_side: i64) {
    let camera = if front { FRONT_CAMERA } else { REAR_CAMERA };

    open_picker(request, CAMERA_SOURCE, max_side, |picker| {
        let has: bool =
            unsafe { msg_send![class!(UIImagePickerController), isCameraDeviceAvailable: camera] };

        if has {
            let _: () = unsafe { msg_send![picker, setCameraDevice: camera] };
        }
    });
}

pub(super) fn pick_photo(request: u64, max_side: i64) -> Reply {
    main_async(move || {
        if CAMERA.with_borrow(|delegate| delegate.as_deref().is_some_and(CameraDelegate::is_shown))
        {
            deliver(request, Err("busy"));
            return;
        }

        open_picker(request, LIBRARY_SOURCE, max_side, |_| {});
    });

    Reply::Flag(true)
}

pub(super) fn capture_photo(request: u64, front: bool, max_side: i64) -> Reply {
    main_async(move || {
        if busy() {
            deliver(request, Err("busy"));
            return;
        }

        with_access(unsafe { AVMediaTypeVideo }, request, move || {
            open_camera(request, front, max_side);
        });
    });

    Reply::Flag(true)
}

fn recorder(file: &std::path::Path) -> Option<Retained<AnyObject>> {
    let keys = unsafe {
        [
            AVFormatIDKey,
            AVSampleRateKey,
            AVNumberOfChannelsKey,
            AVEncoderBitRateKey,
        ]
    };

    let values = [
        NSNumber::new_u32(AAC),
        NSNumber::new_f64(SAMPLE_RATE),
        NSNumber::new_u32(1),
        NSNumber::new_u32(BIT_RATE),
    ];
    let settings = NSDictionary::from_retained_objects(&keys, &values);
    let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
    let failure: *mut *mut AnyObject = core::ptr::null_mut();

    unsafe {
        msg_send![msg_send![class!(AVAudioRecorder), alloc], initWithURL: &*url, settings: &*settings, error: failure]
    }
}

fn clock(seconds: i64) -> String {
    format!(
        "{}:{:02}",
        seconds / SECONDS_PER_MINUTE,
        seconds % SECONDS_PER_MINUTE
    )
}

fn recorded_seconds(recorder: &AnyObject) -> f64 {
    unsafe { msg_send![recorder, currentTime] }
}

fn recording_alert(request: u64, seconds: i64) -> Retained<AnyObject> {
    let alert: Retained<AnyObject> = unsafe {
        msg_send![class!(UIAlertController), alertControllerWithTitle: &*ns("Recording"), message: &*ns(&format!("0:00 / {}", clock(seconds))), preferredStyle: ALERT_STYLE]
    };

    for (title, style, keep) in [
        ("Cancel", CANCEL_ACTION, false),
        ("Stop", DEFAULT_ACTION, true),
    ] {
        let pressed = RcBlock::new(move |_action: *mut AnyObject| finish(request, keep));

        let action: Retained<AnyObject> = unsafe {
            msg_send![class!(UIAlertAction), actionWithTitle: &*ns(title), style: style, handler: &*pressed]
        };

        let _: () = unsafe { msg_send![&*alert, addAction: &*action] };
    }

    alert
}

fn tick(request: u64) {
    let state = RECORDING.with_borrow(|recording| {
        let recording = recording.as_ref().filter(|held| held.request == request)?;
        let elapsed = recorded_seconds(&recording.recorder);
        let message = format!("{} / {}", clock(elapsed as i64), clock(recording.seconds));
        let _: () = unsafe { msg_send![&*recording.alert, setMessage: &*ns(&message)] };

        Some(elapsed >= recording.seconds as f64)
    });

    match state {
        Some(true) => finish(request, true),
        Some(false) => main_after(TICK, move || tick(request)),
        None => {}
    }
}

fn start_recording(request: u64, seconds: i64) {
    let Some(top) = top_controller() else {
        deliver(request, Err("unavailable"));
        return;
    };

    let session = session();
    let category: Option<Retained<NSString>> = unsafe { msg_send![&*session, category] };
    let options: usize = unsafe { msg_send![&*session, categoryOptions] };
    let failure: *mut *mut AnyObject = core::ptr::null_mut();
    let file = std::env::temp_dir().join(format!("astral-recording-{request}.m4a"));

    let ready: bool = unsafe {
        msg_send![&*session, setCategory: AVAudioSessionCategoryPlayAndRecord, error: failure]
    };

    let active: bool = unsafe { msg_send![&*session, setActive: true, error: failure] };
    let started = recorder(&file)
        .filter(|recorder| ready && active && unsafe { msg_send![&**recorder, record] });

    let Some(recorder) = started else {
        restore(category.as_deref(), options);
        deliver(request, Err("unavailable"));
        return;
    };

    let alert = recording_alert(request, seconds);
    present(&top, &alert);
    RECORDING.set(Some(Recording {
        request,
        recorder,
        alert,
        file,
        seconds,
        category,
        options,
    }));
    tick(request);
}

fn restore(category: Option<&NSString>, options: usize) {
    let failure: *mut *mut AnyObject = core::ptr::null_mut();

    if let Some(category) = category {
        let _: bool = unsafe {
            msg_send![&*session(), setCategory: category, withOptions: options, error: failure]
        };
    }
}

fn close_recording(request: u64) -> Option<(PathBuf, f64)> {
    let recording =
        RECORDING.with_borrow_mut(|recording| recording.take_if(|held| held.request == request))?;
    let elapsed = recorded_seconds(&recording.recorder);
    let _: () = unsafe { msg_send![&*recording.recorder, stop] };
    dismiss(&recording.alert);
    restore(recording.category.as_deref(), recording.options);

    Some((recording.file, elapsed))
}

fn finish(request: u64, keep: bool) {
    let Some((file, elapsed)) = close_recording(request) else {
        return;
    };

    let data = keep.then(|| std::fs::read(&file));
    let _ = std::fs::remove_file(&file);

    match data {
        Some(Ok(data)) => deliver(
            request,
            Ok(Shot {
                data,
                format: "m4a",
                size: CGSize::ZERO,
                duration_ms: (elapsed * MS_PER_SECOND) as i64,
            }),
        ),
        Some(Err(_)) => deliver(request, Err("unavailable")),
        None => deliver(request, Err("cancelled")),
    }
}

pub(super) fn record_audio(request: u64, seconds: i64) -> Reply {
    main_async(move || {
        if busy() {
            deliver(request, Err("busy"));
            return;
        }

        with_access(unsafe { AVMediaTypeAudio }, request, move || {
            start_recording(request, seconds);
        });
    });

    Reply::Flag(true)
}

pub(super) fn stop_recording(request: u64) -> Reply {
    main_async(move || finish(request, true));

    Reply::Flag(true)
}

pub(super) fn cancel(request: u64) -> Reply {
    main_async(move || {
        if ASKING.get() == Some(request) {
            ASKING.set(None);
        }

        if let Some((file, _)) = close_recording(request) {
            let _ = std::fs::remove_file(file);
        }

        let camera = CAMERA
            .with_borrow(Clone::clone)
            .filter(|camera| camera.ivars().request == request);

        if let Some(camera) = camera {
            camera.close();
        }
    });

    Reply::Done
}
