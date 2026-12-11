use core::ptr::null_mut;
use core::time::Duration;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use astral_core::app;
use astral_core::app::host::Reply;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString};
use serde_json::{Value, json};

const ACCURATE: isize = 0;
const FAST: isize = 1;
const TIMEOUT: Duration = Duration::from_secs(20);

fn error_text(error: *mut AnyObject) -> String {
    unsafe { error.as_ref() }.map_or_else(
        || "text recognition failed".into(),
        |error| {
            let description: Retained<NSString> = unsafe { msg_send![error, localizedDescription] };
            format!("text recognition failed: {description}")
        },
    )
}

fn recognized_lines(data: &[u8], fast: bool) -> Result<Vec<Value>, String> {
    let data = NSData::with_bytes(data);
    let options = NSDictionary::<NSString, AnyObject>::new();
    let handler: Option<Retained<AnyObject>> = unsafe {
        msg_send![msg_send![class!(VNImageRequestHandler), alloc], initWithData: &*data, options: &*options]
    };
    let handler = handler.ok_or("the image could not be read")?;
    let request: Retained<AnyObject> =
        unsafe { msg_send![msg_send![class!(VNRecognizeTextRequest), alloc], init] };
    unsafe {
        let _: () = msg_send![&request, setRecognitionLevel: if fast { FAST } else { ACCURATE }];
        let _: () = msg_send![&request, setUsesLanguageCorrection: !fast];
    }
    let requests = NSArray::from_retained_slice(std::slice::from_ref(&request));
    let mut error: *mut AnyObject = null_mut();
    let performed: Bool =
        unsafe { msg_send![&handler, performRequests: &*requests, error: &mut error] };

    if !performed.as_bool() {
        return Err(error_text(error));
    }

    let results: Option<Retained<NSArray<AnyObject>>> = unsafe { msg_send![&request, results] };
    let Some(results) = results else {
        return Ok(Vec::new());
    };

    Ok(results
        .iter()
        .filter_map(|observation| {
            let candidates: Retained<NSArray<AnyObject>> =
                unsafe { msg_send![&observation, topCandidates: 1usize] };
            let candidate = candidates.firstObject()?;
            let text: Retained<NSString> = unsafe { msg_send![&candidate, string] };
            let confidence: f32 = unsafe { msg_send![&candidate, confidence] };
            let bounds: CGRect = unsafe { msg_send![&observation, boundingBox] };

            Some(json!({
                "text": text.to_string(),
                "confidence": confidence,
                "x": bounds.origin.x,
                "y": 1.0 - bounds.origin.y - bounds.size.height,
                "width": bounds.size.width,
                "height": bounds.size.height,
            }))
        })
        .collect())
}

pub(super) fn recognize_text(request: u64, data: &[u8], fast: bool) -> Reply {
    let data = data.to_vec();
    let delivered = Arc::new(AtomicBool::new(false));
    let finish = {
        let delivered = Arc::clone(&delivered);
        move |result: Value| {
            if !delivered.swap(true, Ordering::AcqRel) {
                app::complete_platform_callback(request, &result);
            }
        }
    };
    let timeout = finish.clone();
    let started = std::thread::Builder::new()
        .name("astral-vision".into())
        .spawn(move || {
            let result = autoreleasepool(|_| match recognized_lines(&data, fast) {
                Ok(lines) => {
                    let text: Vec<&str> = lines
                        .iter()
                        .filter_map(|line| line["text"].as_str())
                        .collect();

                    json!({ "text": text.join("\n"), "lines": lines })
                }
                Err(error) => json!({ "error": error }),
            });
            finish(result);
        })
        .is_ok();

    if started {
        astral_core::support::executor::after(TIMEOUT, move || {
            timeout(json!({ "error": "text recognition timed out" }));
        });
    }

    Reply::Flag(started)
}
