use std::sync::atomic::{AtomicI32, Ordering};

use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

const FALLBACK_SCREEN_SIDE: i32 = 1440;

static SCREEN_SIDE: AtomicI32 = AtomicI32::new(0);

pub fn decode_png<'local>(env: &mut Env<'local>, png: &[u8]) -> Result<Option<JObject<'local>>> {
    let bytes = env.byte_array_from_slice(png)?;
    let length = i32::try_from(png.len()).unwrap_or(i32::MAX);
    let bitmap = env
        .call_static_method(
            jni::jni_str!("android/graphics/BitmapFactory"),
            jni::jni_str!("decodeByteArray"),
            jni::jni_sig!("([BII)Landroid/graphics/Bitmap;"),
            &[JValue::Object(&bytes), JValue::Int(0), JValue::Int(length)],
        )?
        .l()?;

    Ok((!bitmap.is_null()).then_some(bitmap))
}

pub fn decode_file<'local>(env: &mut Env<'local>, path: &str) -> Result<Option<JObject<'local>>> {
    let path = env.new_string(path)?;
    let bitmap = env
        .call_static_method(
            jni::jni_str!("android/graphics/BitmapFactory"),
            jni::jni_str!("decodeFile"),
            jni::jni_sig!("(Ljava/lang/String;)Landroid/graphics/Bitmap;"),
            &[JValue::Object(&path)],
        )?
        .l()?;

    Ok((!bitmap.is_null()).then_some(bitmap))
}

pub fn drawable<'local>(
    env: &mut Env<'local>,
    resources: &JObject,
    bitmap: &JObject,
) -> Result<JObject<'local>> {
    env.new_object(
        jni::jni_str!("android/graphics/drawable/BitmapDrawable"),
        jni::jni_sig!("(Landroid/content/res/Resources;Landroid/graphics/Bitmap;)V"),
        &[JValue::Object(resources), JValue::Object(bitmap)],
    )
}

fn decode_options<'local>(env: &mut Env<'local>) -> Result<JObject<'local>> {
    env.new_object(
        jni::jni_str!("android/graphics/BitmapFactory$Options"),
        jni::jni_sig!("()V"),
        &[],
    )
}

fn decode_with<'local>(
    env: &mut Env<'local>,
    bytes: &JObject,
    length: i32,
    options: &JObject,
) -> Result<JObject<'local>> {
    env.call_static_method(
        jni::jni_str!("android/graphics/BitmapFactory"),
        jni::jni_str!("decodeByteArray"),
        jni::jni_sig!("([BIILandroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;"),
        &[
            JValue::Object(bytes),
            JValue::Int(0),
            JValue::Int(length),
            JValue::Object(options),
        ],
    )?
    .l()
}

pub fn sample_size(width: i32, height: i32, longest: i32) -> i32 {
    let mut sample = 1;

    while longest > 0 && width.max(height) / sample > longest {
        sample *= 2;
    }

    sample
}

pub fn decode_scaled<'local>(
    env: &mut Env<'local>,
    data: &[u8],
    longest: i32,
) -> Result<Option<JObject<'local>>> {
    let bytes = env.byte_array_from_slice(data)?;
    let length = i32::try_from(data.len()).unwrap_or(i32::MAX);
    let bounds = decode_options(env)?;
    env.set_field(
        &bounds,
        jni::jni_str!("inJustDecodeBounds"),
        jni::jni_sig!("Z"),
        JValue::Bool(true),
    )?;
    decode_with(env, &bytes, length, &bounds)?;
    let width = env
        .get_field(&bounds, jni::jni_str!("outWidth"), jni::jni_sig!("I"))?
        .i()?;
    let height = env
        .get_field(&bounds, jni::jni_str!("outHeight"), jni::jni_sig!("I"))?
        .i()?;

    if width <= 0 || height <= 0 {
        return Ok(None);
    }

    let options = decode_options(env)?;
    env.set_field(
        &options,
        jni::jni_str!("inSampleSize"),
        jni::jni_sig!("I"),
        JValue::Int(sample_size(width, height, longest)),
    )?;
    let bitmap = decode_with(env, &bytes, length, &options)?;

    Ok((!bitmap.is_null()).then_some(bitmap))
}

fn measured_screen_side(env: &mut Env) -> Result<i32> {
    let resources = env
        .call_static_method(
            jni::jni_str!("android/content/res/Resources"),
            jni::jni_str!("getSystem"),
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
    let width = env
        .get_field(&metrics, jni::jni_str!("widthPixels"), jni::jni_sig!("I"))?
        .i()?;
    let height = env
        .get_field(&metrics, jni::jni_str!("heightPixels"), jni::jni_sig!("I"))?
        .i()?;

    Ok(width.max(height))
}

pub fn screen_side(env: &mut Env) -> i32 {
    let known = SCREEN_SIDE.load(Ordering::Relaxed);

    if known > 0 {
        return known;
    }

    let measured = match measured_screen_side(env) {
        Ok(side) if side > 0 => side,
        _ => {
            env.exception_clear();
            FALLBACK_SCREEN_SIDE
        }
    };
    SCREEN_SIDE.store(measured, Ordering::Relaxed);

    measured
}

pub fn decode_for_screen<'local>(
    env: &mut Env<'local>,
    data: &[u8],
) -> Result<Option<JObject<'local>>> {
    let longest = screen_side(env);

    decode_scaled(env, data, longest)
}

#[cfg(test)]
mod tests {
    use super::sample_size;

    #[test]
    fn halves_until_the_longest_side_fits() {
        assert_eq!(sample_size(4000, 3000, 1440), 4);
        assert_eq!(sample_size(1440, 900, 1440), 1);
        assert_eq!(sample_size(1441, 10, 1440), 2);
        assert_eq!(sample_size(800, 6000, 1440), 8);
    }

    #[test]
    fn keeps_full_size_without_a_limit() {
        assert_eq!(sample_size(8000, 8000, 0), 1);
    }
}
