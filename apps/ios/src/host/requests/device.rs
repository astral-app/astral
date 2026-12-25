use std::cell::RefCell;
use std::collections::VecDeque;

use astral_core::app::host::Reply;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSDictionary, NSString};
use objc2_ui_kit::UIEdgeInsets;
use serde_json::{Value, json};

use super::main_thread::{main_async, on_main_within};

use super::{
    UIAccessibilityAnnouncementNotification, UIAccessibilityPostNotification, app_link,
    application, notify_cancel, notify_get_state, notify_register_check, ns, open_url, url,
};

pub(super) fn show_alert(title: &str, message: &str) -> Reply {
    let (title, message) = (title.to_owned(), message.to_owned());
    main_async(move || crate::interface::file_picker::show_alert(&title, &message, None));

    Reply::Done
}

pub(super) fn haptic(strength: &str) -> Reply {
    let style: isize = match strength {
        "light" => 0,
        "medium" => 1,
        "heavy" => 2,
        _ => return Reply::Flag(false),
    };

    main_async(move || {
        let generator: Retained<AnyObject> = unsafe {
            msg_send![msg_send![class!(UIImpactFeedbackGenerator), alloc], initWithStyle: style]
        };

        let _: () = unsafe { msg_send![&*generator, prepare] };
        let _: () = unsafe { msg_send![&*generator, impactOccurred] };
    });

    Reply::Flag(true)
}

pub(super) fn open_link(address: &str) -> Reply {
    let Some(link) = url(&app_link(address)) else {
        return Reply::Flag(false);
    };

    main_async(move || open_url(&link));

    Reply::Flag(true)
}

fn try_links(mut links: VecDeque<String>) {
    let Some(address) = links.pop_front() else {
        return;
    };

    let Some(link) = url(&address) else {
        return try_links(links);
    };

    let options = NSDictionary::<NSString, AnyObject>::new();
    let rest = RefCell::new(links);
    let finished = RcBlock::new(move |opened: Bool| {
        if !opened.as_bool() {
            try_links(rest.take());
        }
    });

    let _: () = unsafe {
        msg_send![&*application(), openURL: &*link, options: &*options, completionHandler: &*finished]
    };
}

pub(super) fn open_first_link(addresses: &[String]) -> Reply {
    let links = addresses.iter().cloned().collect();
    main_async(move || try_links(links));

    Reply::Flag(true)
}

pub(super) fn can_open_link(address: &str) -> Reply {
    let address = address.to_owned();
    let openable = on_main_within(move || {
        url(&address).is_some_and(|link| {
            let openable: bool = unsafe { msg_send![&*application(), canOpenURL: &*link] };
            openable
        })
    });

    Reply::Flag(openable.unwrap_or(false))
}

pub(super) fn announce(text: &str) -> Reply {
    let text = ns(text);
    main_async(move || unsafe {
        UIAccessibilityPostNotification(
            UIAccessibilityAnnouncementNotification,
            core::ptr::from_ref(&*text).cast(),
        );
    });

    Reply::Flag(true)
}

pub(super) fn silent_mode() -> bool {
    let mut token = 0;

    if unsafe { notify_register_check(c"com.apple.springboard.ringerstate".as_ptr(), &mut token) }
        != 0
    {
        return false;
    }

    let mut state = 1;
    let read = unsafe { notify_get_state(token, &mut state) };
    unsafe { notify_cancel(token) };

    read == 0 && state == 0
}

pub(super) fn keep_awake(on: bool) -> Reply {
    main_async(move || {
        let _: () = unsafe { msg_send![&*application(), setIdleTimerDisabled: on] };
    });

    Reply::Flag(true)
}

fn frame_of(frame: CGRect) -> Value {
    json!({
        "x": frame.origin.x,
        "y": frame.origin.y,
        "width": frame.size.width,
        "height": frame.size.height,
    })
}

static LAST_SCREEN: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
static REFRESH_QUEUED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn remember_screen(screen: Option<String>) -> Option<String> {
    if let Some(screen) = &screen {
        *LAST_SCREEN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(screen.clone());
    }

    screen
}

pub(super) fn screen() -> Reply {
    use std::sync::atomic::Ordering;

    if super::main_thread::is_main_thread() {
        return Reply::Text(remember_screen(read_screen()));
    }

    if !REFRESH_QUEUED.swap(true, Ordering::AcqRel) {
        dispatch2::DispatchQueue::main().exec_async(|| {
            REFRESH_QUEUED.store(false, Ordering::Release);
            remember_screen(read_screen());
        });
    }

    Reply::Text(
        LAST_SCREEN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone(),
    )
}

fn read_screen() -> Option<String> {
    {
        let window = crate::phoenix::image::window()?;
        let bounds: CGRect = unsafe { msg_send![&*window, bounds] };
        let insets: UIEdgeInsets = unsafe { msg_send![&*window, safeAreaInsets] };
        let regions = crate::phoenix::dynamic_cutout::screen_regions(&window);
        crate::host::screen_posture::watch_hinge(&window);
        let (orientation, orientation_locked) = crate::host::screen_posture::orientation(&window);
        let traits = crate::host::trait_events::traits_json(&window);
        Some(
            json!({
                "width": bounds.size.width,
                "height": bounds.size.height,
                "insets": {
                    "top": insets.top,
                    "left": insets.left,
                    "bottom": insets.bottom,
                    "right": insets.right,
                },
                "regions": regions.into_iter().map(frame_of).collect::<Vec<_>>(),
                "orientation": orientation,
                "orientation_locked": orientation_locked,
                "fold": crate::host::screen_posture::fold(),
                "appearance": traits["appearance"],
                "font_scale": traits["font_scale"],
            })
            .to_string(),
        )
    }
}

pub(super) fn capture_screen() -> Reply {
    let png = on_main_within(|| {
        let window = crate::phoenix::image::window()?;
        let bounds: CGRect = unsafe { msg_send![&*window, bounds] };

        let renderer: Retained<AnyObject> = unsafe {
            msg_send![msg_send![class!(UIGraphicsImageRenderer), alloc], initWithBounds: bounds]
        };

        let target = window.clone();
        let draw = block2::RcBlock::new(move |_: std::ptr::NonNull<AnyObject>| {
            let _: objc2::runtime::Bool = unsafe {
                msg_send![&*target, drawViewHierarchyInRect: bounds, afterScreenUpdates: objc2::runtime::Bool::NO]
            };
        });

        let data: Option<Retained<objc2_foundation::NSData>> =
            unsafe { msg_send![&*renderer, PNGDataWithActions: &*draw] };

        data.map(|data| astral_core::support::base64::encode_base64(&data.to_vec()))
    });

    Reply::Text(png.flatten())
}
