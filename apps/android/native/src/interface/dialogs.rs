use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::runtime::java::GlobalRef;
use astral_core::app;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JObjectArray, JValue};

use crate::{interface::screen_geometry, launch::activities, runtime::bitmaps, runtime::java};

const NO_DATE: i64 = i64::MIN;
const IMAGE_SIDE_DP: f32 = 160.0;
const IMAGE_LIMIT: u64 = 8 * 1024 * 1024;
const GRAVITY_CENTER: i32 = 17;
const CALENDAR_YEAR: i32 = 1;
const CALENDAR_MONTH: i32 = 2;
const CALENDAR_DAY: i32 = 5;
const CALENDAR_HOUR: i32 = 11;
const CALENDAR_MINUTE: i32 = 12;
const INPUT_TEXT: i32 = 0x1;
const INPUT_CAP_SENTENCES: i32 = 0x4000;
const INPUT_MULTI_LINE: i32 = 0x20000;
const INPUT_NO_SUGGESTIONS: i32 = 0x80000;
const EDITOR_MIN_LINES: i32 = 5;
const EDITOR_MAX_LINES: i32 = 12;
const CLICK_LISTENER: &str = "android/content/DialogInterface$OnClickListener";
const DISMISS_LISTENER: &str = "android/content/DialogInterface$OnDismissListener";
const CANCEL_LISTENER: &str = "android/content/DialogInterface$OnCancelListener";

pub struct ConfirmText {
    pub title: String,
    pub message: String,
    pub confirm: String,
    pub cancel: String,
    pub image: String,
}

fn spec_text(spec: &serde_json::Value, field: &str, fallback: &str) -> String {
    spec[field]
        .as_str()
        .filter(|text| !text.is_empty())
        .unwrap_or(fallback)
        .to_owned()
}

impl ConfirmText {
    pub fn from_spec(spec: &str) -> ConfirmText {
        let spec: serde_json::Value = serde_json::from_str(spec).unwrap_or_default();
        let details = spec["details"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|detail| detail["text"].as_str())
            .filter(|text| !text.is_empty())
            .map(|text| format!("\u{2022} {text}"))
            .collect::<Vec<_>>()
            .join("\n");
        let message = [
            spec_text(&spec, "subtitle", ""),
            spec_text(&spec, "message", ""),
            details,
        ]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");

        ConfirmText {
            title: spec_text(&spec, "title", ""),
            message,
            confirm: spec_text(&spec, "confirm", "OK"),
            cancel: spec_text(&spec, "cancel", "Cancel"),
            image: spec_text(&spec, "image", ""),
        }
    }
}

pub struct DateSpec {
    pub title: String,
    pub mode: String,
    pub initial: i64,
    pub minimum: i64,
    pub maximum: i64,
}

impl DateSpec {
    pub fn from_spec(spec: &str) -> DateSpec {
        let spec: serde_json::Value = serde_json::from_str(spec).unwrap_or_default();
        let moment = |field: &str| spec[field].as_i64().unwrap_or(NO_DATE);

        DateSpec {
            title: spec_text(&spec, "title", ""),
            mode: spec_text(&spec, "mode", "date"),
            initial: moment("initial"),
            minimum: moment("minimum"),
            maximum: moment("maximum"),
        }
    }
}

fn once<T: Send + 'static>(
    answer: impl Fn(T) + Send + Sync + 'static,
) -> Arc<dyn Fn(T) + Send + Sync> {
    let answered = AtomicBool::new(false);

    Arc::new(move |value| {
        if !answered.swap(true, Ordering::SeqCst) {
            answer(value);
        }
    })
}

pub fn listener<'local>(
    env: &mut Env<'local>,
    interface: &'static str,
    action: impl for<'any> Fn(&mut Env<'any>, &JObjectArray<'any>) -> Result<()> + Send + Sync + 'static,
) -> Result<JObject<'local>> {
    let class = java::framework_class(env, interface)?;

    java::proxy(
        env,
        &class,
        Arc::new(move |env, invocation| {
            action(env, &invocation.arguments)?;
            Ok(JObject::null())
        }),
    )
}

pub fn simple_listener<'local>(
    env: &mut Env<'local>,
    interface: &'static str,
    action: impl Fn() + Send + Sync + 'static,
) -> Result<JObject<'local>> {
    listener(env, interface, move |_, _| {
        action();
        Ok(())
    })
}

fn int_argument(env: &mut Env, arguments: &JObjectArray, index: i32) -> Result<i32> {
    let boxed = java::element(env, arguments, index)?;

    env.call_method(&boxed, jni::jni_str!("intValue"), jni::jni_sig!("()I"), &[])?
        .i()
}

fn char_sequence<'local>(env: &mut Env<'local>, text: &str) -> Result<JObject<'local>> {
    Ok(JObject::from(env.new_string(text)?))
}

pub fn builder<'local>(env: &mut Env<'local>, activity: &JObject) -> Result<JObject<'local>> {
    env.new_object(
        jni::jni_str!("android/app/AlertDialog$Builder"),
        jni::jni_sig!("(Landroid/content/Context;)V"),
        &[JValue::Object(activity)],
    )
}

pub fn set_text(env: &mut Env, builder: &JObject, setter: &str, text: &str) -> Result<()> {
    let text = char_sequence(env, text)?;
    env.call_method(
        builder,
        crate::runtime::java::name(setter),
        jni::jni_sig!("(Ljava/lang/CharSequence;)Landroid/app/AlertDialog$Builder;"),
        &[JValue::Object(&text)],
    )?;

    Ok(())
}

pub fn button(
    env: &mut Env,
    builder: &JObject,
    setter: &str,
    label: &str,
    action: impl for<'any> Fn(&mut Env<'any>) + Send + Sync + 'static,
) -> Result<()> {
    let label = char_sequence(env, label)?;
    let listener = listener(env, CLICK_LISTENER, move |env, _| {
        action(env);
        Ok(())
    })?;
    env.call_method(
        builder,
        crate::runtime::java::name(setter),
        jni::jni_sig!("(Ljava/lang/CharSequence;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;"),
        &[JValue::Object(&label), JValue::Object(&listener)],
    )?;

    Ok(())
}

fn on_builder(
    env: &mut Env,
    builder: &JObject,
    setter: &str,
    interface: &'static str,
    action: impl Fn() + Send + Sync + 'static,
) -> Result<()> {
    let listener = simple_listener(env, interface, action)?;
    let signature = format!("(L{interface};)Landroid/app/AlertDialog$Builder;");
    env.call_method(
        builder,
        crate::runtime::java::name(setter),
        &crate::runtime::java::signature(signature)?.method_signature(),
        &[JValue::Object(&listener)],
    )?;

    Ok(())
}

pub fn on_dialog(
    env: &mut Env,
    dialog: &JObject,
    setter: &str,
    interface: &'static str,
    action: impl Fn() + Send + Sync + 'static,
) -> Result<()> {
    let listener = simple_listener(env, interface, action)?;
    let signature = format!("(L{interface};)V");
    env.call_method(
        dialog,
        crate::runtime::java::name(setter),
        &crate::runtime::java::signature(signature)?.method_signature(),
        &[JValue::Object(&listener)],
    )?;

    Ok(())
}

pub fn set_view(env: &mut Env, builder: &JObject, view: &JObject) -> Result<()> {
    env.call_method(
        builder,
        jni::jni_str!("setView"),
        jni::jni_sig!("(Landroid/view/View;)Landroid/app/AlertDialog$Builder;"),
        &[JValue::Object(view)],
    )?;

    Ok(())
}

pub fn show(env: &mut Env, builder: &JObject) -> Result<()> {
    env.call_method(
        builder,
        jni::jni_str!("show"),
        jni::jni_sig!("()Landroid/app/AlertDialog;"),
        &[],
    )?;

    Ok(())
}

pub fn alert(env: &mut Env, title: String, message: String) -> Result<()> {
    java::on_main(env, move |env| {
        let Some(activity) = activities::usable_main(env)? else {
            return Ok(());
        };

        let builder = builder(env, &activity)?;
        set_text(env, &builder, "setTitle", &title)?;
        set_text(env, &builder, "setMessage", &message)?;
        let ok = char_sequence(env, "OK")?;
        env.call_method(
            &builder,
            jni::jni_str!("setPositiveButton"),
            jni::jni_sig!("(Ljava/lang/CharSequence;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;"),
            &[JValue::Object(&ok), JValue::Object(&JObject::null())],
        )?;
        show(env, &builder)
    })
}

fn load_image(vm: jni::JavaVM, view: GlobalRef, address: String) {
    std::thread::spawn(move || {
        let Some(bytes) = astral_core::network::http::fetch_https(&address, IMAGE_LIMIT) else {
            return;
        };

        let _ = java::attached(&vm, |env| {
            let shown = java::on_main(env, move |env| {
                let Some(bitmap) = bitmaps::decode_for_screen(env, &bytes)? else {
                    return Ok(());
                };

                env.call_method(
                    view.as_obj(),
                    jni::jni_str!("setImageBitmap"),
                    jni::jni_sig!("(Landroid/graphics/Bitmap;)V"),
                    &[JValue::Object(&bitmap)],
                )?;
                Ok(())
            });
            java::log_failure(env, "show the confirm image", shown);
        });
    });
}

fn confirm_image<'local>(
    env: &mut Env<'local>,
    activity: &JObject,
    address: String,
) -> Result<JObject<'local>> {
    let density = screen_geometry::density(env, activity)?;
    let side = (IMAGE_SIDE_DP * density) as i32;
    let image = env.new_object(
        jni::jni_str!("android/widget/ImageView"),
        jni::jni_sig!("(Landroid/content/Context;)V"),
        &[JValue::Object(activity)],
    )?;
    let fit = env
        .get_static_field(
            jni::jni_str!("android/widget/ImageView$ScaleType"),
            jni::jni_str!("FIT_CENTER"),
            jni::jni_sig!("Landroid/widget/ImageView$ScaleType;"),
        )?
        .l()?;
    env.call_method(
        &image,
        jni::jni_str!("setScaleType"),
        jni::jni_sig!("(Landroid/widget/ImageView$ScaleType;)V"),
        &[JValue::Object(&fit)],
    )?;
    let parameters = env.new_object(
        jni::jni_str!("android/widget/LinearLayout$LayoutParams"),
        jni::jni_sig!("(II)V"),
        &[JValue::Int(side), JValue::Int(side)],
    )?;
    env.call_method(
        &image,
        jni::jni_str!("setLayoutParams"),
        jni::jni_sig!("(Landroid/view/ViewGroup$LayoutParams;)V"),
        &[JValue::Object(&parameters)],
    )?;
    let layout = env.new_object(
        jni::jni_str!("android/widget/LinearLayout"),
        jni::jni_sig!("(Landroid/content/Context;)V"),
        &[JValue::Object(activity)],
    )?;
    env.call_method(
        &layout,
        jni::jni_str!("setGravity"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(GRAVITY_CENTER)],
    )?;
    env.call_method(
        &layout,
        jni::jni_str!("setPadding"),
        jni::jni_sig!("(IIII)V"),
        &[
            JValue::Int(0),
            JValue::Int(side / 8),
            JValue::Int(0),
            JValue::Int(0),
        ],
    )?;
    env.call_method(
        &layout,
        jni::jni_str!("addView"),
        jni::jni_sig!("(Landroid/view/View;)V"),
        &[JValue::Object(&image)],
    )?;
    load_image(env.get_java_vm()?, java::keep(env, &image)?, address);

    Ok(layout)
}

pub fn confirm(env: &mut Env, request: u64, text: ConfirmText) -> Result<()> {
    java::on_main(env, move |env| {
        let Some(activity) = activities::usable_main(env)? else {
            app::complete_confirm(request, false);
            return Ok(());
        };

        let answer = once(move |accepted| app::complete_confirm(request, accepted));
        let builder = builder(env, &activity)?;
        set_text(env, &builder, "setTitle", &text.title)?;
        let accept = answer.clone();
        button(
            env,
            &builder,
            "setPositiveButton",
            &text.confirm,
            move |_| accept(true),
        )?;
        let decline = answer.clone();
        button(
            env,
            &builder,
            "setNegativeButton",
            &text.cancel,
            move |_| decline(false),
        )?;
        let dismissed = answer;
        on_builder(
            env,
            &builder,
            "setOnDismissListener",
            DISMISS_LISTENER,
            move || dismissed(false),
        )?;

        if !text.message.is_empty() {
            set_text(env, &builder, "setMessage", &text.message)?;
        }

        if !text.image.is_empty() {
            let image = confirm_image(env, &activity, text.image)?;
            set_view(env, &builder, &image)?;
        }

        show(env, &builder)
    })
}

fn calendar_field(env: &mut Env, calendar: &JObject, field: i32) -> Result<i32> {
    env.call_method(
        calendar,
        jni::jni_str!("get"),
        jni::jni_sig!("(I)I"),
        &[JValue::Int(field)],
    )?
    .i()
}

fn calendar_set(env: &mut Env, calendar: &JObject, field: i32, value: i32) -> Result<()> {
    env.call_method(
        calendar,
        jni::jni_str!("set"),
        jni::jni_sig!("(II)V"),
        &[JValue::Int(field), JValue::Int(value)],
    )?;

    Ok(())
}

fn calendar_millis(env: &mut Env, calendar: &JObject) -> Result<i64> {
    env.call_method(
        calendar,
        jni::jni_str!("getTimeInMillis"),
        jni::jni_sig!("()J"),
        &[],
    )?
    .j()
}

type DateAnswer = Arc<dyn Fn(Option<i64>) + Send + Sync>;

fn pick_time(
    env: &mut Env,
    activity: &JObject,
    calendar: &GlobalRef,
    answer: DateAnswer,
) -> Result<()> {
    let hour = calendar_field(env, calendar.as_obj(), CALENDAR_HOUR)?;
    let minute = calendar_field(env, calendar.as_obj(), CALENDAR_MINUTE)?;
    let wide = env
        .call_static_method(
            jni::jni_str!("android/text/format/DateFormat"),
            jni::jni_str!("is24HourFormat"),
            jni::jni_sig!("(Landroid/content/Context;)Z"),
            &[JValue::Object(activity)],
        )?
        .z()?;
    let chosen = answer.clone();
    let picked_calendar = calendar.clone();
    let set = listener(
        env,
        "android/app/TimePickerDialog$OnTimeSetListener",
        move |env, arguments| {
            let hour = int_argument(env, arguments, 1)?;
            let minute = int_argument(env, arguments, 2)?;
            calendar_set(env, picked_calendar.as_obj(), CALENDAR_HOUR, hour)?;
            calendar_set(env, picked_calendar.as_obj(), CALENDAR_MINUTE, minute)?;
            chosen(Some(calendar_millis(env, picked_calendar.as_obj())?));
            Ok(())
        },
    )?;
    let dialog = env.new_object(
        jni::jni_str!("android/app/TimePickerDialog"),
        jni::jni_sig!(
            "(Landroid/content/Context;Landroid/app/TimePickerDialog$OnTimeSetListener;IIZ)V"
        ),
        &[
            JValue::Object(activity),
            JValue::Object(&set),
            JValue::Int(hour),
            JValue::Int(minute),
            JValue::Bool(wide),
        ],
    )?;
    on_dialog(
        env,
        &dialog,
        "setOnCancelListener",
        CANCEL_LISTENER,
        move || answer(None),
    )?;
    env.call_method(&dialog, jni::jni_str!("show"), jni::jni_sig!("()V"), &[])?;

    Ok(())
}

fn show_date_picker(
    env: &mut Env,
    activity: &JObject,
    spec: &DateSpec,
    request: u64,
) -> Result<()> {
    let answer: DateAnswer = once(move |picked: Option<i64>| app::complete_date(request, picked));
    let calendar = env
        .call_static_method(
            jni::jni_str!("java/util/Calendar"),
            jni::jni_str!("getInstance"),
            jni::jni_sig!("()Ljava/util/Calendar;"),
            &[],
        )?
        .l()?;

    if spec.initial != NO_DATE {
        env.call_method(
            &calendar,
            jni::jni_str!("setTimeInMillis"),
            jni::jni_sig!("(J)V"),
            &[JValue::Long(spec.initial)],
        )?;
    }

    let calendar = java::keep(env, &calendar)?;

    if spec.mode == "time" {
        return pick_time(env, activity, &calendar, answer);
    }

    let year = calendar_field(env, calendar.as_obj(), CALENDAR_YEAR)?;
    let month = calendar_field(env, calendar.as_obj(), CALENDAR_MONTH)?;
    let day = calendar_field(env, calendar.as_obj(), CALENDAR_DAY)?;
    let with_time = spec.mode == "datetime";
    let chosen = answer.clone();
    let picked_calendar = calendar.clone();
    let owner = java::keep(env, activity)?;
    let set = listener(
        env,
        "android/app/DatePickerDialog$OnDateSetListener",
        move |env, arguments| {
            let year = int_argument(env, arguments, 1)?;
            let month = int_argument(env, arguments, 2)?;
            let day = int_argument(env, arguments, 3)?;
            env.call_method(
                picked_calendar.as_obj(),
                jni::jni_str!("set"),
                jni::jni_sig!("(III)V"),
                &[JValue::Int(year), JValue::Int(month), JValue::Int(day)],
            )?;

            if with_time {
                return pick_time(env, owner.as_obj(), &picked_calendar, chosen.clone());
            }

            chosen(Some(calendar_millis(env, picked_calendar.as_obj())?));
            Ok(())
        },
    )?;
    let dialog = env.new_object(
        jni::jni_str!("android/app/DatePickerDialog"),
        jni::jni_sig!(
            "(Landroid/content/Context;Landroid/app/DatePickerDialog$OnDateSetListener;III)V"
        ),
        &[
            JValue::Object(activity),
            JValue::Object(&set),
            JValue::Int(year),
            JValue::Int(month),
            JValue::Int(day),
        ],
    )?;
    let picker = env
        .call_method(
            &dialog,
            jni::jni_str!("getDatePicker"),
            jni::jni_sig!("()Landroid/widget/DatePicker;"),
            &[],
        )?
        .l()?;

    if spec.minimum != NO_DATE {
        env.call_method(
            &picker,
            jni::jni_str!("setMinDate"),
            jni::jni_sig!("(J)V"),
            &[JValue::Long(spec.minimum)],
        )?;
    }

    if spec.maximum != NO_DATE {
        env.call_method(
            &picker,
            jni::jni_str!("setMaxDate"),
            jni::jni_sig!("(J)V"),
            &[JValue::Long(spec.maximum)],
        )?;
    }

    if !spec.title.is_empty() {
        let title = char_sequence(env, &spec.title)?;
        env.call_method(
            &dialog,
            jni::jni_str!("setTitle"),
            jni::jni_sig!("(Ljava/lang/CharSequence;)V"),
            &[JValue::Object(&title)],
        )?;
    }

    on_dialog(
        env,
        &dialog,
        "setOnCancelListener",
        CANCEL_LISTENER,
        move || answer(None),
    )?;
    env.call_method(&dialog, jni::jni_str!("show"), jni::jni_sig!("()V"), &[])?;

    Ok(())
}

pub fn pick_date(env: &mut Env, request: u64, spec: DateSpec) -> Result<()> {
    java::on_main(env, move |env| match activities::usable_main(env)? {
        Some(activity) => show_date_picker(env, &activity, &spec, request),
        None => {
            app::complete_date(request, None);
            Ok(())
        }
    })
}

fn utf16(env: &mut Env, sequence: &JObject) -> Result<Vec<u16>> {
    if sequence.is_null() {
        return Ok(Vec::new());
    }

    let text = env
        .call_method(
            sequence,
            jni::jni_str!("toString"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    Ok(java::text(env, &text)?.encode_utf16().collect())
}

fn slice(units: &[u16], start: i32, end: i32) -> &[u16] {
    let start = usize::try_from(start).unwrap_or(0).min(units.len());
    let end = usize::try_from(end).unwrap_or(0).clamp(start, units.len());

    &units[start..end]
}

fn byte_limit<'local>(env: &mut Env<'local>, maximum: usize) -> Result<JObject<'local>> {
    let class = java::framework_class(env, "android/text/InputFilter")?;

    java::proxy(
        env,
        &class,
        Arc::new(move |env, invocation| {
            let arguments = &invocation.arguments;
            let source = java::element(env, arguments, 0)?;
            let start = int_argument(env, arguments, 1)?;
            let end = int_argument(env, arguments, 2)?;
            let destination = java::element(env, arguments, 3)?;
            let replace_start = int_argument(env, arguments, 4)?;
            let replace_end = int_argument(env, arguments, 5)?;
            let source = utf16(env, &source)?;
            let destination = utf16(env, &destination)?;
            let length = destination.len() as i32;
            let next: Vec<u16> = [
                slice(&destination, 0, replace_start),
                slice(&source, start, end),
                slice(&destination, replace_end, length),
            ]
            .concat();

            if String::from_utf16_lossy(&next).len() <= maximum {
                Ok(JObject::null())
            } else {
                Ok(JObject::from(env.new_string("")?))
            }
        }),
    )
}

fn input_type(verbatim: bool) -> i32 {
    if verbatim {
        INPUT_TEXT | INPUT_MULTI_LINE | INPUT_NO_SUGGESTIONS
    } else {
        INPUT_TEXT | INPUT_MULTI_LINE | INPUT_CAP_SENTENCES
    }
}

fn monospace(env: &mut Env, editor: &JObject) -> Result<()> {
    let typeface = env
        .get_static_field(
            jni::jni_str!("android/graphics/Typeface"),
            jni::jni_str!("MONOSPACE"),
            jni::jni_sig!("Landroid/graphics/Typeface;"),
        )?
        .l()?;
    env.call_method(
        editor,
        jni::jni_str!("setTypeface"),
        jni::jni_sig!("(Landroid/graphics/Typeface;)V"),
        &[JValue::Object(&typeface)],
    )?;

    Ok(())
}

fn editor<'local>(
    env: &mut Env<'local>,
    activity: &JObject,
    value: &str,
    maximum: usize,
    verbatim: bool,
) -> Result<JObject<'local>> {
    let editor = env.new_object(
        jni::jni_str!("android/widget/EditText"),
        jni::jni_sig!("(Landroid/content/Context;)V"),
        &[JValue::Object(activity)],
    )?;
    let value = char_sequence(env, value)?;
    env.call_method(
        &editor,
        jni::jni_str!("setText"),
        jni::jni_sig!("(Ljava/lang/CharSequence;)V"),
        &[JValue::Object(&value)],
    )?;
    let length = env
        .call_method(&value, jni::jni_str!("length"), jni::jni_sig!("()I"), &[])?
        .i()?;
    env.call_method(
        &editor,
        jni::jni_str!("setSelection"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(length)],
    )?;
    env.call_method(
        &editor,
        jni::jni_str!("setInputType"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(input_type(verbatim))],
    )?;

    if verbatim {
        monospace(env, &editor)?;
    }

    env.call_method(
        &editor,
        jni::jni_str!("setMinLines"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(EDITOR_MIN_LINES)],
    )?;
    env.call_method(
        &editor,
        jni::jni_str!("setMaxLines"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(EDITOR_MAX_LINES)],
    )?;
    let filter = byte_limit(env, maximum)?;
    let filter_class = java::framework_class(env, "android/text/InputFilter")?;
    let filters = env.new_object_array(1, &filter_class, &filter)?;
    env.call_method(
        &editor,
        jni::jni_str!("setFilters"),
        jni::jni_sig!("([Landroid/text/InputFilter;)V"),
        &[JValue::Object(&filters)],
    )?;

    Ok(editor)
}

fn editor_text(env: &mut Env, editor: &JObject) -> Result<String> {
    let editable = env
        .call_method(
            editor,
            jni::jni_str!("getText"),
            jni::jni_sig!("()Landroid/text/Editable;"),
            &[],
        )?
        .l()?;
    let text = env
        .call_method(
            &editable,
            jni::jni_str!("toString"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    java::text(env, &text)
}

pub fn edit_text(
    env: &mut Env,
    request: u64,
    title: String,
    value: String,
    maximum: i32,
    verbatim: bool,
) -> Result<()> {
    java::on_main(env, move |env| {
        let Some(activity) = activities::usable_main(env)? else {
            app::complete_text_edit(request, None);
            return Ok(());
        };

        let answer = once(move |edited: Option<String>| app::complete_text_edit(request, edited));
        let field = editor(
            env,
            &activity,
            &value,
            usize::try_from(maximum).unwrap_or(0),
            verbatim,
        )?;
        let held = java::keep(env, &field)?;
        let builder = builder(env, &activity)?;
        set_text(env, &builder, "setTitle", &title)?;
        set_view(env, &builder, &field)?;
        let cancel = answer.clone();
        button(env, &builder, "setNegativeButton", "Cancel", move |_| {
            cancel(None)
        })?;
        let save = answer.clone();
        button(env, &builder, "setPositiveButton", "Save", move |env| {
            let edited = java::attempt(env, |env| editor_text(env, held.as_obj()));
            save(edited);
        })?;
        on_builder(
            env,
            &builder,
            "setOnCancelListener",
            CANCEL_LISTENER,
            move || answer(None),
        )?;
        show(env, &builder)
    })
}
