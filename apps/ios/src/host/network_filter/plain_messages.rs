use std::collections::HashMap;

use astral_core::app::network;
use astral_core::lua::host::http::{HttpRequest, HttpResponse};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSData, NSURL};
use serde_json::{Map, Value};

use super::request_fields::{
    absolute_string, as_pointer, body_of_request, body_stream, header_fields, host_of, http_method,
    is_json_body, ns_string, path_of, url_as_read, url_of,
};

use super::STREAM_CHUNK;

pub(super) fn wants(request: &AnyObject, url: &NSURL) -> bool {
    let method = http_method(request);
    let absolute = absolute_string(Some(url));
    let host = host_of(url);
    let path = path_of(url);

    let probe = network::Probe {
        method: &method,
        url: &absolute,
        host: &host,
        path: &path,
        json_body: is_json_body(request),
    };

    network::note(&probe);
    network::decide(&probe).handles()
}

fn streamed_body(stream: &AnyObject) -> Retained<NSData> {
    let mut body = Vec::new();
    let mut buffer = [0u8; STREAM_CHUNK];
    let _: () = unsafe { msg_send![stream, open] };

    loop {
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

fn header_pairs(fields: Map<String, Value>) -> Vec<(String, String)> {
    fields
        .into_iter()
        .map(|(name, value)| {
            let value = match value {
                Value::String(value) => value,
                other => other.to_string(),
            };

            (name.to_lowercase(), value)
        })
        .collect()
}

pub(super) fn plain_request(request: &AnyObject) -> HttpRequest {
    let url = url_of(request);

    HttpRequest {
        method: http_method(request),
        url: absolute_string(url.as_deref()),
        path: url.as_deref().map_or_else(|| "/".into(), path_of),
        headers: header_pairs(header_fields(request, sel!(allHTTPHeaderFields))),
        body: body_of_request(request)
            .map(|body| body.to_vec())
            .unwrap_or_default(),
        ..HttpRequest::default()
    }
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

pub(super) fn apply_plain_request(request: &AnyObject, plain: &HttpRequest) {
    if let Some(url) = url_as_read(&plain.url) {
        let _: () = unsafe { msg_send![request, setURL: &*url] };
    }

    let mut headers: HashMap<String, String> = plain.headers.iter().cloned().collect();
    headers.remove("content-length");
    let nothing: *mut AnyObject = core::ptr::null_mut();
    let body = NSData::with_bytes(&plain.body);

    unsafe {
        let _: () = msg_send![request, setHTTPMethod: &*ns_string(&plain.method)];
        let _: () = msg_send![request, setAllHTTPHeaderFields: &*dictionary(&headers)];
        let _: () = msg_send![request, setHTTPBodyStream: nothing];
        let _: () = msg_send![request, setHTTPBody: &*body];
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

pub(super) fn response_of(url: Option<&NSURL>, plain: &HttpResponse) -> Retained<AnyObject> {
    let mut headers: HashMap<String, String> = plain.headers.iter().cloned().collect();
    headers.remove("content-encoding");
    headers.insert("Content-Length".into(), plain.body.len().to_string());

    http_response(url, plain.status, &headers)
}

pub(super) fn is_http_response(response: &AnyObject) -> bool {
    let kind: Bool = unsafe { msg_send![response, isKindOfClass: class!(NSHTTPURLResponse)] };

    kind.as_bool()
}

pub(super) fn status_code(response: &AnyObject) -> i64 {
    let status: isize = unsafe { msg_send![response, statusCode] };

    i64::try_from(status).unwrap_or(0)
}

pub(super) fn plain_response(response: &AnyObject, body: &NSData) -> HttpResponse {
    HttpResponse {
        status: status_code(response),
        headers: header_pairs(header_fields(response, sel!(allHeaderFields))),
        body: body.to_vec(),
    }
}
