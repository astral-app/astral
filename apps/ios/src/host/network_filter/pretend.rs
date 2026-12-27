//! Sends everything Discord asks for to a pretend Discord. Only the separate "Pretend Discord" app does this, and only in a build made for it.

use std::sync::OnceLock;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::{NSString, NSURL};

use super::request_fields::{absolute_string, host_of, ns_string, path_of, url_of};

const SUFFIX: &str = ".pretend";
const ADDRESS_KEY: &str = "AstralPretendDiscord";
/// Nothing answers here, so an app without an address reaches nobody instead of Discord.
const NOWHERE: &str = "127.0.0.1:9";
const HOST_HEADER: &str = "X-Pretend-Host";
const GATEWAY_PATH: &str = "/gateway";

fn address() -> Option<&'static str> {
    static ADDRESS: OnceLock<Option<String>> = OnceLock::new();

    ADDRESS
        .get_or_init(|| {
            if !cfg!(feature = "pretend") {
                return None;
            }

            let bundle: Retained<AnyObject> = unsafe { msg_send![class!(NSBundle), mainBundle] };
            let identifier: Option<Retained<NSString>> =
                unsafe { msg_send![&*bundle, bundleIdentifier] };
            let told: Option<Retained<NSString>> = unsafe {
                msg_send![&*bundle, objectForInfoDictionaryKey: &*ns_string(ADDRESS_KEY)]
            };

            identifier
                .is_some_and(|identifier| identifier.to_string().ends_with(SUFFIX))
                .then(|| told.map_or_else(|| NOWHERE.to_owned(), |told| told.to_string()))
        })
        .as_deref()
}

pub(super) fn is_on() -> bool {
    address().is_some()
}

fn is_web(url: &NSURL) -> bool {
    let absolute = absolute_string(Some(url));
    absolute.starts_with("https:") || absolute.starts_with("http:")
}

pub(super) fn takes(url: &NSURL) -> bool {
    is_on() && is_web(url)
}

fn query_of(url: &NSURL) -> String {
    absolute_string(Some(url))
        .split_once('?')
        .map(|(_, query)| format!("?{query}"))
        .unwrap_or_default()
}

/// Points a request at the pretend Discord and says which host it was for.
pub(super) fn redirect(request: &AnyObject) {
    let (Some(address), Some(url)) = (address(), url_of(request)) else {
        return;
    };

    let host = host_of(&url);
    let target = format!("http://{address}{}{}", path_of(&url), query_of(&url));

    if let Some(target) = NSURL::URLWithString(&ns_string(&target)) {
        unsafe {
            let _: () = msg_send![request, setURL: &*target];
            let _: () = msg_send![request, setValue: &*ns_string(&host), forHTTPHeaderField: &*ns_string(HOST_HEADER)];
        }
    }
}

/// Where a live connection goes instead.
pub(super) fn live(url: &NSURL) -> Option<Retained<NSURL>> {
    let target = format!("ws://{}{GATEWAY_PATH}{}", address()?, query_of(url));

    NSURL::URLWithString(&ns_string(&target))
}
