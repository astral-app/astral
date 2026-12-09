use astral_core::app::{self};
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

#[unsafe(no_mangle)]
pub extern "C" fn AstralDispatchLocalGatewayEvent(message: &NSString) -> Bool {
    let message = message.to_string();
    let readable =
        gateway(|gateway| gateway.task.as_ref().and_then(Weak::load).is_some() && gateway.readable);

    if readable != Some(true) || message.is_empty() {
        return Bool::NO;
    }

    queue_injected(message);

    Bool::YES
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralSendGatewayFrame(message: &NSString) -> Bool {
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

#[unsafe(no_mangle)]
pub extern "C" fn AstralInjectGatewayMessage(message: &NSString) -> Bool {
    if !app::staff_dev_tools_enabled() || message.length() == 0 {
        return Bool::NO;
    }

    queue_injected(message.to_string());

    Bool::YES
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralRestartGatewaySession() {
    let Some(task) = current_task() else {
        return;
    };

    let readable = gateway(|gateway| gateway.readable).unwrap_or(false);

    if readable && !app::staff_dev_tools_enabled() {
        queue_injected(INVALID_SESSION.into());
        app::developer_log(NEW_SESSION_LOG);
        return;
    }

    gateway(|gateway| gateway.invalidate_after_hello = true);
    let nothing: *mut AnyObject = core::ptr::null_mut();
    let _: () = unsafe { msg_send![&*task, cancelWithCloseCode: GOING_AWAY, reason: nothing] };
    app::developer_log("network filter: closed the gateway so it reconnects with the new settings");
}
