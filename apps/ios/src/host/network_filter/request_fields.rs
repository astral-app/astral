use astral_core::support::address;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{msg_send, sel};
use objc2_foundation::{NSData, NSString, NSURL};
use serde_json::{Map, Value};

use crate::runtime::bridging::json_value;

use super::MAX_MESSAGE_BODY;

pub(super) fn retained(pointer: *mut AnyObject) -> Option<Retained<AnyObject>> {
    unsafe { Retained::retain(pointer) }
}

pub(super) fn as_pointer(object: Option<&AnyObject>) -> *mut AnyObject {
    object.map_or(core::ptr::null_mut(), |object| {
        core::ptr::from_ref(object).cast_mut()
    })
}

pub(super) fn string_of(object: &AnyObject, selector: Sel) -> Option<String> {
    let value: Option<Retained<NSString>> = unsafe { msg_send![object, performSelector: selector] };

    value.map(|value| value.to_string())
}

pub(super) fn ns_string(text: &str) -> Retained<NSString> {
    NSString::from_str(text)
}

pub(super) fn url_of(object: &AnyObject) -> Option<Retained<NSURL>> {
    unsafe { msg_send![object, URL] }
}

pub(super) fn host_of(url: &NSURL) -> String {
    address::host_of(&absolute_string(Some(url)))
}

pub(super) fn url_as_read(text: &str) -> Option<Retained<NSURL>> {
    let host = address::host_of(text);

    NSURL::URLWithString(&ns_string(text)).filter(|url| {
        !host.is_empty()
            && string_of(url, sel!(host)).is_some_and(|read| read.eq_ignore_ascii_case(&host))
    })
}

pub(super) fn path_of(url: &NSURL) -> String {
    string_of(url, sel!(path))
        .filter(|path| !path.is_empty())
        .unwrap_or_else(|| "/".into())
}

pub(super) fn absolute_string(url: Option<&NSURL>) -> String {
    url.and_then(|url| string_of(url, sel!(absoluteString)))
        .unwrap_or_default()
}

pub(super) fn http_method(request: &AnyObject) -> String {
    string_of(request, sel!(HTTPMethod)).unwrap_or_else(|| "GET".into())
}

pub(super) fn header(request: &AnyObject, name: &str) -> Option<String> {
    let value: Option<Retained<NSString>> =
        unsafe { msg_send![request, valueForHTTPHeaderField: &*ns_string(name)] };

    value.map(|value| value.to_string())
}

pub(super) fn header_fields(object: &AnyObject, selector: Sel) -> Map<String, Value> {
    let fields: Option<Retained<AnyObject>> =
        unsafe { msg_send![object, performSelector: selector] };

    match fields.map(|fields| json_value(&fields)) {
        Some(Value::Object(fields)) => fields,
        _ => Map::new(),
    }
}

pub(super) fn body_of_request(request: &AnyObject) -> Option<Retained<NSData>> {
    unsafe { msg_send![request, HTTPBody] }
}

pub(super) fn body_stream(request: &AnyObject) -> Option<Retained<AnyObject>> {
    unsafe { msg_send![request, HTTPBodyStream] }
}

pub(super) fn is_json_body(request: &AnyObject) -> bool {
    let body = body_of_request(request);

    if body.is_none() && body_stream(request).is_none() {
        return false;
    }

    if body.is_some_and(|body| body.length() > MAX_MESSAGE_BODY) {
        return false;
    }

    header(request, "Content-Type")
        .is_some_and(|kind| kind.to_lowercase().contains("application/json"))
}
