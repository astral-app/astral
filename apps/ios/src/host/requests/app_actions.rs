use astral_core::app;
use astral_core::app::host::Reply;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send, sel};
use objc2_core_foundation::{CGFloat, CGSize};
use objc2_foundation::{NSData, NSDictionary, NSString, NSURL};
use serde_json::{Value, json};

use super::main_thread::main_async;
use super::notifications::push_registered;
use super::presenting::{share, strings};

use super::{
    BACKUP_FILE, NSFontAttributeName, PERMILLE, UIFontWeightBold, UIFontWeightHeavy,
    UIFontWeightLight, UIFontWeightMedium, UIFontWeightRegular, UIFontWeightSemibold, ns, open_url,
    pasteboard, url,
};

pub(super) fn insert_composer_text(text: &str, replace: bool) -> Reply {
    let text = ns(text);
    main_async(move || {
        crate::interface::lua_composer::astral_insert_composer_text(&text, Bool::new(replace));
    });

    Reply::Flag(true)
}

pub(super) fn type_text(text: &str) -> Reply {
    let text = ns(text);
    main_async(move || {
        if !crate::interface::lua_composer::type_into_focused(&text) {
            crate::interface::lua_composer::astral_insert_composer_text(&text, Bool::NO);
        }
    });

    Reply::Flag(true)
}

pub(super) fn dismiss_keyboard() -> Reply {
    main_async(|| {
        let application: Retained<AnyObject> =
            unsafe { msg_send![class!(UIApplication), sharedApplication] };
        let nobody: Option<&AnyObject> = None;
        let _: bool = unsafe {
            msg_send![
                &*application,
                sendAction: sel!(resignFirstResponder),
                to: nobody,
                from: nobody,
                forEvent: nobody
            ]
        };
    });

    Reply::Flag(true)
}

pub(super) fn refresh_emoji() -> Reply {
    main_async(crate::interface::emoji_composer::astral_repaint_emoji_composers);
    crate::phoenix::settings::astral_phoenix_refresh_decorations();

    Reply::Done
}

pub(super) fn open_report(text: &str, address: &str) -> Reply {
    let text = ns(text);
    let issue = url(address);
    main_async(move || {
        let _: () = unsafe { msg_send![&*pasteboard(), setString: &*text] };

        if let Some(issue) = issue {
            open_url(&issue);
        }
    });

    Reply::Done
}

pub(super) fn export_backup() -> Reply {
    let path = std::env::temp_dir().join(BACKUP_FILE);

    if std::fs::write(&path, app::export_backup()).is_err() {
        return Reply::Flag(false);
    }

    share(
        NSURL::fileURLWithPath(&ns(&path.to_string_lossy()))
            .into_super()
            .into(),
    );

    Reply::Done
}

pub(super) fn import_backup() -> Reply {
    main_async(|| {
        let completion = RcBlock::new(|data: *mut AnyObject, _name: *mut NSString| {
            let failure = match unsafe { data.as_ref() } {
                Some(data) => {
                    let data: &NSData = unsafe { &*core::ptr::from_ref(data).cast::<NSData>() };
                    app::apply_backup(&String::from_utf8_lossy(&data.to_vec()))
                }
                None => Some("could not read the file".into()),
            };

            let (title, message) = match &failure {
                Some(failure) => ("Import failed", failure.as_str()),
                None => (
                    "Settings imported",
                    "Missing marketplace addons are being installed.",
                ),
            };

            crate::interface::file_picker::show_alert(title, message, None);
        });
        crate::interface::file_picker::astral_pick_file(&strings(&["toml"]), &completion);
    });

    Reply::Done
}

pub(super) fn environment_facts() -> Reply {
    let mut facts = crate::launch::environment_report::environment_facts();
    facts.insert("push".into(), json!({ "registered": push_registered() }));
    facts.insert(
        "compatibility".into(),
        Value::String(crate::phoenix::image::compatibility().into()),
    );
    facts.insert(
        "phoenix".into(),
        Value::String(crate::phoenix::image::phoenix_uuid()),
    );

    Reply::Text(Some(crate::launch::facts::merge(
        &Value::Object(facts).to_string(),
    )))
}

pub(super) fn file_saved_media(album: &str, since_ms: i64) -> Reply {
    if album.is_empty() {
        return Reply::Flag(false);
    }

    let since: Retained<AnyObject> = unsafe {
        msg_send![class!(NSDate), dateWithTimeIntervalSince1970: since_ms as f64 / PERMILLE]
    };

    crate::interface::saved_media_album::astral_file_saved_media(&ns(album), &since);

    Reply::Flag(true)
}

fn font_weight(weight: i64) -> CGFloat {
    unsafe {
        match weight {
            800.. => UIFontWeightHeavy,
            700..800 => UIFontWeightBold,
            600..700 => UIFontWeightSemibold,
            500..600 => UIFontWeightMedium,
            ..=300 => UIFontWeightLight,
            _ => UIFontWeightRegular,
        }
    }
}

pub(super) fn measure_text(text: &str, size_permille: i64, weight: i64) -> Reply {
    let size = size_permille.max(0) as f64 / PERMILLE;

    let font: Retained<AnyObject> = unsafe {
        msg_send![class!(UIFont), systemFontOfSize: size as CGFloat, weight: font_weight(weight)]
    };

    let attributes = NSDictionary::<NSString, AnyObject>::from_retained_objects(
        &[unsafe { NSFontAttributeName }],
        &[font],
    );
    let measured: CGSize = unsafe { msg_send![&*ns(text), sizeWithAttributes: &*attributes] };

    Reply::Text(Some(format!("{:.2}", measured.width.ceil())))
}

pub(super) fn refresh_decorations() -> Reply {
    crate::phoenix::settings::astral_phoenix_refresh_decorations();
    main_async(crate::interface::lua_composer::astral_repaint_lua_composers);

    Reply::Done
}
