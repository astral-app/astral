use astral_core::app::{self, network};
use astral_core::network::gateway_url;
use astral_core::network::gateway_zstd::GatewayTranscoder;
use block2::RcBlock;
use dispatch2::DispatchQoS;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, Sel};
use objc2::{msg_send, sel};
use objc2_foundation::NSURL;

use crate::runtime::shared::Sendable;

use super::discord_requests::global;
use super::gateway_control::reopen_unread_gateway;
use super::pretend;

use super::gateway_frames::{
    gateway_message, invalidate_resumed_session, is_gateway_task, next_injected, text_message,
    transcoded, transcoding, web_socket_message, with_staff_ready,
};

use super::request_fields::{absolute_string, host_of, ns_string, retained, string_of, url_of};
use super::sessions::pointer_of;
use super::voice_frames::{is_voice_host, is_voice_task, remember_voice_task};

use super::{
    GATEWAY_HOST, MessageHandler, ORIGINAL_RECEIVE, ORIGINAL_SEND,
    ORIGINAL_WEB_SOCKET_WITH_REQUEST, ORIGINAL_WEB_SOCKET_WITH_URL,
    ORIGINAL_WEB_SOCKET_WITH_URL_PROTOCOLS, SendHandler, ZSTD_STREAM_QUERY, gateway,
};

pub(super) unsafe extern "C-unwind" fn receive(
    this: *mut AnyObject,
    selector: Sel,
    handler: Option<&MessageHandler>,
) {
    let Some(original) = ORIGINAL_RECEIVE.get().copied() else {
        return;
    };

    let Some(handler) = handler else {
        unsafe { original(this, selector, None) };
        return;
    };

    if let Some(injected) = is_gateway_task(this).then(next_injected).flatten() {
        let processed = app::process_gateway_message(&injected).unwrap_or(injected);
        let job = Sendable((handler.copy(), gateway_message(&processed)));
        global(DispatchQoS::UserInitiated, move || {
            let (handler, message) = job.into_inner();
            handler.call((Retained::as_ptr(&message).cast_mut(), core::ptr::null_mut()));
        });
        return;
    }

    let handler = handler.copy();
    let task = retained(this);
    let forward = RcBlock::new(move |message: *mut AnyObject, error: *mut AnyObject| {
        let message = retained(message);

        let forwarded = if is_voice_task(pointer_of(task.as_ref())) {
            message
                .as_deref()
                .and_then(text_message)
                .and_then(|text| app::process_voice_gateway_message(&text))
                .map(|text| web_socket_message(&text))
                .or(message)
        } else if transcoding() && is_gateway_task(pointer_of(task.as_ref())) {
            message
                .as_deref()
                .and_then(|frame| transcoded(task.as_deref(), frame))
                .or(message)
        } else {
            let rewritten = message
                .as_deref()
                .and_then(text_message)
                .and_then(|text| app::process_gateway_message(&text))
                .map(|text| web_socket_message(&text));
            with_staff_ready(rewritten.or(message))
        };

        handler.call((pointer_of(forwarded.as_ref()), error));

        if error.is_null() {
            invalidate_resumed_session(pointer_of(task.as_ref()));
        }
    });
    unsafe { original(this, selector, Some(&forward)) };
}

pub(super) unsafe extern "C-unwind" fn send(
    this: *mut AnyObject,
    selector: Sel,
    message: *mut AnyObject,
    handler: Option<&SendHandler>,
) {
    let Some(original) = ORIGINAL_SEND.get().copied() else {
        return;
    };

    let voice = is_voice_task(this);

    if !voice && is_gateway_task(this) {
        reopen_unread_gateway();
    }

    let text = retained(message)
        .filter(|_| voice || is_gateway_task(this))
        .and_then(|message| text_message(&message));

    let Some(text) = text else {
        unsafe { original(this, selector, message, handler) };
        return;
    };

    let processed = if voice {
        app::process_outgoing_voice_gateway(&text)
    } else {
        app::process_outgoing_gateway(&text)
    };

    match processed {
        Some(outgoing) if outgoing.is_empty() => {
            if let Some(handler) = handler {
                handler.call((core::ptr::null_mut(),));
            }
        }
        Some(outgoing) => {
            let forwarded = web_socket_message(&outgoing);

            unsafe {
                original(
                    this,
                    selector,
                    Retained::as_ptr(&forwarded).cast_mut(),
                    handler,
                )
            };
        }
        None => unsafe { original(this, selector, message, handler) },
    }
}

fn query_of(url: &AnyObject) -> String {
    string_of(url, sel!(query)).unwrap_or_default()
}

fn without_gateway_compression(url: &NSURL) -> Option<Retained<NSURL>> {
    if !network::wants_uncompressed_gateway()
        || !host_of(url).starts_with(GATEWAY_HOST)
        || query_of(url).contains(ZSTD_STREAM_QUERY)
    {
        return None;
    }

    let address = absolute_string(Some(url));
    let changed = gateway_url::without_compression(&address)?;
    app::developer_log(&format!("network filter: gateway {address} -> {changed}"));

    NSURL::URLWithString(&ns_string(&changed))
}

fn redirected(url: &NSURL) -> Option<Retained<NSURL>> {
    let changed = without_gateway_compression(url);

    pretend::live(changed.as_deref().unwrap_or(url)).or(changed)
}

fn remember_gateway(task: *mut AnyObject, requested: &NSURL, opened: &NSURL) -> *mut AnyObject {
    let Some(retained_task) = retained(task) else {
        return task;
    };

    let host = host_of(requested);

    if is_voice_host(&host) {
        remember_voice_task(&retained_task);
        return task;
    }

    if !host.starts_with(GATEWAY_HOST) {
        return task;
    }

    let query = query_of(opened);
    let wanted = network::wants_uncompressed_gateway();
    let transcoder = (wanted && query.contains(ZSTD_STREAM_QUERY))
        .then(GatewayTranscoder::new)
        .and_then(Result::ok);
    let readable = !query.contains("compress=") || transcoder.is_some();
    gateway(|gateway| {
        gateway.task = Some(Weak::from_retained(&retained_task));
        gateway.readable = readable;
        gateway.unwanted = !readable && !wanted;
        gateway.transcoder = transcoder;
    });

    task
}

pub(super) unsafe extern "C-unwind" fn web_socket_with_url(
    this: *mut AnyObject,
    selector: Sel,
    url: *mut AnyObject,
) -> *mut AnyObject {
    let Some(original) = ORIGINAL_WEB_SOCKET_WITH_URL.get() else {
        return core::ptr::null_mut();
    };

    let Some(requested) = (unsafe { Retained::retain(url.cast::<NSURL>()) }) else {
        return unsafe { original(this, selector, url) };
    };

    let opened = redirected(&requested).unwrap_or_else(|| requested.clone());
    let task = unsafe { original(this, selector, Retained::as_ptr(&opened).cast_mut().cast()) };

    remember_gateway(task, &requested, &opened)
}

pub(super) unsafe extern "C-unwind" fn web_socket_with_url_protocols(
    this: *mut AnyObject,
    selector: Sel,
    url: *mut AnyObject,
    protocols: *mut AnyObject,
) -> *mut AnyObject {
    let Some(original) = ORIGINAL_WEB_SOCKET_WITH_URL_PROTOCOLS.get() else {
        return core::ptr::null_mut();
    };

    let Some(requested) = (unsafe { Retained::retain(url.cast::<NSURL>()) }) else {
        return unsafe { original(this, selector, url, protocols) };
    };

    let opened = redirected(&requested).unwrap_or_else(|| requested.clone());

    let task = unsafe {
        original(
            this,
            selector,
            Retained::as_ptr(&opened).cast_mut().cast(),
            protocols,
        )
    };

    remember_gateway(task, &requested, &opened)
}

pub(super) unsafe extern "C-unwind" fn web_socket_with_request(
    this: *mut AnyObject,
    selector: Sel,
    request: *mut AnyObject,
) -> *mut AnyObject {
    let Some(original) = ORIGINAL_WEB_SOCKET_WITH_REQUEST.get() else {
        return core::ptr::null_mut();
    };

    let Some(requested) = retained(request).and_then(|request| url_of(&request)) else {
        return unsafe { original(this, selector, request) };
    };

    let Some(opened) = redirected(&requested) else {
        let task = unsafe { original(this, selector, request) };
        return remember_gateway(task, &requested, &requested);
    };

    let changed: Retained<AnyObject> = unsafe { msg_send![request, mutableCopy] };
    let _: () = unsafe { msg_send![&*changed, setURL: &*opened] };
    let task = unsafe { original(this, selector, Retained::as_ptr(&changed).cast_mut()) };

    remember_gateway(task, &requested, &opened)
}
