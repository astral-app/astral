use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::runtime::java::GlobalRef;
use jni::objects::{JByteBuffer, JObject, JValue};
use jni::sys::jlong;
use jni::{Env, JavaVM};

use crate::runtime::java;

type Result<T> = jni::errors::Result<T>;

const MIME: &str = "video/avc";
const COLOR_FORMAT_SURFACE: i32 = 0x7f00_0789;
const CONFIGURE_ENCODE: i32 = 1;
const KEYFRAME_SECONDS: i32 = 2;
const DEQUEUE_TIMEOUT_US: jlong = 20_000;
const PIXEL_COPY_SUCCESS: i32 = 0;
const MILLISECONDS_PER_SECOND: u32 = 1000;

struct Encoder {
    codec: GlobalRef,
    surface: GlobalRef,
    bitmap: GlobalRef,
    window: GlobalRef,
    interval_ms: jlong,
}

static ENCODER: Mutex<Option<Encoder>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn encoder() -> std::sync::MutexGuard<'static, Option<Encoder>> {
    ENCODER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn window_of<'local>(env: &mut Env<'local>) -> Result<Option<(JObject<'local>, i32, i32)>> {
    let Some(activity) = crate::launch::activities::main(env)? else {
        return Ok(None);
    };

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
    let width = env
        .call_method(&decor, jni::jni_str!("getWidth"), jni::jni_sig!("()I"), &[])?
        .i()?;
    let height = env
        .call_method(
            &decor,
            jni::jni_str!("getHeight"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?;

    Ok((width > 0 && height > 0).then_some((window, width, height)))
}

fn set_integer(env: &mut Env, format: &JObject, key: &str, value: i32) -> Result<()> {
    let key = env.new_string(key)?;
    env.call_method(
        format,
        jni::jni_str!("setInteger"),
        jni::jni_sig!("(Ljava/lang/String;I)V"),
        &[JValue::Object(&key), JValue::Int(value)],
    )?;

    Ok(())
}

fn create_codec<'local>(
    env: &mut Env<'local>,
    width: i32,
    height: i32,
    frames_per_second: i32,
    bits_per_second: i32,
) -> Result<(JObject<'local>, JObject<'local>)> {
    let mime = env.new_string(MIME)?;
    let codec = env
        .call_static_method(
            jni::jni_str!("android/media/MediaCodec"),
            jni::jni_str!("createEncoderByType"),
            jni::jni_sig!("(Ljava/lang/String;)Landroid/media/MediaCodec;"),
            &[JValue::Object(&mime)],
        )?
        .l()?;
    let format = env
        .call_static_method(
            jni::jni_str!("android/media/MediaFormat"),
            jni::jni_str!("createVideoFormat"),
            jni::jni_sig!("(Ljava/lang/String;II)Landroid/media/MediaFormat;"),
            &[
                JValue::Object(&mime),
                JValue::Int(width),
                JValue::Int(height),
            ],
        )?
        .l()?;
    set_integer(env, &format, "color-format", COLOR_FORMAT_SURFACE)?;
    set_integer(env, &format, "bitrate", bits_per_second)?;
    set_integer(env, &format, "frame-rate", frames_per_second)?;
    set_integer(env, &format, "i-frame-interval", KEYFRAME_SECONDS)?;
    env.call_method(
        &codec,
        jni::jni_str!("configure"),
        jni::jni_sig!(
            "(Landroid/media/MediaFormat;Landroid/view/Surface;Landroid/media/MediaCrypto;I)V"
        ),
        &[
            JValue::Object(&format),
            JValue::Object(&JObject::null()),
            JValue::Object(&JObject::null()),
            JValue::Int(CONFIGURE_ENCODE),
        ],
    )?;
    let surface = env
        .call_method(
            &codec,
            jni::jni_str!("createInputSurface"),
            jni::jni_sig!("()Landroid/view/Surface;"),
            &[],
        )?
        .l()?;
    env.call_method(&codec, jni::jni_str!("start"), jni::jni_sig!("()V"), &[])?;

    Ok((codec, surface))
}

fn bitmap<'local>(env: &mut Env<'local>, width: i32, height: i32) -> Result<JObject<'local>> {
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

fn post_bitmap(env: &mut Env) -> Result<()> {
    let guard = encoder();

    let Some(encoder) = guard.as_ref() else {
        return Ok(());
    };

    let canvas = env
        .call_method(
            encoder.surface.as_obj(),
            jni::jni_str!("lockHardwareCanvas"),
            jni::jni_sig!("()Landroid/graphics/Canvas;"),
            &[],
        )?
        .l()?;
    env.call_method(
        &canvas,
        jni::jni_str!("drawBitmap"),
        jni::jni_sig!("(Landroid/graphics/Bitmap;FFLandroid/graphics/Paint;)V"),
        &[
            JValue::Object(encoder.bitmap.as_obj()),
            JValue::Float(0.0),
            JValue::Float(0.0),
            JValue::Object(&JObject::null()),
        ],
    )?;
    env.call_method(
        encoder.surface.as_obj(),
        jni::jni_str!("unlockCanvasAndPost"),
        jni::jni_sig!("(Landroid/graphics/Canvas;)V"),
        &[JValue::Object(&canvas)],
    )?;

    Ok(())
}

fn next_frame(env: &mut Env, generation: u64, interval_ms: jlong) {
    let scheduled = java::on_main_after(env, interval_ms, move |env| frame(env, generation));
    java::log_failure(env, "schedule the next mirror frame", scheduled);
}

fn frame(env: &mut Env, generation: u64) -> Result<()> {
    if GENERATION.load(Ordering::SeqCst) != generation {
        return Ok(());
    }

    let (window, bitmap, interval_ms) = {
        let guard = encoder();

        let Some(encoder) = guard.as_ref() else {
            return Ok(());
        };

        (
            env.new_local_ref(encoder.window.as_obj())?,
            env.new_local_ref(encoder.bitmap.as_obj())?,
            encoder.interval_ms,
        )
    };

    let interface =
        java::framework_class(env, "android/view/PixelCopy$OnPixelCopyFinishedListener")?;
    let listener = java::proxy(
        env,
        &interface,
        std::sync::Arc::new(move |env, invocation| {
            let boxed = java::element(env, &invocation.arguments, 0)?;
            let result = env
                .call_method(&boxed, jni::jni_str!("intValue"), jni::jni_sig!("()I"), &[])?
                .i()?;

            if result == PIXEL_COPY_SUCCESS && GENERATION.load(Ordering::SeqCst) == generation {
                let posted = post_bitmap(env);
                java::log_failure(env, "post a mirror frame", posted);
            }

            next_frame(env, generation, interval_ms);
            Ok(JObject::null())
        }),
    )?;
    let looper = env
        .call_static_method(
            jni::jni_str!("android/os/Looper"),
            jni::jni_str!("getMainLooper"),
            jni::jni_sig!("()Landroid/os/Looper;"),
            &[],
        )?
        .l()?;
    let handler = env.new_object(
        jni::jni_str!("android/os/Handler"),
        jni::jni_sig!("(Landroid/os/Looper;)V"),
        &[JValue::Object(&looper)],
    )?;
    env.call_static_method(
        jni::jni_str!("android/view/PixelCopy"),
        jni::jni_str!("request"),
        jni::jni_sig!("(Landroid/view/Window;Landroid/graphics/Bitmap;Landroid/view/PixelCopy$OnPixelCopyFinishedListener;Landroid/os/Handler;)V"),
        &[
            JValue::Object(&window),
            JValue::Object(&bitmap),
            JValue::Object(&listener),
            JValue::Object(&handler),
        ],
    )?;

    Ok(())
}

fn drain_once(env: &mut Env, codec: &JObject, info: &JObject, size: (u16, u16)) -> Result<()> {
    let index = env
        .call_method(
            codec,
            jni::jni_str!("dequeueOutputBuffer"),
            jni::jni_sig!("(Landroid/media/MediaCodec$BufferInfo;J)I"),
            &[JValue::Object(info), JValue::Long(DEQUEUE_TIMEOUT_US)],
        )?
        .i()?;

    if index < 0 {
        return Ok(());
    }

    let buffer = env
        .call_method(
            codec,
            jni::jni_str!("getOutputBuffer"),
            jni::jni_sig!("(I)Ljava/nio/ByteBuffer;"),
            &[JValue::Int(index)],
        )?
        .l()?;
    let offset = env
        .get_field(info, jni::jni_str!("offset"), jni::jni_sig!("I"))?
        .i()?
        .max(0) as usize;
    let length = env
        .get_field(info, jni::jni_str!("size"), jni::jni_sig!("I"))?
        .i()?
        .max(0) as usize;
    let timestamp = env
        .get_field(
            info,
            jni::jni_str!("presentationTimeUs"),
            jni::jni_sig!("J"),
        )?
        .j()?
        .max(0) as u64;
    let buffer = java::typed::<JByteBuffer>(buffer);
    let address = env.get_direct_buffer_address(&buffer)?;
    let capacity = env.get_direct_buffer_capacity(&buffer)?;

    if !address.is_null() && offset + length <= capacity {
        let bytes = unsafe { std::slice::from_raw_parts(address.add(offset), length) };
        astral_core::app::dev_mirror::push_annex_b(bytes, timestamp, size.0, size.1);
    }

    env.call_method(
        codec,
        jni::jni_str!("releaseOutputBuffer"),
        jni::jni_sig!("(IZ)V"),
        &[JValue::Int(index), JValue::Bool(false)],
    )?;

    Ok(())
}

fn drain(vm: &JavaVM, codec: &GlobalRef, size: (u16, u16), generation: u64) {
    let _ = java::attached(vm, |env| {
        let info = env.new_object(
            jni::jni_str!("android/media/MediaCodec$BufferInfo"),
            jni::jni_sig!("()V"),
            &[],
        );

        let Ok(info) = info else {
            return;
        };

        while GENERATION.load(Ordering::SeqCst) == generation {
            let drained =
                env.with_local_frame(8, |env| drain_once(env, codec.as_obj(), &info, size));

            if drained.is_err() {
                env.exception_clear();
                break;
            }
        }

        let released = release(env, generation);
        java::log_failure(env, "release the mirror encoder", released);
    });
}

fn release(env: &mut Env, generation: u64) -> Result<()> {
    let taken = {
        let mut guard = encoder();

        if GENERATION.load(Ordering::SeqCst) == generation {
            return Ok(());
        }

        guard.take()
    };

    let Some(encoder) = taken else {
        return Ok(());
    };

    let _ = env.call_method(
        encoder.codec.as_obj(),
        jni::jni_str!("stop"),
        jni::jni_sig!("()V"),
        &[],
    );
    env.exception_clear();
    env.call_method(
        encoder.codec.as_obj(),
        jni::jni_str!("release"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    env.call_method(
        encoder.surface.as_obj(),
        jni::jni_str!("release"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    env.call_method(
        encoder.bitmap.as_obj(),
        jni::jni_str!("recycle"),
        jni::jni_sig!("()V"),
        &[],
    )?;

    Ok(())
}

pub fn start(
    env: &mut Env,
    vm: JavaVM,
    frames_per_second: u32,
    bits_per_second: u32,
    longest_side: u32,
) -> Result<bool> {
    stop();

    let Some((window, full_width, full_height)) = window_of(env)? else {
        return Ok(false);
    };

    let (width, height) = astral_core::app::dev_mirror::scaled_size_within(
        full_width as u32,
        full_height as u32,
        longest_side,
    );
    let (codec, surface) = create_codec(
        env,
        width as i32,
        height as i32,
        frames_per_second as i32,
        bits_per_second as i32,
    )?;
    let bitmap = bitmap(env, width as i32, height as i32)?;
    let size = (width as u16, height as u16);
    let codec = java::keep(env, &codec)?;
    let interval_ms = jlong::from(MILLISECONDS_PER_SECOND / frames_per_second.max(1));

    *encoder() = Some(Encoder {
        codec: codec.clone(),
        surface: java::keep(env, &surface)?,
        bitmap: java::keep(env, &bitmap)?,
        window: java::keep(env, &window)?,
        interval_ms,
    });

    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = std::thread::Builder::new()
        .name("astral-mirror".to_owned())
        .spawn(move || drain(&vm, &codec, size, generation));
    java::on_main(env, move |env| frame(env, generation))?;

    Ok(true)
}

pub fn stop() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
}
