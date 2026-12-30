use astral_core::app::{self, network};
use block2::RcBlock;
use dispatch2::DispatchQoS;
use objc2::rc::Weak;
use objc2::runtime::{AnyObject, Bool};
use objc2::{msg_send, sel};
use objc2_foundation::NSString;

use crate::runtime::shared::Sendable;

use super::discord_requests::global;
use super::gateway_frames::{current_task, queue_injected, web_socket_message};
use super::request_fields::{retained, string_of};
use super::{GOING_AWAY, INVALID_SESSION, NEW_SESSION_LOG, gateway};

pub fn astral_dispatch_local_gateway_event(message: &NSString) -> Bool {
    let message = message.to_string();
    let readable =
        gateway(|gateway| gateway.task.as_ref().and_then(Weak::load).is_some() && gateway.readable);

    if readable != Some(true) || message.is_empty() {
        reopen_unread_gateway();
        return Bool::NO;
    }

    queue_injected(message);

    Bool::YES
}

pub fn astral_send_gateway_frame(message: &NSString) -> Bool {
    let Some(task) = current_task().filter(|_| message.length() > 0) else {
        return Bool::NO;
    };

    let job = Sendable((task, web_socket_message(&message.to_string())));
    global(DispatchQoS::Utility, move || {
        let (task, frame) = job.into_inner();
        let completion = RcBlock::new(|error: *mut AnyObject| {
            if let Some(error) = retained(error) {
                let description = string_of(&error, sel!(description)).unwrap_or_default();
                app::developer_log(&format!(
                    "network filter: failed to send a gateway frame: {description}"
                ));
            }
        });

        let _: () =
            unsafe { msg_send![&*task, sendMessage: &*frame, completionHandler: &*completion] };
    });

    Bool::YES
}

pub fn astral_inject_gateway_message(message: &NSString) -> Bool {
    if !app::staff_dev_tools_enabled() || message.length() == 0 {
        return Bool::NO;
    }

    queue_injected(message.to_string());

    Bool::YES
}

pub fn astral_restart_gateway_session() {
    let Some(task) = current_task() else {
        return;
    };

    let readable = gateway(|gateway| gateway.readable).unwrap_or(false);

    if readable && !app::staff_dev_tools_enabled() {
        queue_injected(INVALID_SESSION.into());
        app::developer_log(NEW_SESSION_LOG);
        return;
    }

    app::request_new_gateway_session();
    let nothing: *mut AnyObject = core::ptr::null_mut();
    let _: () = unsafe { msg_send![&*task, cancelWithCloseCode: GOING_AWAY, reason: nothing] };
    app::developer_log("network filter: closed the gateway so it reconnects with the new settings");
}

/// Discord can open its gateway before addons start or before one is installed. Once an addon reads
/// the gateway, a connection opened without one is closed, so that Discord opens a readable one.
pub(super) fn reopen_unread_gateway() {
    if gateway(|gateway| gateway.unwanted) != Some(true) {
        return;
    }

    global(DispatchQoS::Utility, || {
        let reopens = network::wants_uncompressed_gateway()
            && gateway(|gateway| core::mem::take(&mut gateway.unwanted)) == Some(true);

        if reopens {
            astral_restart_gateway_session();
        }
    });
}
