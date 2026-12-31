use std::sync::OnceLock;

use astral_core::plugins::restyled_icons::{self, Picture, SCALE};

use jni::errors::Result;
use jni::objects::{JObject, JValue};
use jni::{Env, JavaVM};

use crate::assets::resource_images::original_of;
use crate::runtime::java::{self, GlobalRef};

const LARGEST_SIDE: i32 = 512;

static SOURCE: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();

fn pixels_for(length: i32, density: f32) -> i32 {
    (length as f32 / density * SCALE as f32).round() as i32
}

fn side(env: &mut Env, drawable: &JObject, method: &'static jni::strings::JNIStr) -> Result<i32> {
    env.call_method(drawable, method, jni::jni_sig!("()I"), &[])?
        .i()
}

fn empty_bitmap<'local>(env: &mut Env<'local>, width: i32, height: i32) -> Result<JObject<'local>> {
    let config = env
        .get_static_field(
            jni::jni_str!("android/graphics/Bitmap$Config"),
            jni::jni_str!("ARGB_8888"),
            jni::jni_sig!("Landroid/graphics/Bitmap$Config;"),
        )?
        .l()?;

    env.call_static_method(
        jni::jni_str!("android/graphics/Bitmap"),
        jni::jni_str!("createBitmap"),
        jni::jni_sig!("(IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;"),
        &[
            JValue::Int(width),
            JValue::Int(height),
            JValue::Object(&config),
        ],
    )?
    .l()
}

fn paint(
    env: &mut Env,
    drawable: &JObject,
    bitmap: &JObject,
    width: i32,
    height: i32,
) -> Result<()> {
    let canvas = env.new_object(
        jni::jni_str!("android/graphics/Canvas"),
        jni::jni_sig!("(Landroid/graphics/Bitmap;)V"),
        &[JValue::Object(bitmap)],
    )?;
    env.call_method(
        drawable,
        jni::jni_str!("setBounds"),
        jni::jni_sig!("(IIII)V"),
        &[
            JValue::Int(0),
            JValue::Int(0),
            JValue::Int(width),
            JValue::Int(height),
        ],
    )?;
    env.call_method(
        drawable,
        jni::jni_str!("draw"),
        jni::jni_sig!("(Landroid/graphics/Canvas;)V"),
        &[JValue::Object(&canvas)],
    )?;

    Ok(())
}

fn pixels_of(env: &mut Env, bitmap: &JObject, width: i32, height: i32) -> Result<Vec<u8>> {
    let count = usize::try_from(width * height).unwrap_or_default();
    let colors = env.new_int_array(count)?;
    env.call_method(
        bitmap,
        jni::jni_str!("getPixels"),
        jni::jni_sig!("([IIIIIII)V"),
        &[
            JValue::Object(&colors),
            JValue::Int(0),
            JValue::Int(width),
            JValue::Int(0),
            JValue::Int(0),
            JValue::Int(width),
            JValue::Int(height),
        ],
    )?;
    let mut read = vec![0i32; count];
    colors.get_region(env, 0, &mut read)?;

    Ok(read
        .into_iter()
        .flat_map(|color| {
            let [alpha, red, green, blue] = color.to_be_bytes();
            [red, green, blue, alpha]
        })
        .collect())
}

fn drawn(env: &mut Env, resources: &JObject, identifier: i32) -> Result<Option<Picture>> {
    let drawable = env
        .call_method(
            resources,
            jni::jni_str!("getDrawable"),
            jni::jni_sig!(
                "(ILandroid/content/res/Resources$Theme;)Landroid/graphics/drawable/Drawable;"
            ),
            &[JValue::Int(identifier), JValue::Object(&JObject::null())],
        )?
        .l()?;

    if drawable.is_null() {
        return Ok(None);
    }

    let metrics = env
        .call_method(
            resources,
            jni::jni_str!("getDisplayMetrics"),
            jni::jni_sig!("()Landroid/util/DisplayMetrics;"),
            &[],
        )?
        .l()?;
    let density = env
        .get_field(&metrics, jni::jni_str!("density"), jni::jni_sig!("F"))?
        .f()?;
    let width = side(env, &drawable, jni::jni_str!("getIntrinsicWidth"))?;
    let height = side(env, &drawable, jni::jni_str!("getIntrinsicHeight"))?;
    let (width, height) = (pixels_for(width, density), pixels_for(height, density));

    if width.min(height) < 1 || width.max(height) > LARGEST_SIDE {
        return Ok(None);
    }

    let bitmap = empty_bitmap(env, width, height)?;
    paint(env, &drawable, &bitmap, width, height)?;
    let pixels = pixels_of(env, &bitmap, width, height)?;
    env.call_method(&bitmap, jni::jni_str!("recycle"), jni::jni_sig!("()V"), &[])?;

    Ok(Some(Picture {
        width: width as usize,
        height: height as usize,
        pixels,
    }))
}

fn read(name: &str) -> Option<Picture> {
    let identifier = original_of(name)?;
    let (vm, resources) = SOURCE.get()?;

    java::attached(vm, |env| {
        java::attempt(env, |env| {
            env.with_local_frame(16, |env| drawn(env, resources, identifier))
        })
    })
    .ok()
    .flatten()
    .flatten()
}

pub fn remember(env: &mut Env, resources: &JObject) {
    if SOURCE.get().is_some() {
        return;
    }

    if let (Ok(vm), Ok(kept)) = (env.get_java_vm(), java::keep(env, resources)) {
        let _ = SOURCE.set((vm, kept));
        restyled_icons::set_reader(read);
    }
}
