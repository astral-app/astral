use std::sync::OnceLock;

use astral_core::app;
use astral_core::lua::enums::Failure;
use block2::RcBlock;
use dispatch2::{DispatchQoS, DispatchQueue, GlobalQueueIdentifier};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{Message, class, msg_send, sel};
use objc2_foundation::{NSData, NSString, NSURL};
use serde_json::{Map, Value, json};

use crate::runtime::shared::Shared;

use super::sessions::discord_cache;

use super::plain_messages::{is_http_response, status_code};

use super::request_fields::{
    absolute_string, header, header_fields, host_of, ns_string, retained, string_of, url_of,
};

use super::{API_PREFIX, DISCORD_HOST, DISCORD_TEMPLATE, DROPPED_TEMPLATE_HEADERS};

const TIMED_OUT: isize = -1001;
const HOST_NOT_FOUND: isize = -1003;
const HOST_UNREACHABLE: isize = -1004;
const CONNECTION_LOST: isize = -1005;
const DNS_FAILED: isize = -1006;
const NOT_CONNECTED: isize = -1009;

fn api_base(url: &NSURL) -> Option<String> {
    let host = host_of(url);
    let path = string_of(url, sel!(path)).unwrap_or_default();

    if host.to_lowercase() != DISCORD_HOST || !path.starts_with(API_PREFIX) {
        return None;
    }

    let prefix = path[API_PREFIX.len()..]
        .find('/')
        .map_or(path.as_str(), |slash| &path[..API_PREFIX.len() + slash]);

    Some(format!("https://{host}{prefix}"))
}

pub(super) fn remember_discord_template(request: &AnyObject) {
    let is_api = url_of(request).is_some_and(|url| api_base(&url).is_some());

    if !is_api || header(request, "Authorization").is_none_or(|token| token.is_empty()) {
        return;
    }

    let copy: Retained<AnyObject> = unsafe { msg_send![request, copy] };

    if let Ok(mut template) = DISCORD_TEMPLATE.lock() {
        *template = Some(Shared(copy));
    }
}

fn discord_template() -> Option<Retained<AnyObject>> {
    DISCORD_TEMPLATE
        .lock()
        .ok()?
        .as_ref()
        .map(|template| template.get().retain())
}

fn complete_discord_request(identifier: u64, result: &Value) {
    app::complete_network_request(identifier, &result.to_string());
}

fn failure_of(code: isize) -> Option<&'static str> {
    match code {
        NOT_CONNECTED | CONNECTION_LOST | HOST_NOT_FOUND | HOST_UNREACHABLE | DNS_FAILED => {
            Some(Failure::Offline.value())
        }
        TIMED_OUT => Some(Failure::Timeout.value()),
        _ => None,
    }
}

fn discord_result(
    data: Option<&NSData>,
    response: Option<&AnyObject>,
    error: Option<&AnyObject>,
) -> Value {
    let http = response.filter(|response| is_http_response(response));
    let status = http.map_or(0, status_code);
    let headers: Map<String, Value> = http
        .map(|http| header_fields(http, sel!(allHeaderFields)))
        .unwrap_or_default();
    let body = data
        .map(|data| String::from_utf8_lossy(&data.to_vec()).into_owned())
        .unwrap_or_default();
    let mut result = json!({
        "status": status,
        "ok": error.is_none() && (200..300).contains(&status),
        "url": absolute_string(http.and_then(url_of).as_deref()),
        "headers": headers,
        "body": body,
    });

    if let Some(error) = error {
        let code: isize = unsafe { msg_send![error, code] };
        result["error"] = json!("request failed");

        if let Some(failure) = failure_of(code) {
            result["failure"] = json!(failure);
        }
    }

    result
}

pub(super) fn global(quality: DispatchQoS, work: impl FnOnce() + core::marker::Send + 'static) {
    DispatchQueue::global_queue(GlobalQueueIdentifier::QualityOfService(quality)).exec_async(work);
}

/// A configuration that skips astral's filter and keeps downloads where Discord's own sessions keep them.
pub(super) fn forwarding_configuration() -> Retained<AnyObject> {
    let configuration: Retained<AnyObject> = unsafe {
        msg_send![
            class!(NSURLSessionConfiguration),
            defaultSessionConfiguration
        ]
    };

    let empty: Retained<AnyObject> = unsafe { msg_send![class!(NSArray), array] };
    let _: () = unsafe { msg_send![&*configuration, setProtocolClasses: &*empty] };

    if let Some(cache) = discord_cache() {
        let _: () = unsafe { msg_send![&*configuration, setURLCache: &*cache] };
    }

    configuration
}

fn forwarding_session() -> &'static AnyObject {
    static SESSION: OnceLock<Shared<AnyObject>> = OnceLock::new();

    SESSION
        .get_or_init(|| {
            Shared(unsafe {
                msg_send![class!(NSURLSession), sessionWithConfiguration: &*forwarding_configuration()]
            })
        })
        .get()
}

pub(super) type TaskCompletion = RcBlock<dyn Fn(*mut NSData, *mut AnyObject, *mut AnyObject)>;

pub(super) fn start_task(request: &AnyObject, completion: &TaskCompletion) -> Retained<AnyObject> {
    let task: Retained<AnyObject> = unsafe {
        msg_send![forwarding_session(), dataTaskWithRequest: request, completionHandler: &**completion]
    };

    let _: () = unsafe { msg_send![&*task, resume] };

    task
}

fn send_discord_request(identifier: u64, method: &str, path: &str, body: &str) {
    let template = discord_template();
    let url = template
        .as_deref()
        .and_then(url_of)
        .and_then(|url| api_base(&url))
        .and_then(|base| NSURL::URLWithString(&ns_string(&format!("{base}{path}"))));

    let (Some(template), Some(url)) = (template, url) else {
        if app::discord::send_direct(identifier, method, path, body) {
            return;
        }

        global(DispatchQoS::Default, move || {
            complete_discord_request(
                identifier,
                &json!({ "status": 0, "ok": false, "body": "", "error": "Discord has not called its API yet" }),
            );
        });
        return;
    };

    let cache_policy: usize = unsafe { msg_send![&*template, cachePolicy] };
    let timeout: f64 = unsafe { msg_send![&*template, timeoutInterval] };

    let request: Retained<AnyObject> = unsafe {
        msg_send![class!(NSMutableURLRequest), requestWithURL: &*url, cachePolicy: cache_policy, timeoutInterval: timeout]
    };

    for (name, value) in header_fields(&template, sel!(allHTTPHeaderFields)) {
        let Some(value) = value
            .as_str()
            .filter(|_| !DROPPED_TEMPLATE_HEADERS.contains(&name.to_lowercase().as_str()))
        else {
            continue;
        };

        let _: () = unsafe {
            msg_send![&*request, setValue: &*ns_string(value), forHTTPHeaderField: &*ns_string(&name)]
        };
    }

    let _: () = unsafe { msg_send![&*request, setHTTPMethod: &*ns_string(method)] };

    if !body.is_empty() {
        let data = NSData::with_bytes(body.as_bytes());
        let _: () = unsafe { msg_send![&*request, setHTTPBody: &*data] };

        let _: () = unsafe {
            msg_send![&*request, setValue: &*ns_string("application/json"), forHTTPHeaderField: &*ns_string("Content-Type")]
        };
    }

    let completion: TaskCompletion = RcBlock::new(
        move |data: *mut NSData, response: *mut AnyObject, error: *mut AnyObject| {
            let data = unsafe { Retained::retain(data) };
            let response = retained(response);
            let error = retained(error);
            complete_discord_request(
                identifier,
                &discord_result(data.as_deref(), response.as_deref(), error.as_deref()),
            );
        },
    );
    start_task(&request, &completion);
}

pub fn astral_send_discord_request(
    identifier: u64,
    method: &NSString,
    path: &NSString,
    body: &NSString,
) {
    send_discord_request(
        identifier,
        &method.to_string(),
        &path.to_string(),
        &body.to_string(),
    );
}
