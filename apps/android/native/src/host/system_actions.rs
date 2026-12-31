use std::sync::OnceLock;

use astral_core::app::host::CalendarEntry;
use astral_core::lua::host::haptics::{HapticEvent, waveform};
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use crate::{
    host::content, host::intents, interface::screen_geometry, launch::activities, runtime::java,
};

const TOAST_SHORT: i32 = 0;
const TOAST_LONG: i32 = 1;
const HAPTIC_LONG_PRESS: i32 = 0;
const HAPTIC_VIRTUAL_KEY: i32 = 1;
const HAPTIC_KEYBOARD_TAP: i32 = 3;
const ANDROID_O: i32 = 26;
const ANDROID_O_MR1: i32 = 27;
const NO_REPEAT: i32 = -1;
const ANDROID_Q: i32 = 29;
const ACCESSIBILITY_CLICK: i32 = 16;
const FILE_SCHEME: &str = "file://";
const DISCORD_CHANNELS: &str = "https://discord.com/channels/";
const ADDON_PAGES: &str = "https://astral.llc/addons/";
const CALENDAR_EVENTS: &str = "content://com.android.calendar/events";
const DISCORD_SCHEME: &str = "discord://";

pub fn toast(env: &mut Env, context: &JObject, message: &str, long: bool) -> Result<()> {
    let message = env.new_string(message)?;
    let duration = if long { TOAST_LONG } else { TOAST_SHORT };
    let toast = env
        .call_static_method(
            jni::jni_str!("android/widget/Toast"),
            jni::jni_str!("makeText"),
            jni::jni_sig!(
                "(Landroid/content/Context;Ljava/lang/CharSequence;I)Landroid/widget/Toast;"
            ),
            &[
                JValue::Object(context),
                JValue::Object(&message),
                JValue::Int(duration),
            ],
        )?
        .l()?;
    env.call_method(&toast, jni::jni_str!("show"), jni::jni_sig!("()V"), &[])?;

    Ok(())
}

fn on_usable_main<F>(env: &mut Env, work: F) -> Result<()>
where
    F: for<'any> FnOnce(&mut Env<'any>, &JObject<'any>) -> Result<()> + Send + 'static,
{
    java::on_main(env, move |env| match activities::usable_main(env)? {
        Some(activity) => work(env, &activity),
        None => Ok(()),
    })
}

pub fn trigger_haptic(env: &mut Env, strength: &str) -> Result<()> {
    let feedback = match strength {
        "light" if java::sdk_level(env)? >= ANDROID_O_MR1 => HAPTIC_KEYBOARD_TAP,
        "light" | "medium" => HAPTIC_VIRTUAL_KEY,
        "heavy" => HAPTIC_LONG_PRESS,
        _ => return Ok(()),
    };

    on_usable_main(env, move |env, activity| {
        let decor = screen_geometry::decor_view(env, activity)?;
        env.call_method(
            &decor,
            jni::jni_str!("performHapticFeedback"),
            jni::jni_sig!("(I)Z"),
            &[JValue::Int(feedback)],
        )?;
        Ok(())
    })
}

pub fn dismiss_keyboard(env: &mut Env) -> Result<()> {
    on_usable_main(env, |env, activity| {
        let decor = screen_geometry::decor_view(env, activity)?;
        let token = env
            .call_method(
                &decor,
                jni::jni_str!("getWindowToken"),
                jni::jni_sig!("()Landroid/os/IBinder;"),
                &[],
            )?
            .l()?;
        let name = env.new_string("input_method")?;
        let keyboard = env
            .call_method(
                activity,
                jni::jni_str!("getSystemService"),
                jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(&name)],
            )?
            .l()?;
        env.call_method(
            &keyboard,
            jni::jni_str!("hideSoftInputFromWindow"),
            jni::jni_sig!("(Landroid/os/IBinder;I)Z"),
            &[JValue::Object(&token), JValue::Int(0)],
        )?;
        Ok(())
    })
}

fn has_vibrator(env: &mut Env) -> Result<bool> {
    static HAS_VIBRATOR: OnceLock<bool> = OnceLock::new();

    if let Some(known) = HAS_VIBRATOR.get() {
        return Ok(*known);
    }

    let context = content::application(env)?;
    let vibrator = intents::system_service(env, &context, "vibrator")?;

    let found = !vibrator.is_null()
        && env
            .call_method(
                &vibrator,
                jni::jni_str!("hasVibrator"),
                jni::jni_sig!("()Z"),
                &[],
            )?
            .z()?;

    Ok(*HAS_VIBRATOR.get_or_init(|| found))
}

fn plays_patterns(env: &mut Env) -> Result<bool> {
    Ok(java::sdk_level(env)? >= ANDROID_O && has_vibrator(env)?)
}

fn start_waveform(env: &mut Env, context: &JObject, events: &[HapticEvent]) -> Result<()> {
    let (timings, amplitudes) = waveform(events);
    let vibrator = intents::system_service(env, context, "vibrator")?;

    if vibrator.is_null() {
        return Ok(());
    }

    let timing_array = env.new_long_array(timings.len())?;
    timing_array.set_region(env, 0, &timings)?;
    let amplitude_array = env.new_int_array(amplitudes.len())?;
    amplitude_array.set_region(env, 0, &amplitudes)?;
    let effect = env
        .call_static_method(
            jni::jni_str!("android/os/VibrationEffect"),
            jni::jni_str!("createWaveform"),
            jni::jni_sig!("([J[II)Landroid/os/VibrationEffect;"),
            &[
                JValue::Object(&timing_array),
                JValue::Object(&amplitude_array),
                JValue::Int(NO_REPEAT),
            ],
        )?
        .l()?;
    env.call_method(
        &vibrator,
        jni::jni_str!("vibrate"),
        jni::jni_sig!("(Landroid/os/VibrationEffect;)V"),
        &[JValue::Object(&effect)],
    )?;

    Ok(())
}

/// Plays a pattern, and tells whether this phone can.
pub fn haptic_pattern(env: &mut Env, events: &[HapticEvent]) -> Result<bool> {
    if events.is_empty() || !plays_patterns(env)? {
        return Ok(false);
    }

    let events = events.to_vec();

    on_usable_main(env, move |env, activity| {
        start_waveform(env, activity, &events)
    })?;

    Ok(true)
}

/// Plays a pattern right now, on whichever thread asks, and tells whether this phone can.
pub fn vibrate(env: &mut Env, events: &[HapticEvent]) -> Result<bool> {
    if events.is_empty() || !plays_patterns(env)? {
        return Ok(false);
    }

    let context = content::application(env)?;
    start_waveform(env, &context, events)?;

    Ok(true)
}

pub fn stop_vibrating(env: &mut Env) -> Result<()> {
    let context = content::application(env)?;
    let vibrator = intents::system_service(env, &context, "vibrator")?;

    if vibrator.is_null() {
        return Ok(());
    }

    env.call_method(
        &vibrator,
        jni::jni_str!("cancel"),
        jni::jni_sig!("()V"),
        &[],
    )?;

    Ok(())
}

pub fn announce(env: &mut Env, text: String) -> Result<()> {
    on_usable_main(env, move |env, activity| {
        let decor = screen_geometry::decor_view(env, activity)?;
        let text = env.new_string(&text)?;
        env.call_method(
            &decor,
            jni::jni_str!("announceForAccessibility"),
            jni::jni_sig!("(Ljava/lang/CharSequence;)V"),
            &[JValue::Object(&text)],
        )?;
        Ok(())
    })
}

fn clipboard<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    intents::system_service(env, context, "clipboard")
}

fn copy(
    env: &mut Env,
    label: &'static str,
    value: String,
    notice: &'static str,
    long: bool,
) -> Result<()> {
    java::on_main(env, move |env| {
        let Some(activity) = activities::main(env)? else {
            return Ok(());
        };

        let manager = clipboard(env, &activity)?;

        if manager.is_null() {
            return Ok(());
        }

        let label = env.new_string(label)?;
        let value = env.new_string(&value)?;
        let clip = env
            .call_static_method(
                jni::jni_str!("android/content/ClipData"),
                jni::jni_str!("newPlainText"),
                jni::jni_sig!(
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;"
                ),
                &[JValue::Object(&label), JValue::Object(&value)],
            )?
            .l()?;
        env.call_method(
            &manager,
            jni::jni_str!("setPrimaryClip"),
            jni::jni_sig!("(Landroid/content/ClipData;)V"),
            &[JValue::Object(&clip)],
        )?;
        toast(env, &activity, notice, long)
    })
}

const CLIPBOARD_FOLDER: &str = "astral/clipboard";
const FILE_PROVIDER_SUFFIX: &str = ".file-provider";
const FILE_PROVIDER_FILES: &str = "files";

fn image_extension(mime: &str) -> Option<&'static str> {
    Some(match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => return None,
    })
}

fn files_directory(env: &mut Env, context: &JObject) -> Result<String> {
    let directory = env
        .call_method(
            context,
            jni::jni_str!("getFilesDir"),
            jni::jni_sig!("()Ljava/io/File;"),
            &[],
        )?
        .l()?;
    let path = env
        .call_method(
            &directory,
            jni::jni_str!("getAbsolutePath"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    java::text(env, &path)
}

fn stage_clipboard_image(files: &str, data: &[u8], extension: &str) -> Option<String> {
    let folder = std::path::Path::new(files).join(CLIPBOARD_FOLDER);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).ok()?;
    let name = format!("image.{extension}");
    std::fs::write(folder.join(&name), data).ok()?;

    Some(format!("{CLIPBOARD_FOLDER}/{name}"))
}

fn share_image_clip(env: &mut Env, activity: &JObject, relative: &str) -> Result<()> {
    let manager = clipboard(env, activity)?;

    if manager.is_null() {
        return Ok(());
    }

    let package = intents::package_name(env, activity)?;
    let package = java::text(env, &package)?;
    let address = env.new_string(format!(
        "content://{package}{FILE_PROVIDER_SUFFIX}/{FILE_PROVIDER_FILES}/{relative}"
    ))?;
    let uri = env
        .call_static_method(
            jni::jni_str!("android/net/Uri"),
            jni::jni_str!("parse"),
            jni::jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
            &[JValue::Object(&address)],
        )?
        .l()?;
    let resolver = env
        .call_method(
            activity,
            jni::jni_str!("getContentResolver"),
            jni::jni_sig!("()Landroid/content/ContentResolver;"),
            &[],
        )?
        .l()?;
    let label = env.new_string("astral image")?;
    let clip = env
        .call_static_method(
            jni::jni_str!("android/content/ClipData"),
            jni::jni_str!("newUri"),
            jni::jni_sig!("(Landroid/content/ContentResolver;Ljava/lang/CharSequence;Landroid/net/Uri;)Landroid/content/ClipData;"),
            &[JValue::Object(&resolver), JValue::Object(&label), JValue::Object(&uri)],
        )?
        .l()?;
    env.call_method(
        &manager,
        jni::jni_str!("setPrimaryClip"),
        jni::jni_sig!("(Landroid/content/ClipData;)V"),
        &[JValue::Object(&clip)],
    )?;

    toast(env, activity, "Copied", false)
}

pub fn copy_image(env: &mut Env, data: &[u8], mime: &str) -> Result<bool> {
    let Some(extension) = image_extension(mime) else {
        return Ok(false);
    };

    let Some(activity) = activities::main(env)? else {
        return Ok(false);
    };

    let files = files_directory(env, &activity)?;

    let Some(relative) = stage_clipboard_image(&files, data, extension) else {
        return Ok(false);
    };

    java::on_main(env, move |env| {
        let Some(activity) = activities::main(env)? else {
            return Ok(());
        };

        share_image_clip(env, &activity, &relative)
    })?;

    Ok(true)
}

pub fn copy_text(env: &mut Env, value: String) -> Result<()> {
    copy(env, "astral", value, "Copied", false)
}

pub fn open_report(env: &mut Env, report: String) -> Result<()> {
    copy(env, "astral report", report, "Report copied", true)
}

pub fn paste_text(env: &mut Env) -> Result<Option<String>> {
    let Some(activity) = activities::main(env)? else {
        return Ok(None);
    };

    let manager = clipboard(env, &activity)?;

    if manager.is_null() {
        return Ok(None);
    }

    let clip = env
        .call_method(
            &manager,
            jni::jni_str!("getPrimaryClip"),
            jni::jni_sig!("()Landroid/content/ClipData;"),
            &[],
        )?
        .l()?;

    if clip.is_null()
        || env
            .call_method(
                &clip,
                jni::jni_str!("getItemCount"),
                jni::jni_sig!("()I"),
                &[],
            )?
            .i()?
            == 0
    {
        return Ok(None);
    }

    let item = env
        .call_method(
            &clip,
            jni::jni_str!("getItemAt"),
            jni::jni_sig!("(I)Landroid/content/ClipData$Item;"),
            &[JValue::Int(0)],
        )?
        .l()?;
    let text = env
        .call_method(
            &item,
            jni::jni_str!("coerceToText"),
            jni::jni_sig!("(Landroid/content/Context;)Ljava/lang/CharSequence;"),
            &[JValue::Object(&activity)],
        )?
        .l()?;

    if text.is_null() {
        return Ok(None);
    }

    let text = env
        .call_method(
            &text,
            jni::jni_str!("toString"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    java::text(env, &text).map(Some)
}

pub fn open_url(env: &mut Env, url: String) -> Result<()> {
    java::on_main(env, move |env| {
        let Some(activity) = activities::main(env)? else {
            return Ok(());
        };

        let intent = if url.starts_with(ADDON_PAGES) {
            intents::view_in_browser(env, &url)?
        } else {
            intents::view(env, &url)?
        };

        if url.starts_with(DISCORD_CHANNELS) || url.starts_with(DISCORD_SCHEME) {
            let package = intents::package_name(env, &activity)?;
            intents::set_package(env, &intent, &package)?;
        }

        intents::start(env, &activity, &intent)
    })
}

pub fn open_first_url(env: &mut Env, urls: Vec<String>) -> Result<()> {
    java::on_main(env, move |env| {
        let Some(activity) = activities::main(env)? else {
            return Ok(());
        };

        for url in &urls {
            let opened = java::attempt(env, |env| {
                let intent = intents::view(env, url)?;
                intents::start(env, &activity, &intent)
            });

            if opened.is_some() {
                break;
            }
        }

        Ok(())
    })
}

fn save_to_downloads(env: &mut Env, context: &JObject, path: &str) -> Result<bool> {
    let file = std::path::Path::new(path);

    if !file.is_file() || java::sdk_level(env)? < ANDROID_Q {
        return Ok(false);
    }

    let Ok(bytes) = std::fs::read(file) else {
        return Ok(false);
    };

    let name = file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let extension = file
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mime = intents::mime_for_extension(env, &extension)?
        .unwrap_or_else(|| "application/octet-stream".to_owned());
    let collection = env
        .get_static_field(
            jni::jni_str!("android/provider/MediaStore$Downloads"),
            jni::jni_str!("EXTERNAL_CONTENT_URI"),
            jni::jni_sig!("Landroid/net/Uri;"),
        )?
        .l()?;
    let entries = [
        ("_display_name", name.as_str()),
        ("mime_type", mime.as_str()),
        ("relative_path", "Download"),
    ];
    let saved = intents::insert_bytes(env, context, &collection, &entries, &bytes)?.is_some();

    if saved {
        let _ = std::fs::remove_file(file);
    }

    Ok(saved)
}

pub fn share_text(env: &mut Env, text: &str) -> Result<bool> {
    let Some(activity) = activities::main(env)? else {
        return Ok(false);
    };

    if text.is_empty() {
        return Ok(false);
    }

    if let Some(path) = text.strip_prefix(FILE_SCHEME) {
        return Ok(
            java::attempt(env, |env| save_to_downloads(env, &activity, path)).unwrap_or(false),
        );
    }

    let text = text.to_owned();
    java::on_main(env, move |env| {
        let Some(activity) = activities::main(env)? else {
            return Ok(());
        };

        let send = intents::new(env, intents::ACTION_SEND)?;
        let kind = env.new_string("text/plain")?;
        env.call_method(
            &send,
            jni::jni_str!("setType"),
            jni::jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
            &[JValue::Object(&kind)],
        )?;
        intents::put_text(env, &send, "android.intent.extra.TEXT", &text)?;
        let chooser = intents::chooser(env, &send)?;
        intents::start(env, &activity, &chooser)
    })?;

    Ok(true)
}

/// Opens the phone's calendar app with a new event filled in.
pub fn add_to_calendar(env: &mut Env, entry: &CalendarEntry) -> Result<bool> {
    let Some(activity) = activities::main(env)? else {
        return Ok(false);
    };

    let insert = intents::on_data(env, intents::ACTION_INSERT, CALENDAR_EVENTS)?;

    for (key, value) in [
        ("title", entry.title),
        ("eventLocation", entry.location),
        ("description", entry.notes),
    ] {
        if !value.is_empty() {
            intents::put_text(env, &insert, key, value)?;
        }
    }

    intents::put_long(env, &insert, "beginTime", entry.starts_ms)?;
    intents::put_long(env, &insert, "endTime", entry.ends_ms)?;

    Ok(java::attempt(env, |env| intents::start(env, &activity, &insert)).is_some())
}

fn children<'local>(env: &mut Env<'local>, view: &JObject) -> Result<Vec<JObject<'local>>> {
    if !env.is_instance_of(view, jni::jni_str!("android/view/ViewGroup"))? {
        return Ok(Vec::new());
    }

    let count = env
        .call_method(
            view,
            jni::jni_str!("getChildCount"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?;
    let mut found = Vec::with_capacity(usize::try_from(count).unwrap_or(0));

    for index in 0..count {
        found.push(
            env.call_method(
                view,
                jni::jni_str!("getChildAt"),
                jni::jni_sig!("(I)Landroid/view/View;"),
                &[JValue::Int(index)],
            )?
            .l()?,
        );
    }

    Ok(found)
}

fn is_shown(env: &mut Env, view: &JObject) -> Result<bool> {
    env.call_method(view, jni::jni_str!("isShown"), jni::jni_sig!("()Z"), &[])?
        .z()
}

fn find_composer<'local>(
    env: &mut Env<'local>,
    view: JObject<'local>,
) -> Result<Option<JObject<'local>>> {
    if env.is_instance_of(&view, jni::jni_str!("android/widget/EditText"))? && is_shown(env, &view)?
    {
        return Ok(Some(view));
    }

    for child in children(env, &view)? {
        if let Some(found) = find_composer(env, child)? {
            return Ok(Some(found));
        }
    }

    Ok(None)
}

fn type_into_composer(env: &mut Env, activity: &JObject, text: &str, replace: bool) -> Result<()> {
    let focused = env
        .call_method(
            activity,
            jni::jni_str!("getCurrentFocus"),
            jni::jni_sig!("()Landroid/view/View;"),
            &[],
        )?
        .l()?;

    let field = if !focused.is_null()
        && env.is_instance_of(&focused, jni::jni_str!("android/widget/EditText"))?
    {
        Some(focused)
    } else {
        let decor = screen_geometry::decor_view(env, activity)?;
        find_composer(env, decor)?
    };

    let Some(field) = field else {
        return Ok(());
    };

    env.call_method(
        &field,
        jni::jni_str!("requestFocus"),
        jni::jni_sig!("()Z"),
        &[],
    )?;
    let editable = env
        .call_method(
            &field,
            jni::jni_str!("getText"),
            jni::jni_sig!("()Landroid/text/Editable;"),
            &[],
        )?
        .l()?;
    let text = env.new_string(text)?;

    if replace {
        let length = env
            .call_method(
                &editable,
                jni::jni_str!("length"),
                jni::jni_sig!("()I"),
                &[],
            )?
            .i()?;
        env.call_method(
            &editable,
            jni::jni_str!("replace"),
            jni::jni_sig!("(IILjava/lang/CharSequence;)Landroid/text/Editable;"),
            &[JValue::Int(0), JValue::Int(length), JValue::Object(&text)],
        )?;
    } else {
        let start = env
            .call_method(
                &field,
                jni::jni_str!("getSelectionStart"),
                jni::jni_sig!("()I"),
                &[],
            )?
            .i()?
            .max(0);
        env.call_method(
            &editable,
            jni::jni_str!("insert"),
            jni::jni_sig!("(ILjava/lang/CharSequence;)Landroid/text/Editable;"),
            &[JValue::Int(start), JValue::Object(&text)],
        )?;
    }

    Ok(())
}

pub fn insert_composer_text(env: &mut Env, text: String, replace: bool) -> Result<bool> {
    java::on_main(env, move |env| {
        let Some(activity) = activities::main(env)? else {
            return Ok(());
        };

        let typed = type_into_composer(env, &activity, &text, replace);
        java::log_failure(env, "type into the chat input", typed);
        Ok(())
    })?;

    Ok(true)
}

fn view_label(env: &mut Env, view: &JObject) -> Option<String> {
    java::attempt(env, |env| {
        let description = env
            .call_method(
                view,
                jni::jni_str!("getContentDescription"),
                jni::jni_sig!("()Ljava/lang/CharSequence;"),
                &[],
            )?
            .l()?;

        if description.is_null() {
            return Ok(None);
        }

        let text = env
            .call_method(
                &description,
                jni::jni_str!("toString"),
                jni::jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;

        java::text(env, &text).map(Some)
    })
    .flatten()
}

fn reads(env: &mut Env, view: &JObject, label: &str) -> bool {
    label.is_empty() || view_label(env, view).is_some_and(|shown| shown.trim() == label)
}

fn view_identifier(env: &mut Env, view: &JObject) -> Option<String> {
    java::attempt(env, |env| {
        let info = env
            .call_method(
                view,
                jni::jni_str!("createAccessibilityNodeInfo"),
                jni::jni_sig!("()Landroid/view/accessibility/AccessibilityNodeInfo;"),
                &[],
            )?
            .l()?;
        let name = env
            .call_method(
                &info,
                jni::jni_str!("getViewIdResourceName"),
                jni::jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;

        if name.is_null() {
            return Ok(None);
        }

        java::text(env, &name).map(Some)
    })
    .flatten()
}

pub fn identified_view<'local>(
    env: &mut Env<'local>,
    view: JObject<'local>,
    identifier: &str,
    prefix: bool,
) -> Result<Option<JObject<'local>>> {
    if !is_shown(env, &view)? {
        return Ok(None);
    }

    if let Some(own) = view_identifier(env, &view) {
        let matches = if prefix {
            own.starts_with(identifier)
        } else {
            own == identifier
        };

        if matches {
            return Ok(Some(view));
        }
    }

    for child in children(env, &view)?.into_iter().rev() {
        if let Some(found) = identified_view(env, child, identifier, prefix)? {
            return Ok(Some(found));
        }
    }

    Ok(None)
}

fn collect_clickable<'local>(
    env: &mut Env<'local>,
    view: JObject<'local>,
    anchor: &JObject,
    found: &mut Vec<JObject<'local>>,
) -> Result<()> {
    if !is_shown(env, &view)? {
        return Ok(());
    }

    let nested = children(env, &view)?;

    if env
        .call_method(
            &view,
            jni::jni_str!("isClickable"),
            jni::jni_sig!("()Z"),
            &[],
        )?
        .z()?
        || env.is_same_object(&view, anchor)?
    {
        found.push(view);
    }

    for child in nested {
        collect_clickable(env, child, anchor, found)?;
    }

    Ok(())
}

fn clickable_after<'local>(
    env: &mut Env<'local>,
    root: JObject<'local>,
    anchor: &JObject,
    after: usize,
) -> Result<Option<JObject<'local>>> {
    let mut clickable = Vec::new();
    collect_clickable(env, root, anchor, &mut clickable)?;
    let mut position = None;

    for (index, view) in clickable.iter().enumerate() {
        if env.is_same_object(view, anchor)? {
            position = Some(index);
            break;
        }
    }

    Ok(position.and_then(|index| clickable.into_iter().nth(index + after)))
}

type Located = (bool, Option<(f64, f64)>);

const NOTHING: Located = (false, None);

fn screen_point(env: &mut Env, view: &JObject) -> Result<Located> {
    let bounds = env.new_object(
        jni::jni_str!("android/graphics/Rect"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    let visible = env
        .call_method(
            view,
            jni::jni_str!("getGlobalVisibleRect"),
            jni::jni_sig!("(Landroid/graphics/Rect;)Z"),
            &[JValue::Object(&bounds)],
        )?
        .z()?;

    if !visible {
        return Ok(NOTHING);
    }

    let x = env
        .call_method(&bounds, jni::jni_str!("centerX"), jni::jni_sig!("()I"), &[])?
        .i()?;
    let y = env
        .call_method(&bounds, jni::jni_str!("centerY"), jni::jni_sig!("()I"), &[])?
        .i()?;

    Ok((true, Some((f64::from(x), f64::from(y)))))
}

fn press(
    env: &mut Env,
    identifier: &str,
    prefix: bool,
    after: i64,
    label: &str,
    locate: bool,
) -> Result<Located> {
    let Some(activity) = activities::main(env)? else {
        return Ok(NOTHING);
    };

    let root = screen_geometry::decor_view(env, &activity)?;
    let search_root = env.new_local_ref(&root)?;

    let Some(view) = identified_view(env, search_root, identifier, prefix)? else {
        return Ok(NOTHING);
    };

    let target = match usize::try_from(after).ok().filter(|after| *after > 0) {
        Some(after) => match clickable_after(env, root, &view, after)? {
            Some(target) => target,
            None => return Ok(NOTHING),
        },
        None => view,
    };

    if !reads(env, &target, label) {
        return Ok(NOTHING);
    }

    if locate {
        return screen_point(env, &target);
    }

    let clicked = env
        .call_method(
            &target,
            jni::jni_str!("performAccessibilityAction"),
            jni::jni_sig!("(ILandroid/os/Bundle;)Z"),
            &[
                JValue::Int(ACCESSIBILITY_CLICK),
                JValue::Object(&JObject::null()),
            ],
        )?
        .z()?;

    if clicked {
        return Ok((true, None));
    }

    let clicked = env
        .call_method(
            &target,
            jni::jni_str!("performClick"),
            jni::jni_sig!("()Z"),
            &[],
        )?
        .z()?;

    Ok((clicked, None))
}

pub fn press_node(
    env: &mut Env,
    identifier: String,
    prefix: bool,
    after: i64,
    label: String,
) -> Result<bool> {
    let locate = astral_core::app::press_outcome::locating();
    astral_core::app::press_outcome::queued();
    java::on_main(env, move |env| {
        let (matched, point) = java::attempt(env, |env| {
            press(env, &identifier, prefix, after, &label, locate)
        })
        .unwrap_or(NOTHING);
        astral_core::app::press_outcome::finished(matched, point);

        if !matched && !locate {
            astral_core::app::developer_log(&format!(
                "astral.ui.press: no control matched {identifier}"
            ));
        }

        Ok(())
    })?;

    Ok(true)
}

struct Hit<'local> {
    view: JObject<'local>,
    path: Vec<String>,
    identified: Option<JObject<'local>>,
}

fn visible_rect(env: &mut Env, view: &JObject) -> Result<Option<[i32; 4]>> {
    let bounds = env.new_object(
        jni::jni_str!("android/graphics/Rect"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    let visible = env
        .call_method(
            view,
            jni::jni_str!("getGlobalVisibleRect"),
            jni::jni_sig!("(Landroid/graphics/Rect;)Z"),
            &[JValue::Object(&bounds)],
        )?
        .z()?;

    if !visible {
        return Ok(None);
    }

    let left = env
        .get_field(&bounds, jni::jni_str!("left"), jni::jni_sig!("I"))?
        .i()?;
    let top = env
        .get_field(&bounds, jni::jni_str!("top"), jni::jni_sig!("I"))?
        .i()?;
    let right = env
        .get_field(&bounds, jni::jni_str!("right"), jni::jni_sig!("I"))?
        .i()?;
    let bottom = env
        .get_field(&bounds, jni::jni_str!("bottom"), jni::jni_sig!("I"))?
        .i()?;

    Ok(Some([left, top, right, bottom]))
}

fn deepest_at<'local>(
    env: &mut Env<'local>,
    view: JObject<'local>,
    x: i32,
    y: i32,
    mut path: Vec<String>,
    mut identified: Option<JObject<'local>>,
) -> Result<Option<Hit<'local>>> {
    if !is_shown(env, &view)? {
        return Ok(None);
    }

    let Some([left, top, right, bottom]) = visible_rect(env, &view)? else {
        return Ok(None);
    };

    if x < left || x >= right || y < top || y >= bottom {
        return Ok(None);
    }

    if let Some(own) = view_identifier(env, &view).filter(|own| !own.is_empty()) {
        path.insert(0, own);
        identified = Some(env.new_local_ref(&view)?);
    }

    let mut deepest: Option<Hit> = None;

    for child in children(env, &view)?.into_iter().rev() {
        let identified_copy = match &identified {
            Some(identified) => Some(env.new_local_ref(identified)?),
            None => None,
        };

        let Some(hit) = deepest_at(env, child, x, y, path.clone(), identified_copy)? else {
            continue;
        };

        if deepest
            .as_ref()
            .is_none_or(|found| hit.path.len() > found.path.len())
        {
            deepest = Some(hit);
        }
    }

    Ok(Some(deepest.unwrap_or(Hit {
        view,
        path,
        identified,
    })))
}

fn class_name(env: &mut Env, view: &JObject) -> Option<String> {
    java::attempt(env, |env| {
        let class = env.get_object_class(view)?;
        let name = env
            .call_method(
                &class,
                jni::jni_str!("getName"),
                jni::jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;

        java::text(env, &name).map(Some)
    })
    .flatten()
}

fn identify(env: &mut Env, x: f64, y: f64) -> Result<Option<serde_json::Value>> {
    let Some(activity) = activities::main(env)? else {
        return Ok(None);
    };

    let root = screen_geometry::decor_view(env, &activity)?;

    let Some([left, top, right, bottom]) = visible_rect(env, &root)? else {
        return Ok(None);
    };

    let width = f64::from((right - left).max(1));
    let height = f64::from((bottom - top).max(1));
    let point_x = left + (x * width) as i32;
    let point_y = top + (y * height) as i32;

    let Some(hit) = deepest_at(env, root, point_x, point_y, Vec::new(), None)? else {
        return Ok(None);
    };

    let chosen = match &hit.identified {
        Some(identified) => env.new_local_ref(identified)?,
        None => env.new_local_ref(&hit.view)?,
    };

    let identifier = view_identifier(env, &chosen).filter(|own| !own.is_empty());
    let label = view_label(env, &chosen)
        .or_else(|| view_label(env, &hit.view))
        .map(|label| label.trim().to_owned())
        .filter(|label| !label.is_empty());
    let frame = visible_rect(env, &chosen)?.map_or([0.0; 4], |[from_x, from_y, to_x, to_y]| {
        [
            f64::from(from_x - left) / width,
            f64::from(from_y - top) / height,
            f64::from(to_x - from_x) / width,
            f64::from(to_y - from_y) / height,
        ]
    });
    let mut found = astral_core::app::node_pick::described(identifier, label, hit.path, frame);
    found["kind"] = serde_json::json!(class_name(env, &hit.view));

    Ok(Some(found))
}

pub fn identify_at(env: &mut Env, x: f64, y: f64) -> Result<bool> {
    java::on_main(env, move |env| {
        let found = java::attempt(env, |env| identify(env, x, y)).flatten();
        astral_core::app::node_pick::answered(found);

        Ok(())
    })?;

    Ok(true)
}

const MOTION_DOWN: i32 = 0;
const MOTION_UP: i32 = 1;
const NO_META_STATE: i32 = 0;

fn uptime(env: &mut Env) -> Result<i64> {
    env.call_static_method(
        jni::jni_str!("android/os/SystemClock"),
        jni::jni_str!("uptimeMillis"),
        jni::jni_sig!("()J"),
        &[],
    )?
    .j()
}

fn send_touch(
    env: &mut Env,
    activity: &JObject,
    action: i32,
    down: i64,
    point: (f32, f32),
) -> Result<()> {
    let now = uptime(env)?;
    let event = env
        .call_static_method(
            jni::jni_str!("android/view/MotionEvent"),
            jni::jni_str!("obtain"),
            jni::jni_sig!("(JJIFFI)Landroid/view/MotionEvent;"),
            &[
                JValue::Long(down),
                JValue::Long(now),
                JValue::Int(action),
                JValue::Float(point.0),
                JValue::Float(point.1),
                JValue::Int(NO_META_STATE),
            ],
        )?
        .l()?;
    env.call_method(
        activity,
        jni::jni_str!("dispatchTouchEvent"),
        jni::jni_sig!("(Landroid/view/MotionEvent;)Z"),
        &[JValue::Object(&event)],
    )?;
    env.call_method(&event, jni::jni_str!("recycle"), jni::jni_sig!("()V"), &[])?;

    Ok(())
}

const HOLD_MS: i64 = 700;

fn tap(env: &mut Env, x: f64, y: f64, hold: bool) -> Result<Option<serde_json::Value>> {
    let Some(activity) = activities::main(env)? else {
        return Ok(None);
    };

    let root = screen_geometry::decor_view(env, &activity)?;

    let Some([left, top, right, bottom]) = visible_rect(env, &root)? else {
        return Ok(None);
    };

    let point = (
        left as f32 + (x * f64::from(right - left)) as f32,
        top as f32 + (y * f64::from(bottom - top)) as f32,
    );
    let found = identify(env, x, y)?;
    let down = uptime(env)?;
    send_touch(env, &activity, MOTION_DOWN, down, point)?;

    if hold {
        let activity = java::keep(env, &activity)?;
        java::on_main_after(env, HOLD_MS, move |env| {
            send_touch(env, activity.as_obj(), MOTION_UP, down, point)
        })?;
    } else {
        send_touch(env, &activity, MOTION_UP, down, point)?;
    }

    Ok(found)
}

pub fn tap_at(env: &mut Env, x: f64, y: f64, hold: bool) -> Result<bool> {
    java::on_main(env, move |env| {
        let found = java::attempt(env, |env| tap(env, x, y, hold)).flatten();
        astral_core::app::node_pick::answered(found);

        Ok(())
    })?;

    Ok(true)
}
