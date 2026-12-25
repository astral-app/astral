use astral_core::app::{self, network};
use astral_core::network::gateway_zstd::GatewayTranscoder;
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{Message, class, msg_send, sel};
use objc2_foundation::NSData;

use super::request_fields::{ns_string, string_of};
use super::{DATA_MESSAGE, GOING_AWAY, INVALID_SESSION, NEW_SESSION_LOG, STRING_MESSAGE, gateway};

pub(super) fn web_socket_message(text: &str) -> Retained<AnyObject> {
    unsafe {
        msg_send![msg_send![class!(NSURLSessionWebSocketMessage), alloc], initWithString: &*ns_string(text)]
    }
}

fn data_message(bytes: &[u8]) -> Retained<AnyObject> {
    let data = NSData::with_bytes(bytes);

    unsafe {
        msg_send![msg_send![class!(NSURLSessionWebSocketMessage), alloc], initWithData: &*data]
    }
}

fn binary_message(message: &AnyObject) -> Option<Vec<u8>> {
    let kind: isize = unsafe { msg_send![message, type] };

    if kind != DATA_MESSAGE {
        return None;
    }

    let data: Option<Retained<NSData>> = unsafe { msg_send![message, data] };

    data.map(|data| data.to_vec())
}

pub(super) fn transcoding() -> bool {
    gateway(|gateway| gateway.transcoder.is_some()).unwrap_or(false)
}

fn with_transcoder<T>(
    work: impl FnOnce(&mut GatewayTranscoder) -> T,
) -> Option<T> {
    gateway(|gateway| gateway.transcoder.as_mut().map(work)).flatten()
}

fn changed_gateway_text(text: &str) -> Option<String> {
    let processed = app::process_gateway_message(text);

    if !app::staff_dev_tools_enabled() {
        return processed;
    }

    network::mark_staff_ready(processed.as_deref().unwrap_or(text)).or(processed)
}

pub(super) fn gateway_message(text: &str) -> Retained<AnyObject> {
    with_transcoder(|transcoder| transcoder.write(text)).map_or_else(
        || web_socket_message(text),
        |bytes| data_message(&bytes),
    )
}

fn drop_gateway_stream(task: Option<&AnyObject>, error: &std::io::Error) {
    app::developer_log(&format!(
        "network filter: failed to decode a gateway frame, reconnecting: {error}"
    ));
    gateway(|gateway| gateway.transcoder = None);
    let nothing: *mut AnyObject = core::ptr::null_mut();

    if let Some(task) = task {
        let _: () = unsafe { msg_send![task, cancelWithCloseCode: GOING_AWAY, reason: nothing] };
    }
}

pub(super) fn transcoded(
    task: Option<&AnyObject>,
    message: &AnyObject,
) -> Option<Retained<AnyObject>> {
    let frame = binary_message(message)?;

    let text = match with_transcoder(|transcoder| transcoder.decode(&frame))? {
        Ok(text) => text,
        Err(error) => {
            drop_gateway_stream(task, &error);
            return None;
        }
    };

    let changed = changed_gateway_text(&text);
    let passes = changed.is_none()
        && with_transcoder(|transcoder| transcoder.passes(&frame)).unwrap_or(false);

    if passes {
        return Some(message.retain());
    }

    Some(gateway_message(&changed.unwrap_or(text)))
}

pub(super) fn text_message(message: &AnyObject) -> Option<String> {
    let kind: isize = unsafe { msg_send![message, type] };

    if kind != STRING_MESSAGE {
        return None;
    }

    string_of(message, sel!(string))
}

pub(super) fn with_staff_ready(
    message: Option<Retained<AnyObject>>,
) -> Option<Retained<AnyObject>> {
    let message = message?;

    if !app::staff_dev_tools_enabled() {
        return Some(message);
    }

    let Some(text) = text_message(&message) else {
        network::note_compressed_frame();
        return Some(message);
    };

    Some(network::mark_staff_ready(&text).map_or(message, |marked| web_socket_message(&marked)))
}

pub(super) fn next_injected() -> Option<String> {
    gateway(|gateway| gateway.injected.pop_front()).flatten()
}

pub(super) fn queue_injected(message: String) {
    gateway(|gateway| gateway.injected.push_back(message));
}

pub(super) fn current_task() -> Option<Retained<AnyObject>> {
    gateway(|gateway| gateway.task.as_ref().and_then(Weak::load)).flatten()
}

pub(super) fn is_gateway_task(task: *mut AnyObject) -> bool {
    !task.is_null()
        && current_task().is_some_and(|current| Retained::as_ptr(&current).cast_mut() == task)
}

pub(super) fn invalidate_resumed_session(task: *mut AnyObject) {
    let readable = gateway(|gateway| gateway.readable).unwrap_or(false);

    if readable && is_gateway_task(task) && app::take_invalid_gateway_session() {
        queue_injected(INVALID_SESSION.into());
        app::developer_log(NEW_SESSION_LOG);
    }
}
