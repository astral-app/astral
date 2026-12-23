use core::ffi::c_void;
use std::collections::HashMap;

use astral_core::app::{self, exchange};
use block2::RcBlock;
use dispatch2::DispatchQoS;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{Message, class, define_class, msg_send, sel};
use objc2_foundation::{NSData, NSNumber, NSRange, NSURL, NSURLProtocol};
use serde_json::Value;

use crate::runtime::shared::Sendable;

use super::discord_requests::{TaskCompletion, global, remember_discord_template, start_task};

use super::plain_messages::{
    apply_plain_request, body_of, http_response, is_http_response, materialize_body, plain_request,
    plain_response, plan, response_of,
};

use super::request_fields::{as_pointer, header, ns_string, retained, url_of};

use super::{
    CACHE_NOT_ALLOWED, FILE_DOES_NOT_EXIST, FORWARDED_KEY, HANDLED_KEY, MAPPED_IF_SAFE, NO_CONTENT,
    NOT_FOUND, NSURLErrorDomain, OK, PARTIAL_CONTENT, RETAIN_NONATOMIC, UNKNOWN_ERROR,
    objc_getAssociatedObject, objc_setAssociatedObject,
};

fn is_picked_video(url: Option<&NSURL>) -> bool {
    crate::interface::picked_media::astral_is_picked_video_url(url).as_bool()
}

fn url_error(code: isize) -> Retained<AnyObject> {
    let nothing: *mut AnyObject = core::ptr::null_mut();

    unsafe {
        msg_send![class!(NSError), errorWithDomain: NSURLErrorDomain, code: code, userInfo: nothing]
    }
}

fn forwarded_key() -> *const c_void {
    core::ptr::from_ref(&FORWARDED_KEY).cast()
}

define_class!(
    #[unsafe(super(NSURLProtocol))]
    #[name = "AstralNetworkFilter"]
    pub(super) struct NetworkFilter;

    impl NetworkFilter {
        #[unsafe(method(canInitWithRequest:))]
        fn can_init_with_request(request: &AnyObject) -> Bool {
            Bool::new(can_handle(request))
        }

        #[unsafe(method(canInitWithTask:))]
        fn can_init_with_task(task: &AnyObject) -> Bool {
            let web_socket = AnyClass::get(c"NSURLSessionWebSocketTask").is_some_and(|class| {
                let kind: Bool = unsafe { msg_send![task, isKindOfClass: class] };
                kind.as_bool()
            });
            if web_socket {
                return Bool::NO;
            }
            let request: Option<Retained<AnyObject>> = unsafe { msg_send![task, currentRequest] };
            Bool::new(request.is_some_and(|request| can_handle(&request)))
        }

        #[unsafe(method_id(canonicalRequestForRequest:))]
        fn canonical_request(request: &AnyObject) -> Retained<AnyObject> {
            request.retain()
        }

        #[unsafe(method(startLoading))]
        fn start_loading(&self) {
            self.start();
        }

        #[unsafe(method(stopLoading))]
        fn stop_loading(&self) {
            if let Some(task) = self.forwarded() {
                let _: () = unsafe { msg_send![&*task, cancel] };
            }
            self.set_forwarded(None);
        }

        #[unsafe(method(deliverPickedFile:))]
        fn deliver_picked_file(&self, file: Option<&NSURL>) {
            self.deliver_file(file);
        }
    }
);

fn can_handle(request: &AnyObject) -> bool {
    let handled: Option<Retained<AnyObject>> = unsafe {
        msg_send![class!(NSURLProtocol), propertyForKey: &*ns_string(HANDLED_KEY), inRequest: request]
    };

    if handled.is_some() {
        return false;
    }

    remember_discord_template(request);

    let Some(url) = url_of(request) else {
        return false;
    };

    is_picked_video(Some(&url)) || plan(request, true).handles()
}

impl NetworkFilter {
    fn request(&self) -> Retained<AnyObject> {
        unsafe { msg_send![self, request] }
    }

    fn client(&self) -> Option<Retained<AnyObject>> {
        unsafe { msg_send![self, client] }
    }

    fn forwarded(&self) -> Option<Retained<AnyObject>> {
        retained(unsafe {
            objc_getAssociatedObject(core::ptr::from_ref(self).cast(), forwarded_key())
        })
    }

    fn set_forwarded(&self, task: Option<&AnyObject>) {
        unsafe {
            objc_setAssociatedObject(
                core::ptr::from_ref(self).cast_mut().cast(),
                forwarded_key(),
                as_pointer(task),
                RETAIN_NONATOMIC,
            );
        };
    }

    fn deliver(&self, response: &AnyObject, body: &NSData) {
        let Some(client) = self.client() else {
            return;
        };

        unsafe {
            let _: () = msg_send![&*client, URLProtocol: self, didReceiveResponse: response, cacheStoragePolicy: CACHE_NOT_ALLOWED];
            let _: () = msg_send![&*client, URLProtocol: self, didLoadData: body];
            let _: () = msg_send![&*client, URLProtocolDidFinishLoading: self];
        }
    }

    fn fail(&self, error: &AnyObject) {
        if let Some(client) = self.client() {
            let _: () = unsafe { msg_send![&*client, URLProtocol: self, didFailWithError: error] };
        }
    }

    fn finish_empty(&self) {
        let url = url_of(&self.request());
        let headers = HashMap::from([("Content-Length".to_owned(), "0".to_owned())]);
        self.deliver(
            &http_response(url.as_deref(), NO_CONTENT, &headers),
            &NSData::new(),
        );
    }

    fn deliver_local_response(&self, plain: &Value) {
        let body = body_of(plain);
        let url = url_of(&self.request());
        self.deliver(&response_of(url.as_deref(), plain, body.length()), &body);
    }

    fn start(&self) {
        let request = self.request();
        let url = url_of(&request);

        if is_picked_video(url.as_deref()) {
            let thread: Retained<AnyObject> = unsafe { msg_send![class!(NSThread), currentThread] };
            let job = Sendable((self.retain(), thread, url));
            global(DispatchQoS::UserInitiated, move || {
                let (this, thread, url) = job.into_inner();
                let file = url.and_then(|url| unsafe {
                    Retained::retain_autoreleased(
                        crate::interface::picked_media::astral_picked_video_file(&url),
                    )
                });
                let file = as_pointer(file.as_deref().map(AsRef::<AnyObject>::as_ref));

                let _: () = unsafe {
                    msg_send![&*this, performSelector: sel!(deliverPickedFile:), onThread: &*thread, withObject: file, waitUntilDone: false]
                };
            });
            return;
        }

        if plan(&request, false).block {
            app::note_blocked_request();
            self.finish_empty();
            return;
        }

        let job = Sendable(self.retain());
        global(DispatchQoS::UserInitiated, move || {
            job.into_inner().forward()
        });
    }

    fn forward(&self) {
        let request: Retained<AnyObject> = unsafe { msg_send![&*self.request(), mutableCopy] };
        materialize_body(&request);
        let decision = exchange::begin(&plain_request(&request).to_string(), exchange::EVERY_STAGE);

        if decision["block"].as_bool().unwrap_or(false) {
            self.finish_empty();
            return;
        }

        if decision["respond"].is_object() {
            self.deliver_local_response(&decision["respond"]);
            return;
        }

        if decision["request"].is_object() {
            apply_plain_request(&request, &decision["request"]);
        }

        let exchange_id = decision["exchange"].as_u64().unwrap_or(0);
        let handled = NSNumber::new_bool(true);

        let _: () = unsafe {
            msg_send![class!(NSURLProtocol), setProperty: &*handled, forKey: &*ns_string(HANDLED_KEY), inRequest: &*request]
        };

        let weak = Weak::from_retained(&self.retain());
        let completion: TaskCompletion = RcBlock::new(
            move |data: *mut NSData, response: *mut AnyObject, error: *mut AnyObject| {
                let this = weak.load();
                let response = retained(response);
                let error = retained(error);

                let (Some(this), Some(response), None) =
                    (this.as_deref(), response.as_deref(), error.as_deref())
                else {
                    if exchange_id != 0 {
                        exchange::abandon(exchange_id);
                    }

                    if let Some(this) = this.as_deref() {
                        this.fail(&error.unwrap_or_else(|| url_error(UNKNOWN_ERROR)));
                    }

                    return;
                };

                let data = unsafe { Retained::retain(data) };
                let body = data.unwrap_or_else(NSData::new);
                let http = is_http_response(response);

                if exchange_id != 0 && http {
                    let changed =
                        exchange::finish(exchange_id, &plain_response(response, &body).to_string());

                    if let Some(changed) = changed.filter(Value::is_object) {
                        let body = body_of(&changed);
                        let url = url_of(response);
                        this.deliver(&response_of(url.as_deref(), &changed, body.length()), &body);
                        return;
                    }
                } else if exchange_id != 0 {
                    exchange::abandon(exchange_id);
                }

                this.deliver(response, &body);
            },
        );
        let task = start_task(&request, &completion);
        self.set_forwarded(Some(&task));
    }

    fn deliver_file(&self, file: Option<&NSURL>) {
        let nothing: *mut AnyObject = core::ptr::null_mut();
        let data: Option<Retained<NSData>> = file.and_then(|file| unsafe {
            msg_send![class!(NSData), dataWithContentsOfURL: file, options: MAPPED_IF_SAFE, error: nothing]
        });

        let Some(data) = data else {
            self.fail(&url_error(FILE_DOES_NOT_EXIST));
            return;
        };

        let length = data.length();
        let range_header = header(&self.request(), "Range").map(|range| ns_string(&range));
        let mut range =
            crate::interface::picked_media::astral_byte_range(range_header.as_deref(), length);
        let partial = range.location != NOT_FOUND;

        if !partial {
            range = NSRange::new(0, length);
        }

        let mut headers = HashMap::from([
            ("Content-Type".to_owned(), "video/mp4".to_owned()),
            ("Accept-Ranges".to_owned(), "bytes".to_owned()),
            ("Content-Length".to_owned(), range.length.to_string()),
        ]);

        if partial {
            headers.insert(
                "Content-Range".into(),
                format!(
                    "bytes {}-{}/{length}",
                    range.location,
                    range.location + range.length - 1
                ),
            );
        }

        let url = url_of(&self.request());
        let status = if partial { PARTIAL_CONTENT } else { OK };
        let slice: Retained<NSData> = unsafe { msg_send![&*data, subdataWithRange: range] };
        self.deliver(&http_response(url.as_deref(), status, &headers), &slice);
    }
}
