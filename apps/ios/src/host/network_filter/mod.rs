use core::ffi::c_void;
use std::collections::VecDeque;
use std::sync::{Mutex, Once, OnceLock};

use astral_core::network::gateway_zstd::GatewayTranscoder;
use block2::DynBlock;
use objc2::rc::Weak;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{ClassType, class, msg_send, sel};
use objc2_foundation::NSString;

use crate::runtime::shared::Shared;
use crate::runtime::swizzle;

pub use discord_requests::astral_send_discord_request;

pub use gateway_control::{
    astral_dispatch_local_gateway_event, astral_inject_gateway_message,
    astral_restart_gateway_session, astral_send_gateway_frame,
};

use gateway_sockets::{
    receive, send, web_socket_with_request, web_socket_with_url, web_socket_with_url_protocols,
};

use sessions::{session_with_configuration, session_with_configuration_delegate};
use url_protocol::NetworkFilter;

mod discord_requests;
mod gateway_control;
mod gateway_frames;
mod gateway_sockets;
mod plain_messages;
mod pretend;
mod request_fields;
mod sessions;
mod streaming;
mod url_protocol;
mod voice_frames;

const HANDLED_KEY: &str = "app.astral.network-filter";
const MAX_MESSAGE_BODY: usize = 1 << 20;
const STREAM_CHUNK: usize = 16_384;
const NO_CONTENT: i64 = 204;
const OK: i64 = 200;
const PARTIAL_CONTENT: i64 = 206;
const API_PREFIX: &str = "/api/v";
const DISCORD_HOST: &str = "discord.com";
const GATEWAY_HOST: &str = "gateway";

const DROPPED_TEMPLATE_HEADERS: [&str; 9] = [
    "content-length",
    "content-type",
    "content-encoding",
    "x-context-properties",
    "x-audit-log-reason",
    "if-none-match",
    "if-modified-since",
    "range",
    "idempotency-key",
];

const INVALID_SESSION: &str = "{\"op\":9,\"d\":false}";
const NEW_SESSION_LOG: &str = "network filter: asked Discord for a new gateway session";
const DATA_MESSAGE: isize = 0;
const STRING_MESSAGE: isize = 1;
const ZSTD_STREAM_QUERY: &str = "compress=zstd-stream";
const GOING_AWAY: isize = 1001;
const CACHE_NOT_ALLOWED: usize = 2;
const MAPPED_IF_SAFE: usize = 1;
const UNKNOWN_ERROR: isize = -1;
const FILE_DOES_NOT_EXIST: isize = -1100;
const NOT_FOUND: usize = isize::MAX as usize;
const RETAIN_NONATOMIC: usize = 1;

type SessionWithConfigurationDelegate = unsafe extern "C-unwind" fn(
    *mut AnyObject,
    Sel,
    *mut AnyObject,
    *mut AnyObject,
    *mut AnyObject,
) -> *mut AnyObject;

type SessionWithConfiguration =
    unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> *mut AnyObject;

type WebSocketWithUrl =
    unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> *mut AnyObject;

type WebSocketWithUrlProtocols = unsafe extern "C-unwind" fn(
    *mut AnyObject,
    Sel,
    *mut AnyObject,
    *mut AnyObject,
) -> *mut AnyObject;

type MessageHandler = DynBlock<dyn Fn(*mut AnyObject, *mut AnyObject)>;
type SendHandler = DynBlock<dyn Fn(*mut AnyObject)>;
type Receive = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, Option<&MessageHandler>);
type Send = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, Option<&SendHandler>);

unsafe extern "C" {
    static NSURLErrorDomain: &'static NSString;
    fn objc_setAssociatedObject(
        object: *mut AnyObject,
        key: *const c_void,
        value: *mut AnyObject,
        policy: usize,
    );
    fn objc_getAssociatedObject(object: *const AnyObject, key: *const c_void) -> *mut AnyObject;
}

static FORWARDED_KEY: u8 = 0;

static ORIGINAL_SESSION_WITH_CONFIGURATION_DELEGATE: OnceLock<SessionWithConfigurationDelegate> =
    OnceLock::new();

static ORIGINAL_SESSION_WITH_CONFIGURATION: OnceLock<SessionWithConfiguration> = OnceLock::new();
static ORIGINAL_WEB_SOCKET_WITH_URL: OnceLock<WebSocketWithUrl> = OnceLock::new();

static ORIGINAL_WEB_SOCKET_WITH_URL_PROTOCOLS: OnceLock<WebSocketWithUrlProtocols> =
    OnceLock::new();

static ORIGINAL_WEB_SOCKET_WITH_REQUEST: OnceLock<WebSocketWithUrl> = OnceLock::new();
static ORIGINAL_RECEIVE: OnceLock<Receive> = OnceLock::new();
static ORIGINAL_SEND: OnceLock<Send> = OnceLock::new();
static DISCORD_TEMPLATE: Mutex<Option<Shared<AnyObject>>> = Mutex::new(None);

static GATEWAY: Mutex<Gateway> = Mutex::new(Gateway {
    task: None,
    readable: false,
    unwanted: false,
    transcoder: None,
    injected: VecDeque::new(),
});

struct Gateway {
    task: Option<Weak<AnyObject>>,
    readable: bool,
    /// Opened compressed because nothing read it at the time.
    unwanted: bool,
    transcoder: Option<GatewayTranscoder>,
    injected: VecDeque<String>,
}

unsafe impl core::marker::Send for Gateway {}

fn gateway<T>(work: impl FnOnce(&mut Gateway) -> T) -> Option<T> {
    GATEWAY.lock().ok().map(|mut gateway| work(&mut gateway))
}

fn hook<F: Copy>(
    class: Option<&AnyClass>,
    selector: Sel,
    replacement: Imp,
    slot: &OnceLock<F>,
    cast: fn(Imp) -> F,
) {
    let Some(class) = class else {
        return;
    };

    if let Some(original) = unsafe { swizzle::install(class, selector, replacement) } {
        let _ = slot.set(cast(original));
    }
}

macro_rules! imp {
    ($function:expr, $kind:ty) => {
        unsafe { core::mem::transmute::<$kind, Imp>($function) }
    };
}

macro_rules! original {
    ($kind:ty) => {
        |original: Imp| unsafe { core::mem::transmute::<Imp, $kind>(original) }
    };
}

pub fn install() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let _: Bool =
            unsafe { msg_send![class!(NSURLProtocol), registerClass: NetworkFilter::class()] };

        let session_meta = Some(class!(NSURLSession).metaclass());
        hook(
            session_meta,
            sel!(sessionWithConfiguration:delegate:delegateQueue:),
            imp!(
                session_with_configuration_delegate,
                SessionWithConfigurationDelegate
            ),
            &ORIGINAL_SESSION_WITH_CONFIGURATION_DELEGATE,
            original!(SessionWithConfigurationDelegate),
        );
        hook(
            session_meta,
            sel!(sessionWithConfiguration:),
            imp!(session_with_configuration, SessionWithConfiguration),
            &ORIGINAL_SESSION_WITH_CONFIGURATION,
            original!(SessionWithConfiguration),
        );
        let session = AnyClass::get(c"__NSURLSessionLocal").or(Some(class!(NSURLSession)));
        hook(
            session,
            sel!(webSocketTaskWithURL:),
            imp!(web_socket_with_url, WebSocketWithUrl),
            &ORIGINAL_WEB_SOCKET_WITH_URL,
            original!(WebSocketWithUrl),
        );
        hook(
            session,
            sel!(webSocketTaskWithURL:protocols:),
            imp!(web_socket_with_url_protocols, WebSocketWithUrlProtocols),
            &ORIGINAL_WEB_SOCKET_WITH_URL_PROTOCOLS,
            original!(WebSocketWithUrlProtocols),
        );
        hook(
            session,
            sel!(webSocketTaskWithRequest:),
            imp!(web_socket_with_request, WebSocketWithUrl),
            &ORIGINAL_WEB_SOCKET_WITH_REQUEST,
            original!(WebSocketWithUrl),
        );
        let web_socket = AnyClass::get(c"__NSURLSessionWebSocketTask")
            .or_else(|| AnyClass::get(c"NSURLSessionWebSocketTask"));
        hook(
            web_socket,
            sel!(receiveMessageWithCompletionHandler:),
            imp!(receive, Receive),
            &ORIGINAL_RECEIVE,
            original!(Receive),
        );
        hook(
            web_socket,
            sel!(sendMessage:completionHandler:),
            imp!(send, Send),
            &ORIGINAL_SEND,
            original!(Send),
        );
    });
}
