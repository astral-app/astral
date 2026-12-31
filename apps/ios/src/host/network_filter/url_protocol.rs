use core::ffi::c_void;
use std::collections::HashMap;

use astral_core::app::exchange::{self, Decision};
use astral_core::app::{self, network};
use astral_core::lua::host::http::HttpResponse;
use block2::RcBlock;
use dispatch2::DispatchQoS;
use objc2::rc::{Retained, Weak, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use objc2::{Message, class, define_class, msg_send, sel};
use objc2_foundation::{NSData, NSNumber, NSRange, NSString, NSURL, NSURLProtocol};

use crate::runtime::shared::Sendable;

use super::discord_requests::{TaskCompletion, global, remember_discord_template, start_task};

use super::plain_messages::{
    apply_plain_request, http_response, is_http_response, materialize_body, plain_request,
    plain_response, response_of, wants,
};

use super::pretend;
use super::streaming::{self, StreamPart};

use super::request_fields::{as_pointer, header, host_of, ns_string, path_of, retained, url_of};

use super::{
    CACHE_NOT_ALLOWED, FILE_DOES_NOT_EXIST, FORWARDED_KEY, HANDLED_KEY, MAPPED_IF_SAFE, NO_CONTENT,
    NOT_FOUND, NSURLErrorDomain, OK, PARTIAL_CONTENT, RETAIN_NONATOMIC, UNKNOWN_ERROR,
    objc_getAssociatedObject, objc_setAssociatedObject,
};

const PICKED_CHUNK: usize = 1 << 20;

fn is_picked_video(url: Option<&NSURL>) -> bool {
    crate::interface::picked_media::astral_is_picked_video_url(url).as_bool()
}

fn url_error(code: isize) -> Retained<AnyObject> {
    let nothing: *mut AnyObject = core::ptr::null_mut();

    unsafe {
        msg_send![class!(NSError), errorWithDomain: NSURLErrorDomain, code: code, userInfo: nothing]
    }
}

fn described(error: &AnyObject) -> String {
    let description: Retained<NSString> = unsafe { msg_send![error, localizedDescription] };

    description.to_string()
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

        #[unsafe(method(answerPickedFile:))]
        fn answer_picked_file(&self, response: &AnyObject) {
            if let (Some(client), Some(_)) = (self.client(), self.forwarded()) {
                let _: () = unsafe { msg_send![&*client, URLProtocol: self, didReceiveResponse: response, cacheStoragePolicy: CACHE_NOT_ALLOWED] };
            }
        }

        #[unsafe(method(continuePickedFile:))]
        fn continue_picked_file(&self, chunk: &NSData) {
            if let (Some(client), Some(_)) = (self.client(), self.forwarded()) {
                let _: () = unsafe { msg_send![&*client, URLProtocol: self, didLoadData: chunk] };
            }
        }

        #[unsafe(method(finishPickedFile:))]
        fn finish_picked_file(&self, _nothing: Option<&AnyObject>) {
            if let (Some(client), Some(_)) = (self.client(), self.forwarded()) {
                let _: () = unsafe { msg_send![&*client, URLProtocolDidFinishLoading: self] };
            }
        }

        #[unsafe(method(failPickedFile:))]
        fn fail_picked_file(&self, _nothing: Option<&AnyObject>) {
            if self.forwarded().is_some() {
                self.fail(&url_error(FILE_DOES_NOT_EXIST));
            }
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

    is_picked_video(Some(&url)) || wants(request, &url) || pretend::takes(&url)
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

    fn deliver_plain(&self, url: Option<&NSURL>, plain: &HttpResponse) {
        self.deliver(&response_of(url, plain), &NSData::with_bytes(&plain.body));
    }

    /// Hands a part of the answer to Discord while the rest is still on its way.
    pub(super) fn receive(&self, part: StreamPart) {
        let (Some(client), Some(_)) = (self.client(), self.forwarded()) else {
            return;
        };

        unsafe {
            match part {
                StreamPart::Response(response) => {
                    let _: () = msg_send![&*client, URLProtocol: self, didReceiveResponse: response, cacheStoragePolicy: CACHE_NOT_ALLOWED];
                }
                StreamPart::Data(data) => {
                    let _: () = msg_send![&*client, URLProtocol: self, didLoadData: data];
                }
                StreamPart::End(None) => {
                    let _: () = msg_send![&*client, URLProtocolDidFinishLoading: self];
                }
                StreamPart::End(Some(error)) => {
                    let _: () = msg_send![&*client, URLProtocol: self, didFailWithError: error];
                }
            }
        }
    }

    fn start(&self) {
        let request = self.request();
        let url = url_of(&request);

        if is_picked_video(url.as_deref()) {
            let thread: Retained<AnyObject> = unsafe { msg_send![class!(NSThread), currentThread] };
            let delivery: Retained<AnyObject> = unsafe { msg_send![class!(NSOperation), new] };
            self.set_forwarded(Some(&delivery));
            let job = Sendable((self.retain(), thread, url, delivery));
            global(DispatchQoS::UserInitiated, move || {
                let (this, thread, url, delivery) = job.into_inner();
                this.send_picked_file(&thread, url.as_deref(), &delivery);
            });
            return;
        }

        if url.is_some_and(|url| network::blocks(&host_of(&url), &path_of(&url))) {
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

        let asked = plain_request(&request);
        let paused = Sendable((self.retain(), request));

        exchange::begin_request_then(asked, exchange::EVERY_STAGE, move |decision| {
            autoreleasepool(|_| {
                let (this, request) = paused.into_inner();
                this.carry_out(&request, decision);
            });
        });
    }

    fn carry_out(&self, request: &AnyObject, decision: Decision) {
        let (changed, exchange) = match decision {
            Decision::Block => {
                self.finish_empty();
                return;
            }
            Decision::Respond(response) => {
                self.deliver_plain(url_of(&self.request()).as_deref(), &response);
                return;
            }
            Decision::Forward { request, exchange } => (request, exchange),
        };

        if let Some(changed) = changed {
            apply_plain_request(request, &changed);
        }

        pretend::redirect(request);
        let handled = NSNumber::new_bool(true);

        let _: () = unsafe {
            msg_send![class!(NSURLProtocol), setProperty: &*handled, forKey: &*ns_string(HANDLED_KEY), inRequest: request]
        };

        match exchange {
            Some(exchange) => self.exchange(request, exchange),
            None if pretend::is_on() => self.pretended(request),
            None => self.stream(request),
        }
    }

    fn stream(&self, request: &AnyObject) {
        let task = streaming::task(request, self);
        self.set_forwarded(Some(&task));
        let _: () = unsafe { msg_send![&*task, resume] };
    }

    /// Hands over an answer of the pretend Discord as if the host Discord meant had sent it.
    fn pretended(&self, request: &AnyObject) {
        let weak = Weak::from_retained(&self.retain());
        let completion: TaskCompletion = RcBlock::new(
            move |data: *mut NSData, response: *mut AnyObject, error: *mut AnyObject| {
                let Some(this) = weak.load() else {
                    return;
                };

                let Some(response) = retained(response) else {
                    this.fail(&retained(error).unwrap_or_else(|| url_error(UNKNOWN_ERROR)));
                    return;
                };

                let body = unsafe { Retained::retain(data) }.unwrap_or_else(NSData::new);
                let answer = plain_response(&response, &body);
                this.deliver_plain(url_of(&this.request()).as_deref(), &answer);
            },
        );
        let task = start_task(request, &completion);
        self.set_forwarded(Some(&task));
    }

    fn exchange(&self, request: &AnyObject, exchange: u64) {
        let weak = Weak::from_retained(&self.retain());
        let completion: TaskCompletion = RcBlock::new(
            move |data: *mut NSData, response: *mut AnyObject, error: *mut AnyObject| {
                let this = weak.load();
                let response = retained(response);
                let error = retained(error);

                let (Some(this), Some(response), None) =
                    (this.as_deref(), response.as_deref(), error.as_deref())
                else {
                    let error = error.unwrap_or_else(|| url_error(UNKNOWN_ERROR));

                    if let Some(this) = this.as_deref() {
                        this.fail(&error);
                    }

                    exchange::abandon(exchange, &described(&error));

                    return;
                };

                let data = unsafe { Retained::retain(data) };
                let body = data.unwrap_or_else(NSData::new);

                if !is_http_response(response) {
                    this.deliver(response, &body);
                    exchange::abandon(exchange, "the answer was not HTTP");
                    return;
                }

                match exchange::finish_response(exchange, plain_response(response, &body)) {
                    Some(changed) => this.deliver_plain(url_of(response).as_deref(), &changed),
                    None if pretend::is_on() => this.deliver_plain(
                        url_of(&this.request()).as_deref(),
                        &plain_response(response, &body),
                    ),
                    None => this.deliver(response, &body),
                }
            },
        );
        let task = start_task(request, &completion);
        self.set_forwarded(Some(&task));
    }

    fn on_client_thread(&self, thread: &AnyObject, action: Sel, value: Option<&AnyObject>) {
        let value = as_pointer(value);

        let _: () = unsafe {
            msg_send![self, performSelector: action, onThread: thread, withObject: value, waitUntilDone: true]
        };
    }

    fn picked_file(url: Option<&NSURL>) -> Option<Retained<NSData>> {
        let nothing: *mut AnyObject = core::ptr::null_mut();
        let file = unsafe {
            Retained::retain_autoreleased(crate::interface::picked_media::astral_picked_video_file(
                url?,
            ))
        }?;

        unsafe {
            msg_send![class!(NSData), dataWithContentsOfURL: &*file, options: MAPPED_IF_SAFE, error: nothing]
        }
    }

    fn send_picked_file(&self, thread: &AnyObject, url: Option<&NSURL>, delivery: &AnyObject) {
        let Some(data) = Self::picked_file(url) else {
            self.on_client_thread(thread, sel!(failPickedFile:), None);
            return;
        };

        let (response, range) = self.file_response(data.length());
        self.on_client_thread(thread, sel!(answerPickedFile:), Some(&response));

        for (start, length) in chunks(range) {
            let cancelled: Bool = unsafe { msg_send![delivery, isCancelled] };

            if cancelled.as_bool() {
                return;
            }

            autoreleasepool(|_| {
                let chunk: Retained<NSData> =
                    unsafe { msg_send![&*data, subdataWithRange: NSRange::new(start, length)] };

                self.on_client_thread(thread, sel!(continuePickedFile:), Some(&chunk));
            });
        }

        self.on_client_thread(thread, sel!(finishPickedFile:), None);
    }

    fn file_response(&self, length: usize) -> (Retained<AnyObject>, NSRange) {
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

        let status = if partial { PARTIAL_CONTENT } else { OK };

        (
            http_response(url_of(&self.request()).as_deref(), status, &headers),
            range,
        )
    }
}

fn chunks(range: NSRange) -> impl Iterator<Item = (usize, usize)> {
    let end = range.location + range.length;

    (range.location..end)
        .step_by(PICKED_CHUNK)
        .map(move |start| (start, PICKED_CHUNK.min(end - start)))
}
