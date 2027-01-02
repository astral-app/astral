use std::sync::Mutex;

use crate::runtime::java::GlobalRef;
use astral_core::app;
use astral_core::app::drags;
use astral_core::app::touch_area::Area;
use astral_core::render::tooltip;
use jni::errors::Result;
use jni::objects::{JObject, JValue};
use jni::{Env, JavaVM};

use crate::interface::touch_areas;
use crate::runtime::bridge::log;
use crate::runtime::java;

const BACKGROUND: i32 = 0xFA12_1214_u32 as i32;
const WHITE: i32 = -1;
const COMPLEX_UNIT_SP: i32 = 2;
const TEXT_SIZE: f32 = 14.0;
const MAXIMUM_LINES: i32 = 3;
const GRAVITY_CENTER: i32 = 17;
const GRAVITY_TOP_START: i32 = 48 | 8_388_611;
const MEASURE_UNSPECIFIED: i32 = 0;
const ACTION_DOWN: i32 = 0;
const NOTED_PREFIX: &str = "message.sticker:";
const MAXIMUM_VISITED: usize = 4096;
const ACTION_UP: i32 = 1;
const ACTION_MOVE: i32 = 2;
const ACTION_CANCEL: i32 = 3;
const ACTION_POINTER_UP: i32 = 6;

struct Touch {
    x: f32,
    y: f32,
    activity: java::WeakRef,
}

static LAST_TOUCH: Mutex<Option<Touch>> = Mutex::new(None);
static SHOWN: Mutex<Option<GlobalRef>> = Mutex::new(None);

/// What is under a finger: the innermost identifier, and the node that asked for touches.
#[derive(Default)]
struct Under {
    identifier: Option<String>,
    area: Option<Area>,
}

fn under(env: &mut Env, root: &JObject, x: i32, y: i32, density: f64) -> Result<Under> {
    let view_group = java::framework_class(env, "android/view/ViewGroup")?;
    let bounds = env.new_object(
        jni::jni_str!("android/graphics/Rect"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    let mut pending = vec![env.new_local_ref(root)?];
    let mut visited = 0;
    let mut under = Under::default();

    while let Some(view) = pending.pop() {
        if visited >= MAXIMUM_VISITED {
            break;
        }

        visited += 1;
        let shown = env
            .call_method(&view, jni::jni_str!("isShown"), jni::jni_sig!("()Z"), &[])?
            .z()?;

        if !shown
            || !env
                .call_method(
                    &view,
                    jni::jni_str!("getGlobalVisibleRect"),
                    jni::jni_sig!("(Landroid/graphics/Rect;)Z"),
                    &[JValue::Object(&bounds)],
                )?
                .z()?
            || !env
                .call_method(
                    &bounds,
                    jni::jni_str!("contains"),
                    jni::jni_sig!("(II)Z"),
                    &[JValue::Int(x), JValue::Int(y)],
                )?
                .z()?
        {
            env.delete_local_ref(view);
            continue;
        }

        let node = env
            .call_method(
                &view,
                jni::jni_str!("createAccessibilityNodeInfo"),
                jni::jni_sig!("()Landroid/view/accessibility/AccessibilityNodeInfo;"),
                &[],
            )?
            .l()?;

        if !node.is_null() {
            let name = env
                .call_method(
                    &node,
                    jni::jni_str!("getViewIdResourceName"),
                    jni::jni_sig!("()Ljava/lang/String;"),
                    &[],
                )?
                .l()?;
            let identifier = java::text(env, &name)?;

            if identifier.starts_with(NOTED_PREFIX)
                || astral_core::wire::ids::is_channel_row(&identifier)
            {
                under.identifier = Some(identifier);
                return Ok(under);
            }

            if let Some(area) = touch_areas::area(env, &view, &identifier, density)? {
                under.area = Some(area);
            }

            if !identifier.is_empty() {
                under.identifier = Some(identifier);
            }

            env.delete_local_ref(name);
            env.delete_local_ref(node);
        }

        if env.is_instance_of(&view, &view_group)? {
            let count = env
                .call_method(
                    &view,
                    jni::jni_str!("getChildCount"),
                    jni::jni_sig!("()I"),
                    &[],
                )?
                .i()?;

            for index in 0..count {
                let child = env
                    .call_method(
                        &view,
                        jni::jni_str!("getChildAt"),
                        jni::jni_sig!("(I)Landroid/view/View;"),
                        &[JValue::Int(index)],
                    )?
                    .l()?;

                if !child.is_null() {
                    pending.push(child);
                }
            }
        }

        env.delete_local_ref(view);
    }

    Ok(under)
}

fn note_pressed(env: &mut Env, activity: &JObject, x: f32, y: f32) -> Result<Option<Area>> {
    let window = env
        .call_method(
            activity,
            jni::jni_str!("getWindow"),
            jni::jni_sig!("()Landroid/view/Window;"),
            &[],
        )?
        .l()?;

    if window.is_null() {
        return Ok(None);
    }

    let decor = env
        .call_method(
            &window,
            jni::jni_str!("getDecorView"),
            jni::jni_sig!("()Landroid/view/View;"),
            &[],
        )?
        .l()?;

    if decor.is_null() {
        return Ok(None);
    }

    let density = touch_areas::density(env, activity)?;
    let found = env.with_local_frame(64, |env| under(env, &decor, x as i32, y as i32, density))?;

    if let Some(identifier) = found.identifier {
        unsafe {
            astral_core::wire::ids::astral_wire_note_pressed_identifier(
                identifier.as_ptr(),
                identifier.len(),
            )
        };
    } else {
        astral_core::wire::ids::note_unnamed_press();
    }

    Ok(found.area)
}

fn record_touch(env: &mut Env, chain: &JObject) -> Result<Option<Area>> {
    let event = java::argument(env, chain, 0)?;

    if event.is_null()
        || env
            .call_method(
                &event,
                jni::jni_str!("getActionMasked"),
                jni::jni_sig!("()I"),
                &[],
            )?
            .i()?
            != ACTION_DOWN
    {
        return Ok(None);
    }

    app::note_touch();

    let x = env
        .call_method(&event, jni::jni_str!("getRawX"), jni::jni_sig!("()F"), &[])?
        .f()?;
    let y = env
        .call_method(&event, jni::jni_str!("getRawY"), jni::jni_sig!("()F"), &[])?
        .f()?;
    let activity = java::this_object(env, chain)?;

    *LAST_TOUCH
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Touch {
        x,
        y,
        activity: java::watch(env, &activity)?,
    });

    note_pressed(env, &activity, x, y)
}

/// Notes the touch and tells whether it belongs to an addon's touch area.
fn takes_touch(env: &mut Env, chain: &JObject) -> Result<bool> {
    let area = record_touch(env, chain)?;
    let event = java::argument(env, chain, 0)?;
    let activity = java::this_object(env, chain)?;

    touch_areas::takes(env, &activity, &event, area)
}

fn lifted_finger(env: &mut Env, event: &JObject) -> Result<i32> {
    env.call_method(
        event,
        jni::jni_str!("getActionIndex"),
        jni::jni_sig!("()I"),
        &[],
    )?
    .i()
}

/// Hands the touch to a held node that is being dragged, and answers whether Discord should not see it.
fn follow_drag(env: &mut Env, chain: &JObject) -> Result<bool> {
    let event = java::argument(env, chain, 0)?;

    if event.is_null() {
        return Ok(false);
    }

    let action = env
        .call_method(
            &event,
            jni::jni_str!("getActionMasked"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?;

    let touch = match action {
        ACTION_DOWN => drags::Touch::Down,
        ACTION_MOVE if !drags::is_dragging() => return Ok(false),
        ACTION_MOVE => {
            let x = env
                .call_method(&event, jni::jni_str!("getRawX"), jni::jni_sig!("()F"), &[])?
                .f()?;
            let y = env
                .call_method(&event, jni::jni_str!("getRawY"), jni::jni_sig!("()F"), &[])?
                .f()?;
            let activity = java::this_object(env, chain)?;
            let (density, _) = density_and_width(env, &activity)?;
            drags::Touch::Moved([x / density, y / density])
        }
        ACTION_UP => drags::Touch::Up,
        // The finger that came down first is the first of the event until it lifts, and `getRawY` reads that one.
        ACTION_POINTER_UP if lifted_finger(env, &event)? == 0 => drags::Touch::Up,
        ACTION_CANCEL => drags::Touch::Cancelled,
        _ => return Ok(false),
    };

    let is_dragging = drags::touched(touch);

    if is_dragging && touch == drags::Touch::Up {
        env.call_method(
            &event,
            jni::jni_str!("setAction"),
            jni::jni_sig!("(I)V"),
            &[JValue::Int(ACTION_CANCEL)],
        )?;
    }

    Ok(is_dragging && matches!(touch, drags::Touch::Moved(_)))
}

pub fn watch_touches(env: &mut Env) -> Result<()> {
    let activity = env.find_class(jni::jni_str!("android/app/Activity"))?;
    let motion_event = env.find_class(jni::jni_str!("android/view/MotionEvent"))?;
    let dispatch = java::declared_method(env, &activity, "dispatchTouchEvent", &[&motion_event])?;
    java::hook(env, &dispatch, |env, chain| {
        match takes_touch(env, chain) {
            Ok(true) => return java::boxed_bool(env, true),
            Ok(false) => {}
            Err(error) => java::log_failure(env, "note the pressed node", Err(error)),
        }

        match follow_drag(env, chain) {
            Ok(true) => return java::boxed_bool(env, true),
            Ok(false) => {}
            Err(error) => java::log_failure(env, "follow a dragged node", Err(error)),
        }

        java::proceed(env, chain)
    })
}

fn density_and_width(env: &mut Env, activity: &JObject) -> Result<(f32, i32)> {
    let resources = env
        .call_method(
            activity,
            jni::jni_str!("getResources"),
            jni::jni_sig!("()Landroid/content/res/Resources;"),
            &[],
        )?
        .l()?;
    let metrics = env
        .call_method(
            &resources,
            jni::jni_str!("getDisplayMetrics"),
            jni::jni_sig!("()Landroid/util/DisplayMetrics;"),
            &[],
        )?
        .l()?;
    let density = env
        .get_field(&metrics, jni::jni_str!("density"), jni::jni_sig!("F"))?
        .f()?;
    let width = env
        .get_field(&metrics, jni::jni_str!("widthPixels"), jni::jni_sig!("I"))?
        .i()?;
    Ok((density, width))
}

fn safe_top(env: &mut Env, decor: &JObject) -> Result<i32> {
    let insets = env
        .call_method(
            decor,
            jni::jni_str!("getRootWindowInsets"),
            jni::jni_sig!("()Landroid/view/WindowInsets;"),
            &[],
        )?
        .l()?;

    if insets.is_null() {
        return Ok(0);
    }

    env.call_method(
        &insets,
        jni::jni_str!("getSystemWindowInsetTop"),
        jni::jni_sig!("()I"),
        &[],
    )?
    .i()
}

fn label<'local>(
    env: &mut Env<'local>,
    activity: &JObject,
    text: &str,
    density: f32,
) -> Result<JObject<'local>> {
    let label = env.new_object(
        jni::jni_str!("android/widget/TextView"),
        jni::jni_sig!("(Landroid/content/Context;)V"),
        &[JValue::Object(activity)],
    )?;
    let text = env.new_string(text)?;
    env.call_method(
        &label,
        jni::jni_str!("setText"),
        jni::jni_sig!("(Ljava/lang/CharSequence;)V"),
        &[JValue::Object(&text)],
    )?;
    env.call_method(
        &label,
        jni::jni_str!("setTextColor"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(WHITE)],
    )?;
    env.call_method(
        &label,
        jni::jni_str!("setTextSize"),
        jni::jni_sig!("(IF)V"),
        &[JValue::Int(COMPLEX_UNIT_SP), JValue::Float(TEXT_SIZE)],
    )?;
    let paint = env
        .call_method(
            &label,
            jni::jni_str!("getPaint"),
            jni::jni_sig!("()Landroid/text/TextPaint;"),
            &[],
        )?
        .l()?;
    env.call_method(
        &paint,
        jni::jni_str!("setFakeBoldText"),
        jni::jni_sig!("(Z)V"),
        &[JValue::Bool(true)],
    )?;
    env.call_method(
        &label,
        jni::jni_str!("setMaxLines"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(MAXIMUM_LINES)],
    )?;
    env.call_method(
        &label,
        jni::jni_str!("setMaxWidth"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(
            (tooltip::MAX_TEXT_WIDTH as f32 * density) as i32,
        )],
    )?;
    env.call_method(
        &label,
        jni::jni_str!("setGravity"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(GRAVITY_CENTER)],
    )?;
    let background = env.new_object(
        jni::jni_str!("android/graphics/drawable/GradientDrawable"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    env.call_method(
        &background,
        jni::jni_str!("setColor"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(BACKGROUND)],
    )?;
    env.call_method(
        &background,
        jni::jni_str!("setCornerRadius"),
        jni::jni_sig!("(F)V"),
        &[JValue::Float(tooltip::RADIUS as f32 * density)],
    )?;
    env.call_method(
        &label,
        jni::jni_str!("setBackground"),
        jni::jni_sig!("(Landroid/graphics/drawable/Drawable;)V"),
        &[JValue::Object(&background)],
    )?;
    env.call_method(
        &label,
        jni::jni_str!("measure"),
        jni::jni_sig!("(II)V"),
        &[
            JValue::Int(MEASURE_UNSPECIFIED),
            JValue::Int(MEASURE_UNSPECIFIED),
        ],
    )?;
    Ok(label)
}

fn dismiss_shown(env: &mut Env) -> Result<()> {
    let shown = SHOWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();

    if let Some(popup) = shown {
        env.call_method(
            popup.as_obj(),
            jni::jni_str!("dismiss"),
            jni::jni_sig!("()V"),
            &[],
        )?;
    }

    Ok(())
}

fn dismiss_if_shown(env: &mut Env, popup: &GlobalRef) -> Result<()> {
    let mut shown = SHOWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    let same = match shown.as_ref() {
        Some(current) => env.is_same_object(current.as_obj(), popup.as_obj())?,
        None => false,
    };

    if same {
        *shown = None;
        drop(shown);
        env.call_method(
            popup.as_obj(),
            jni::jni_str!("dismiss"),
            jni::jni_sig!("()V"),
            &[],
        )?;
    }

    Ok(())
}

fn show_now(env: &mut Env, text: &str) -> Result<()> {
    let touch = LAST_TOUCH
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .map(|touch| (touch.x, touch.y, touch.activity.clone()));

    let Some((x, y, weak)) = touch else {
        return Ok(());
    };

    let Some(activity) = weak.upgrade_local(env)? else {
        return Ok(());
    };

    if env
        .call_method(
            &activity,
            jni::jni_str!("isFinishing"),
            jni::jni_sig!("()Z"),
            &[],
        )?
        .z()?
    {
        return Ok(());
    }

    dismiss_shown(env)?;
    let (density, screen) = density_and_width(env, &activity)?;
    let density_f64 = f64::from(density);
    let label = label(env, &activity, text, density)?;
    let measured_width = env
        .call_method(
            &label,
            jni::jni_str!("getMeasuredWidth"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?;
    let measured_height = env
        .call_method(
            &label,
            jni::jni_str!("getMeasuredHeight"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?;
    let window = env
        .call_method(
            &activity,
            jni::jni_str!("getWindow"),
            jni::jni_sig!("()Landroid/view/Window;"),
            &[],
        )?
        .l()?;
    let decor = env
        .call_method(
            &window,
            jni::jni_str!("getDecorView"),
            jni::jni_sig!("()Landroid/view/View;"),
            &[],
        )?
        .l()?;
    let top = safe_top(env, &decor)?;
    let (body_width, body_height) = tooltip::body_size(
        f64::from(measured_width) / density_f64,
        f64::from(measured_height) / density_f64,
    );
    let placed = tooltip::place(
        tooltip::touch_anchor(f64::from(x) / density_f64, f64::from(y) / density_f64),
        body_width,
        body_height,
        f64::from(screen) / density_f64,
        f64::from(top) / density_f64,
    );
    let pixels = |points: f64| (points * density_f64) as i32;
    let (padding_x, padding_y) = (pixels(tooltip::PADDING_X), pixels(tooltip::PADDING_Y));
    env.call_method(
        &label,
        jni::jni_str!("setPadding"),
        jni::jni_sig!("(IIII)V"),
        &[
            JValue::Int(padding_x),
            JValue::Int(padding_y),
            JValue::Int(padding_x),
            JValue::Int(padding_y),
        ],
    )?;

    let body_top = if placed.below {
        tooltip::ARROW_HEIGHT
    } else {
        0.0
    };

    let popup = env.new_object(
        jni::jni_str!("android/widget/PopupWindow"),
        jni::jni_sig!("(Landroid/view/View;IIZ)V"),
        &[
            JValue::Object(&label),
            JValue::Int(pixels(placed.width)),
            JValue::Int(pixels(placed.height - tooltip::ARROW_HEIGHT)),
            JValue::Bool(false),
        ],
    )?;
    env.call_method(
        &popup,
        jni::jni_str!("setTouchable"),
        jni::jni_sig!("(Z)V"),
        &[JValue::Bool(false)],
    )?;
    let animation = env
        .get_static_field(
            jni::jni_str!("android/R$style"),
            jni::jni_str!("Animation_Toast"),
            jni::jni_sig!("I"),
        )?
        .i()?;
    env.call_method(
        &popup,
        jni::jni_str!("setAnimationStyle"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(animation)],
    )?;
    env.call_method(
        &popup,
        jni::jni_str!("showAtLocation"),
        jni::jni_sig!("(Landroid/view/View;III)V"),
        &[
            JValue::Object(&decor),
            JValue::Int(GRAVITY_TOP_START),
            JValue::Int(pixels(placed.x)),
            JValue::Int(pixels(placed.y + body_top)),
        ],
    )?;
    let popup = java::keep(env, &popup)?;
    *SHOWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(popup.clone());
    java::on_main_after(env, i64::from(tooltip::VISIBLE_MS), move |env| {
        dismiss_if_shown(env, &popup)
    })
}

pub fn show(vm: &JavaVM, text: String) -> bool {
    java::attached(vm, |env| {
        let posted = java::on_main(env, move |env| show_now(env, &text));

        match posted {
            Ok(()) => true,
            Err(error) => {
                let described = java::describe_failure(env, &error);
                log(&format!("Failed to show a tooltip: {described}"));
                false
            }
        }
    })
    .unwrap_or(false)
}
