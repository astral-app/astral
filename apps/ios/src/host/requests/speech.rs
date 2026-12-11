use core::cell::Cell;
use std::path::PathBuf;

use astral_core::app;
use astral_core::app::host::Reply;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::{NSBundle, NSString, NSURL};
use serde_json::{Value, json};

use super::ns;

const NOT_DETERMINED: isize = 0;
const AUTHORIZED: isize = 3;
const USAGE_KEY: &str = "NSSpeechRecognitionUsageDescription";
const FORMATS: [&str; 6] = ["m4a", "wav", "caf", "mp3", "aiff", "aac"];

fn recognizer_class() -> Option<&'static AnyClass> {
    AnyClass::get(c"SFSpeechRecognizer")
}

fn has_usage_description() -> bool {
    let bundle = NSBundle::mainBundle();
    let value: Option<Retained<AnyObject>> =
        unsafe { msg_send![&bundle, objectForInfoDictionaryKey: &*ns(USAGE_KEY)] };

    value.is_some()
}

fn recognizer(language: &str) -> Option<Retained<AnyObject>> {
    let class = recognizer_class()?;
    let recognizer: Option<Retained<AnyObject>> = if language.is_empty() {
        unsafe { msg_send![msg_send![class, alloc], init] }
    } else {
        let locale: Retained<AnyObject> = unsafe {
            msg_send![msg_send![class!(NSLocale), alloc], initWithLocaleIdentifier: &*ns(language)]
        };
        unsafe { msg_send![msg_send![class, alloc], initWithLocale: &*locale] }
    };

    recognizer
}

fn status_reason(language: &str) -> &'static str {
    let Some(class) = recognizer_class() else {
        return "unsupported_system";
    };

    if !has_usage_description() {
        return "no_usage_description";
    }

    let status: isize = unsafe { msg_send![class, authorizationStatus] };

    if status != AUTHORIZED && status != NOT_DETERMINED {
        return "denied";
    }

    let Some(recognizer) = recognizer(language) else {
        return "unsupported_language";
    };
    let on_device: Bool = unsafe { msg_send![&recognizer, supportsOnDeviceRecognition] };

    if !on_device.as_bool() {
        return "no_on_device_model";
    }

    if status == NOT_DETERMINED {
        "not_determined"
    } else {
        "available"
    }
}

pub(super) fn availability(language: &str) -> Reply {
    let reason = status_reason(language);
    let available = matches!(reason, "available" | "not_determined");

    Reply::Text(Some(
        json!({ "available": available, "reason": reason, "formats": FORMATS }).to_string(),
    ))
}

fn finish(request: u64, result: &Value) {
    app::complete_platform_callback(request, result);
}

fn start_recognition(request: u64, file: PathBuf, language: String) {
    let Some(recognizer) = recognizer(&language) else {
        finish(
            request,
            &json!({ "error": "no recognizer for this language" }),
        );
        return;
    };
    let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
    let recognition: Retained<AnyObject> = unsafe {
        msg_send![msg_send![class!(SFSpeechURLRecognitionRequest), alloc], initWithURL: &*url]
    };
    unsafe {
        let _: () = msg_send![&recognition, setRequiresOnDeviceRecognition: true];
        let _: () = msg_send![&recognition, setShouldReportPartialResults: false];
    }
    let finished = Cell::new(false);
    let held = recognizer.clone();
    let handler = RcBlock::new(move |result: *mut AnyObject, error: *mut AnyObject| {
        if finished.get() {
            return;
        }

        let _ = &held;
        let outcome = if let Some(result) = unsafe { result.as_ref() } {
            let is_final: Bool = unsafe { msg_send![result, isFinal] };

            if !is_final.as_bool() {
                return;
            }

            let best: Retained<AnyObject> = unsafe { msg_send![result, bestTranscription] };
            let text: Retained<NSString> = unsafe { msg_send![&best, formattedString] };
            json!({ "text": text.to_string() })
        } else if let Some(error) = unsafe { error.as_ref() } {
            let description: Retained<NSString> = unsafe { msg_send![error, localizedDescription] };
            json!({ "error": description.to_string() })
        } else {
            return;
        };

        finished.set(true);
        let _ = std::fs::remove_file(&file);
        finish(request, &outcome);
    });
    let task: Option<Retained<AnyObject>> = unsafe {
        msg_send![&recognizer, recognitionTaskWithRequest: &*recognition, resultHandler: &*handler]
    };

    if task.is_none() {
        finish(
            request,
            &json!({ "error": "speech recognition did not start" }),
        );
    }
}

fn temporary_file(request: u64, extension: &str, data: &[u8]) -> Option<PathBuf> {
    let path = std::env::temp_dir().join(format!("astral-speech-{request}.{extension}"));
    std::fs::write(&path, data).ok()?;

    Some(path)
}

pub(super) fn transcribe(request: u64, data: &[u8], format: &str, language: &str) -> Reply {
    if !FORMATS.contains(&format) {
        return Reply::Flag(false);
    }

    let reason = status_reason(language);

    if !matches!(reason, "available" | "not_determined") {
        return Reply::Flag(false);
    }

    let Some(file) = temporary_file(request, format, data) else {
        return Reply::Flag(false);
    };
    let language = language.to_owned();

    if reason == "available" {
        start_recognition(request, file, language);
        return Reply::Flag(true);
    }

    let Some(class) = recognizer_class() else {
        return Reply::Flag(false);
    };
    let authorized = RcBlock::new(move |status: isize| {
        if status == AUTHORIZED {
            start_recognition(request, file.clone(), language.clone());
        } else {
            let _ = std::fs::remove_file(&file);
            finish(
                request,
                &json!({ "error": "speech recognition was not allowed" }),
            );
        }
    });
    let _: () = unsafe { msg_send![class, requestAuthorization: &*authorized] };

    Reply::Flag(true)
}
