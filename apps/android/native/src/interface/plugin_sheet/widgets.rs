use std::sync::Arc;

use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use crate::{interface::dialogs, runtime::java};

pub const MATCH_PARENT: i32 = -1;
pub const WRAP_CONTENT: i32 = -2;
pub const VISIBLE: i32 = 0;
pub const GONE: i32 = 8;
pub const HORIZONTAL: i32 = 0;
pub const VERTICAL: i32 = 1;
pub const GRAVITY_CENTER_HORIZONTAL: i32 = 1;
pub const GRAVITY_CENTER_VERTICAL: i32 = 16;
pub const GRAVITY_CENTER: i32 = 17;
pub const GRAVITY_TOP: i32 = 48;
pub const GRAVITY_BOTTOM: i32 = 80;
pub const GRAVITY_START: i32 = 0x0080_0003;
pub const GRAVITY_END: i32 = 0x0080_0005;
const UNIT_SP: i32 = 2;
const LINEAR_PARAMS: &str = "android/widget/LinearLayout$LayoutParams";
const CLICK_LISTENER: &str = "android/view/View$OnClickListener";
const LONG_CLICK_LISTENER: &str = "android/view/View$OnLongClickListener";

#[derive(Clone, Copy)]
pub enum Face {
    Regular,
    Bold,
    Mono,
}

impl Face {
    const fn field(self) -> &'static str {
        match self {
            Face::Regular => "DEFAULT",
            Face::Bold => "DEFAULT_BOLD",
            Face::Mono => "MONOSPACE",
        }
    }
}

pub fn dp(density: f32, value: i32) -> i32 {
    (value as f32 * density) as i32
}

pub fn density(env: &mut Env, context: &JObject) -> Result<f32> {
    let metrics = display_metrics(env, context)?;

    env.get_field(&metrics, jni::jni_str!("density"), jni::jni_sig!("F"))?
        .f()
}

pub fn screen_height(env: &mut Env, context: &JObject) -> Result<i32> {
    let metrics = display_metrics(env, context)?;

    env.get_field(&metrics, jni::jni_str!("heightPixels"), jni::jni_sig!("I"))?
        .i()
}

fn display_metrics<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    let resources = resources(env, context)?;

    env.call_method(
        &resources,
        jni::jni_str!("getDisplayMetrics"),
        jni::jni_sig!("()Landroid/util/DisplayMetrics;"),
        &[],
    )?
    .l()
}

pub fn resources<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    env.call_method(
        context,
        jni::jni_str!("getResources"),
        jni::jni_sig!("()Landroid/content/res/Resources;"),
        &[],
    )?
    .l()
}

pub fn rounded<'local>(
    env: &mut Env<'local>,
    fill: i32,
    radius: f32,
    top_only: bool,
) -> Result<JObject<'local>> {
    let drawable = env.new_object(
        jni::jni_str!("android/graphics/drawable/GradientDrawable"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    env.call_method(
        &drawable,
        jni::jni_str!("setColor"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(fill)],
    )?;

    if top_only {
        let radii = env.new_float_array(8)?;
        radii.set_region(
            env,
            0,
            &[radius, radius, radius, radius, 0.0, 0.0, 0.0, 0.0],
        )?;
        env.call_method(
            &drawable,
            jni::jni_str!("setCornerRadii"),
            jni::jni_sig!("([F)V"),
            &[JValue::Object(&radii)],
        )?;
    } else {
        env.call_method(
            &drawable,
            jni::jni_str!("setCornerRadius"),
            jni::jni_sig!("(F)V"),
            &[JValue::Float(radius)],
        )?;
    }

    Ok(drawable)
}

pub fn set_background(env: &mut Env, view: &JObject, drawable: &JObject) -> Result<()> {
    env.call_method(
        view,
        jni::jni_str!("setBackground"),
        jni::jni_sig!("(Landroid/graphics/drawable/Drawable;)V"),
        &[JValue::Object(drawable)],
    )?;

    Ok(())
}

pub fn set_rounded_background(env: &mut Env, view: &JObject, fill: i32, radius: f32) -> Result<()> {
    let drawable = rounded(env, fill, radius, false)?;

    set_background(env, view, &drawable)
}

pub fn view<'local>(
    env: &mut Env<'local>,
    class: &str,
    context: &JObject,
) -> Result<JObject<'local>> {
    env.new_object(
        crate::runtime::java::name(class),
        jni::jni_sig!("(Landroid/content/Context;)V"),
        &[JValue::Object(context)],
    )
}

pub fn linear<'local>(
    env: &mut Env<'local>,
    context: &JObject,
    orientation: i32,
) -> Result<JObject<'local>> {
    let layout = view(env, "android/widget/LinearLayout", context)?;
    env.call_method(
        &layout,
        jni::jni_str!("setOrientation"),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(orientation)],
    )?;

    Ok(layout)
}

pub fn set_padding(env: &mut Env, view: &JObject, padding: [i32; 4]) -> Result<()> {
    let [left, top, right, bottom] = padding;
    env.call_method(
        view,
        jni::jni_str!("setPadding"),
        jni::jni_sig!("(IIII)V"),
        &[
            JValue::Int(left),
            JValue::Int(top),
            JValue::Int(right),
            JValue::Int(bottom),
        ],
    )?;

    Ok(())
}

pub fn call_int(env: &mut Env, object: &JObject, method: &str, value: i32) -> Result<()> {
    env.call_method(
        object,
        crate::runtime::java::name(method),
        jni::jni_sig!("(I)V"),
        &[JValue::Int(value)],
    )?;

    Ok(())
}

pub fn call_bool(env: &mut Env, object: &JObject, method: &str, value: bool) -> Result<()> {
    env.call_method(
        object,
        crate::runtime::java::name(method),
        jni::jni_sig!("(Z)V"),
        &[JValue::Bool(value)],
    )?;

    Ok(())
}

pub fn call_float(env: &mut Env, object: &JObject, method: &str, value: f32) -> Result<()> {
    env.call_method(
        object,
        crate::runtime::java::name(method),
        jni::jni_sig!("(F)V"),
        &[JValue::Float(value)],
    )?;

    Ok(())
}

pub fn linear_params<'local>(
    env: &mut Env<'local>,
    width: i32,
    height: i32,
    weight: f32,
) -> Result<JObject<'local>> {
    env.new_object(
        crate::runtime::java::name(LINEAR_PARAMS),
        jni::jni_sig!("(IIF)V"),
        &[
            JValue::Int(width),
            JValue::Int(height),
            JValue::Float(weight),
        ],
    )
}

pub fn frame_params<'local>(
    env: &mut Env<'local>,
    width: i32,
    height: i32,
    gravity: Option<i32>,
) -> Result<JObject<'local>> {
    let class = "android/widget/FrameLayout$LayoutParams";

    match gravity {
        Some(gravity) => env.new_object(
            crate::runtime::java::name(class),
            jni::jni_sig!("(III)V"),
            &[
                JValue::Int(width),
                JValue::Int(height),
                JValue::Int(gravity),
            ],
        ),
        None => env.new_object(
            crate::runtime::java::name(class),
            jni::jni_sig!("(II)V"),
            &[JValue::Int(width), JValue::Int(height)],
        ),
    }
}

pub fn set_params(env: &mut Env, view: &JObject, params: &JObject) -> Result<()> {
    env.call_method(
        view,
        jni::jni_str!("setLayoutParams"),
        jni::jni_sig!("(Landroid/view/ViewGroup$LayoutParams;)V"),
        &[JValue::Object(params)],
    )?;

    Ok(())
}

pub fn set_linear_size(env: &mut Env, view: &JObject, width: i32, height: i32) -> Result<()> {
    let params = linear_params(env, width, height, 0.0)?;

    set_params(env, view, &params)
}

pub fn linear_params_of<'local>(
    env: &mut Env<'local>,
    view: &JObject,
) -> Result<Option<JObject<'local>>> {
    let params = env
        .call_method(
            view,
            jni::jni_str!("getLayoutParams"),
            jni::jni_sig!("()Landroid/view/ViewGroup$LayoutParams;"),
            &[],
        )?
        .l()?;

    if params.is_null()
        || !env.is_instance_of(&params, crate::runtime::java::name(LINEAR_PARAMS))?
    {
        return Ok(None);
    }

    Ok(Some(params))
}

pub fn set_int_field(env: &mut Env, object: &JObject, name: &str, value: i32) -> Result<()> {
    env.set_field(
        object,
        crate::runtime::java::name(name),
        jni::jni_sig!("I"),
        JValue::Int(value),
    )
}

pub fn set_weight(env: &mut Env, params: &JObject, weight: f32) -> Result<()> {
    env.set_field(
        params,
        jni::jni_str!("weight"),
        jni::jni_sig!("F"),
        JValue::Float(weight),
    )
}

pub fn set_top_margin(env: &mut Env, params: &JObject, margin: i32) -> Result<()> {
    set_int_field(env, params, "topMargin", margin)
}

pub fn set_start_margin(env: &mut Env, params: &JObject, margin: i32) -> Result<()> {
    call_int(env, params, "setMarginStart", margin)
}

pub fn add(env: &mut Env, parent: &JObject, child: &JObject) -> Result<()> {
    env.call_method(
        parent,
        jni::jni_str!("addView"),
        jni::jni_sig!("(Landroid/view/View;)V"),
        &[JValue::Object(child)],
    )?;

    Ok(())
}

pub fn add_with(env: &mut Env, parent: &JObject, child: &JObject, params: &JObject) -> Result<()> {
    env.call_method(
        parent,
        jni::jni_str!("addView"),
        jni::jni_sig!("(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V"),
        &[JValue::Object(child), JValue::Object(params)],
    )?;

    Ok(())
}

pub fn child_count(env: &mut Env, group: &JObject) -> Result<i32> {
    env.call_method(
        group,
        jni::jni_str!("getChildCount"),
        jni::jni_sig!("()I"),
        &[],
    )?
    .i()
}

pub fn set_shown(env: &mut Env, view: &JObject, shown: bool) -> Result<()> {
    call_int(
        env,
        view,
        "setVisibility",
        if shown { VISIBLE } else { GONE },
    )
}

pub fn set_text(env: &mut Env, view: &JObject, text: &str) -> Result<()> {
    let text = env.new_string(text)?;

    set_char_sequence(env, view, "setText", &text)
}

pub fn set_char_sequence(
    env: &mut Env,
    view: &JObject,
    setter: &str,
    text: &JObject,
) -> Result<()> {
    env.call_method(
        view,
        crate::runtime::java::name(setter),
        jni::jni_sig!("(Ljava/lang/CharSequence;)V"),
        &[JValue::Object(text)],
    )?;

    Ok(())
}

pub fn set_text_size(env: &mut Env, view: &JObject, size: f32) -> Result<()> {
    env.call_method(
        view,
        jni::jni_str!("setTextSize"),
        jni::jni_sig!("(IF)V"),
        &[JValue::Int(UNIT_SP), JValue::Float(size)],
    )?;

    Ok(())
}

pub fn set_face(env: &mut Env, view: &JObject, face: Face) -> Result<()> {
    let typeface = env
        .get_static_field(
            jni::jni_str!("android/graphics/Typeface"),
            crate::runtime::java::name(face.field()),
            jni::jni_sig!("Landroid/graphics/Typeface;"),
        )?
        .l()?;
    env.call_method(
        view,
        jni::jni_str!("setTypeface"),
        jni::jni_sig!("(Landroid/graphics/Typeface;)V"),
        &[JValue::Object(&typeface)],
    )?;

    Ok(())
}

pub fn styled_text<'local>(
    env: &mut Env<'local>,
    context: &JObject,
    color: i32,
    size: f32,
    face: Face,
) -> Result<JObject<'local>> {
    let label = view(env, "android/widget/TextView", context)?;
    call_int(env, &label, "setTextColor", color)?;
    set_text_size(env, &label, size)?;
    set_face(env, &label, face)?;

    Ok(label)
}

pub fn enum_value<'local>(
    env: &mut Env<'local>,
    class: &str,
    name: &str,
) -> Result<JObject<'local>> {
    env.get_static_field(
        crate::runtime::java::name(class),
        crate::runtime::java::name(name),
        crate::runtime::java::field_signature(format!("L{class};"))?.field_signature(),
    )?
    .l()
}

pub fn on_click(
    env: &mut Env,
    view: &JObject,
    action: impl for<'any> Fn(&mut Env<'any>) -> Result<()> + Send + Sync + 'static,
) -> Result<()> {
    let listener = dialogs::listener(env, CLICK_LISTENER, move |env, _| action(env))?;
    env.call_method(
        view,
        jni::jni_str!("setOnClickListener"),
        jni::jni_sig!("(Landroid/view/View$OnClickListener;)V"),
        &[JValue::Object(&listener)],
    )?;

    Ok(())
}

pub fn on_long_click(
    env: &mut Env,
    view: &JObject,
    action: impl Fn() + Send + Sync + 'static,
) -> Result<()> {
    let interface = java::framework_class(env, LONG_CLICK_LISTENER)?;
    let listener = java::proxy(
        env,
        &interface,
        Arc::new(move |env, invocation| {
            if invocation.method == "onLongClick" {
                action();
            }

            java::boxed_bool(env, true)
        }),
    )?;
    env.call_method(
        view,
        jni::jni_str!("setOnLongClickListener"),
        jni::jni_sig!("(Landroid/view/View$OnLongClickListener;)V"),
        &[JValue::Object(&listener)],
    )?;

    Ok(())
}

pub fn edit_text_value(env: &mut Env, field: &JObject) -> Result<String> {
    let editable = env
        .call_method(
            field,
            jni::jni_str!("getText"),
            jni::jni_sig!("()Landroid/text/Editable;"),
            &[],
        )?
        .l()?;

    crate::runtime::reflection::to_text(env, &editable)
}
