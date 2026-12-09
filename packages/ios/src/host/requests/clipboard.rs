use astral_core::app::host::Reply;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2_foundation::{NSData, NSString};

use super::main_thread::{main_async, on_main_within};
use super::{ns, pasteboard};

pub(super) fn write_clipboard(value: &str) -> Reply {
    let value = ns(value);
    main_async(move || {
        let _: () = unsafe { msg_send![&*pasteboard(), setString: &*value] };
    });

    Reply::Flag(true)
}

fn pasteboard_type(mime: &str) -> Option<&'static str> {
    Some(match mime {
        "image/png" => "public.png",
        "image/jpeg" => "public.jpeg",
        "image/gif" => "com.compuserve.gif",
        "image/webp" => "org.webmproject.webp",
        _ => return None,
    })
}

pub(super) fn write_clipboard_image(data: &[u8], mime: &str) -> Reply {
    let Some(kind) = pasteboard_type(mime) else {
        return Reply::Flag(false);
    };

    let data = NSData::with_bytes(data);
    let kind = ns(kind);
    main_async(move || {
        let _: () =
            unsafe { msg_send![&*pasteboard(), setData: &*data, forPasteboardType: &*kind] };
    });

    Reply::Flag(true)
}

pub(super) fn read_clipboard() -> Reply {
    let value = on_main_within(|| {
        let value: Option<Retained<NSString>> = unsafe { msg_send![&*pasteboard(), string] };
        value.map(|value| value.to_string())
    });

    Reply::Text(value.flatten())
}
