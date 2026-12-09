use std::collections::HashMap;

use astral_core::app::network;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{AnyThread, class, msg_send, sel};
use objc2_foundation::{NSData, NSString, NSURL};
use serde_json::{Map, Value, json};

use super::request_fields::{
    absolute_string, as_pointer, body_of_request, body_stream, header_fields, host_of, http_method,
    is_json_body, ns_string, path_of, url_of,
};

use super::{MAX_MESSAGE_BODY, OK, STREAM_CHUNK};

pub(super) fn plan(request: &AnyObject, note: bool) -> network::Plan {
    let url = url_of(request);
    let method = http_method(request);
    let absolute = absolute_string(url.as_deref());
    let host = url.as_deref().map(host_of).unwrap_or_default();
    let path = url.as_deref().map_or_else(|| "/".into(), path_of);
    let headers = Value::Object(header_fields(request, sel!(allHTTPHeaderFields))).to_string();

    let probe = network::Probe {
        method: &method,
        url: &absolute,
        host: &host,
        path: &path,
        headers: &headers,
        json_body: is_json_body(request),
    };

    if note {
        network::note(&probe);
    }

    network::plan(&probe)
}

fn streamed_body(stream: &AnyObject) -> Retained<NSData> {
    let mut body = Vec::new();
    let mut buffer = [0u8; STREAM_CHUNK];
    let _: () = unsafe { msg_send![stream, open] };

    while body.len() <= MAX_MESSAGE_BODY {
        let read: isize =
            unsafe { msg_send![stream, read: buffer.as_mut_ptr(), maxLength: STREAM_CHUNK] };

        let Ok(read) = usize::try_from(read) else {
            break;
        };

        if read == 0 {
            break;
        }

        body.extend_from_slice(&buffer[..read]);
    }

    let _: () = unsafe { msg_send![stream, close] };

    NSData::with_bytes(&body)
}

pub(super) fn materialize_body(request: &AnyObject) {
    if body_of_request(request).is_some() {
        return;
    }

    let Some(stream) = body_stream(request) else {
        return;
    };

    let body = streamed_body(&stream);
    let _: () = unsafe { msg_send![request, setHTTPBody: &*body] };
}

fn header_pairs(fields: &Map<String, Value>) -> Value {
    fields
        .iter()
        .map(|(name, value)| {
            let value = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            json!([name.to_lowercase(), value])
        })
        .collect()
}

fn base64(data: Option<&NSData>) -> String {
    data.and_then(|data| {
        string_of_with(data, |data| unsafe {
            msg_send![data, base64EncodedStringWithOptions: 0usize]
        })
    })
    .unwrap_or_default()
}

fn string_of_with(
    object: &NSData,
    read: impl FnOnce(&NSData) -> Option<Retained<NSString>>,
) -> Option<String> {
    read(object).map(|value| value.to_string())
}

pub(super) fn plain_request(request: &AnyObject) -> Value {
    let url = url_of(request);

    json!({
        "method": http_method(request),
        "url": absolute_string(url.as_deref()),
        "path": url.as_deref().map_or_else(|| "/".into(), path_of),
        "headers": header_pairs(&header_fields(request, sel!(allHTTPHeaderFields))),
        "body_base64": base64(body_of_request(request).as_deref()),
    })
}

pub(super) fn body_of(plain: &Value) -> Retained<NSData> {
    let encoded = ns_string(plain["body_base64"].as_str().unwrap_or_default());

    let decoded: Option<Retained<NSData>> = unsafe {
        msg_send![NSData::alloc(), initWithBase64EncodedString: &*encoded, options: 0usize]
    };

    decoded.unwrap_or_default()
}

fn headers_of(plain: &Value) -> HashMap<String, String> {
    plain["headers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|pair| match pair.as_array().map(Vec::as_slice) {
            Some([Value::String(name), Value::String(value)]) => {
                Some((name.clone(), value.clone()))
            }
            _ => None,
        })
        .collect()
}

fn dictionary(headers: &HashMap<String, String>) -> Retained<AnyObject> {
    let dictionary: Retained<AnyObject> =
        unsafe { msg_send![class!(NSMutableDictionary), dictionary] };

    for (name, value) in headers {
        let _: () = unsafe {
            msg_send![&*dictionary, setObject: &*ns_string(value), forKey: &*ns_string(name)]
        };
    }

    dictionary
}

pub(super) fn apply_plain_request(request: &AnyObject, plain: &Value) {
    if let Some(url) = plain["url"]
        .as_str()
        .and_then(|url| NSURL::URLWithString(&ns_string(url)))
    {
        let _: () = unsafe { msg_send![request, setURL: &*url] };
    }

    if let Some(method) = plain["method"].as_str() {
        let _: () = unsafe { msg_send![request, setHTTPMethod: &*ns_string(method)] };
    }

    let mut headers = headers_of(plain);
    headers.remove("content-length");
    let nothing: *mut AnyObject = core::ptr::null_mut();

    unsafe {
        let _: () = msg_send![request, setAllHTTPHeaderFields: &*dictionary(&headers)];
        let _: () = msg_send![request, setHTTPBodyStream: nothing];
        let _: () = msg_send![request, setHTTPBody: &*body_of(plain)];
    }
}

pub(super) fn http_response(
    url: Option<&NSURL>,
    status: i64,
    headers: &HashMap<String, String>,
) -> Retained<AnyObject> {
    let version = ns_string("HTTP/1.1");
    let status = isize::try_from(status).unwrap_or(0);
    let url = as_pointer(url.map(AsRef::<AnyObject>::as_ref));

    unsafe {
        msg_send![
            msg_send![class!(NSHTTPURLResponse), alloc],
            initWithURL: url,
            statusCode: status,
            HTTPVersion: &*version,
            headerFields: &*dictionary(headers)
        ]
    }
}

pub(super) fn response_of(
    url: Option<&NSURL>,
    plain: &Value,
    length: usize,
) -> Retained<AnyObject> {
    let mut headers = headers_of(plain);
    headers.remove("content-encoding");
    headers.insert("Content-Length".into(), length.to_string());

    http_response(url, plain["status"].as_i64().unwrap_or(OK), &headers)
}

pub(super) fn is_http_response(response: &AnyObject) -> bool {
    let kind: Bool = unsafe { msg_send![response, isKindOfClass: class!(NSHTTPURLResponse)] };

    kind.as_bool()
}

pub(super) fn status_code(response: &AnyObject) -> i64 {
    let status: isize = unsafe { msg_send![response, statusCode] };

    i64::try_from(status).unwrap_or(0)
}

pub(super) fn plain_response(response: &AnyObject, body: &NSData) -> Value {
    json!({
        "status": status_code(response),
        "headers": header_pairs(&header_fields(response, sel!(allHeaderFields))),
        "body_base64": base64(Some(body)),
    })
}
