use std::sync::atomic::{AtomicI32, Ordering};

use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

const FALLBACK_SCREEN_SIDE: i32 = 1440;

static SCREEN_SIDE: AtomicI32 = AtomicI32::new(0);

pub fn decode_png<'local>(env: &mut JNIEnv<'local>, png: &[u8]) -> Result<Option<JObject<'local>>> {
    let bytes = env.byte_array_from_slice(png)?;
    let length = i32::try_from(png.len()).unwrap_or(i32::MAX);
    let bitmap = env
        .call_static_method(
            "android/graphics/BitmapFactory",
            "decodeByteArray",
            "([BII)Landroid/graphics/Bitmap;",
            &[JValue::Object(&bytes), JValue::Int(0), JValue::Int(length)],
        )?
        .l()?;

    Ok((!bitmap.is_null()).then_some(bitmap))
}

pub fn decode_file<'local>(
    env: &mut JNIEnv<'local>,
    path: &str,
) -> Result<Option<JObject<'local>>> {
    let path = env.new_string(path)?;
    let bitmap = env
        .call_static_method(
            "android/graphics/BitmapFactory",
            "decodeFile",
            "(Ljava/lang/String;)Landroid/graphics/Bitmap;",
            &[JValue::Object(&path)],
        )?
        .l()?;

    Ok((!bitmap.is_null()).then_some(bitmap))
}

pub fn drawable<'local>(
    env: &mut JNIEnv<'local>,
    resources: &JObject,
    bitmap: &JObject,
) -> Result<JObject<'local>> {
    env.new_object(
        "android/graphics/drawable/BitmapDrawable",
        "(Landroid/content/res/Resources;Landroid/graphics/Bitmap;)V",
        &[JValue::Object(resources), JValue::Object(bitmap)],
    )
}

fn decode_options<'local>(env: &mut JNIEnv<'local>) -> Result<JObject<'local>> {
    env.new_object("android/graphics/BitmapFactory$Options", "()V", &[])
}

fn decode_with<'local>(
    env: &mut JNIEnv<'local>,
    bytes: &JObject,
    length: i32,
    options: &JObject,
) -> Result<JObject<'local>> {
    env.call_static_method(
        "android/graphics/BitmapFactory",
        "decodeByteArray",
        "([BIILandroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;",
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
    env: &mut JNIEnv<'local>,
    data: &[u8],
    longest: i32,
) -> Result<Option<JObject<'local>>> {
    let bytes = env.byte_array_from_slice(data)?;
    let length = i32::try_from(data.len()).unwrap_or(i32::MAX);
    let bounds = decode_options(env)?;
    env.set_field(&bounds, "inJustDecodeBounds", "Z", JValue::Bool(1))?;
    decode_with(env, &bytes, length, &bounds)?;
    let width = env.get_field(&bounds, "outWidth", "I")?.i()?;
    let height = env.get_field(&bounds, "outHeight", "I")?.i()?;

    if width <= 0 || height <= 0 {
        return Ok(None);
    }

    let options = decode_options(env)?;
    env.set_field(
        &options,
        "inSampleSize",
        "I",
        JValue::Int(sample_size(width, height, longest)),
    )?;
    let bitmap = decode_with(env, &bytes, length, &options)?;

    Ok((!bitmap.is_null()).then_some(bitmap))
}

fn measured_screen_side(env: &mut JNIEnv) -> Result<i32> {
    let resources = env
        .call_static_method(
            "android/content/res/Resources",
            "getSystem",
            "()Landroid/content/res/Resources;",
            &[],
        )?
        .l()?;
    let metrics = env
        .call_method(
            &resources,
            "getDisplayMetrics",
            "()Landroid/util/DisplayMetrics;",
            &[],
        )?
        .l()?;
    let width = env.get_field(&metrics, "widthPixels", "I")?.i()?;
    let height = env.get_field(&metrics, "heightPixels", "I")?.i()?;

    Ok(width.max(height))
}

pub fn screen_side(env: &mut JNIEnv) -> i32 {
    let known = SCREEN_SIDE.load(Ordering::Relaxed);

    if known > 0 {
        return known;
    }

    let measured = match measured_screen_side(env) {
        Ok(side) if side > 0 => side,
        _ => {
            let _ = env.exception_clear();
            FALLBACK_SCREEN_SIDE
        }
    };
    SCREEN_SIDE.store(measured, Ordering::Relaxed);

    measured
}

pub fn decode_for_screen<'local>(
    env: &mut JNIEnv<'local>,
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
