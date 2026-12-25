use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use block2::DynBlock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AnyThread, Message, class, define_class, msg_send};
use objc2_foundation::NSData;

use crate::runtime::shared::{Sendable, Shared};

use super::discord_requests::forwarding_configuration;
use super::url_protocol::NetworkFilter;

const ALLOW: isize = 1;

/// A piece of an answer in the order it arrives.
pub(super) enum StreamPart<'a> {
    Response(&'a AnyObject),
    Data(&'a NSData),
    End(Option<&'a AnyObject>),
}

type Filters = HashMap<usize, Sendable<Weak<NetworkFilter>>>;

static FILTERS: Mutex<Option<Filters>> = Mutex::new(None);

fn with_filters<T>(work: impl FnOnce(&mut Filters) -> T) -> T {
    let mut filters = FILTERS.lock().unwrap_or_else(PoisonError::into_inner);

    work(filters.get_or_insert_with(HashMap::new))
}

fn identifier(task: &AnyObject) -> usize {
    unsafe { msg_send![task, taskIdentifier] }
}

fn filter_of(task: &AnyObject) -> Option<Retained<NetworkFilter>> {
    with_filters(|filters| filters.get(&identifier(task))?.0.load())
}

fn pass(task: &AnyObject, part: StreamPart) {
    if let Some(filter) = filter_of(task) {
        filter.receive(part);
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "AstralDownloadStream"]
    struct DownloadStream;

    impl DownloadStream {
        #[unsafe(method(URLSession:dataTask:didReceiveResponse:completionHandler:))]
        fn did_receive_response(
            &self,
            _session: &AnyObject,
            task: &AnyObject,
            response: &AnyObject,
            go_on: &DynBlock<dyn Fn(isize)>,
        ) {
            pass(task, StreamPart::Response(response));
            go_on.call((ALLOW,));
        }

        #[unsafe(method(URLSession:dataTask:didReceiveData:))]
        fn did_receive_data(&self, _session: &AnyObject, task: &AnyObject, data: &NSData) {
            pass(task, StreamPart::Data(data));
        }

        #[unsafe(method(URLSession:task:didCompleteWithError:))]
        fn did_complete(&self, _session: &AnyObject, task: &AnyObject, error: Option<&AnyObject>) {
            pass(task, StreamPart::End(error));
            with_filters(|filters| filters.remove(&identifier(task)));
        }
    }
);

fn session() -> &'static AnyObject {
    static SESSION: OnceLock<Shared<AnyObject>> = OnceLock::new();

    SESSION
        .get_or_init(|| {
            let delegate: Retained<DownloadStream> =
                unsafe { msg_send![DownloadStream::alloc(), init] };

            let nothing: *mut AnyObject = core::ptr::null_mut();
            Shared(unsafe {
                msg_send![class!(NSURLSession), sessionWithConfiguration: &*forwarding_configuration(), delegate: &*delegate, delegateQueue: nothing]
            })
        })
        .get()
}

/// A download that hands every piece to `filter` as it arrives, once it is resumed.
pub(super) fn task(request: &AnyObject, filter: &NetworkFilter) -> Retained<AnyObject> {
    let task: Retained<AnyObject> = unsafe { msg_send![session(), dataTaskWithRequest: request] };

    let weak = Weak::from_retained(&filter.retain());
    with_filters(|filters| filters.insert(identifier(&task), Sendable(weak)));

    task
}
