use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use crate::runtime::java::GlobalRef;
use astral_core::app;
use astral_core::lua::host::capture::Captured;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JByteArray, JObject, JValue};

use crate::runtime::bridge::log;

use crate::{
    host::content, host::intents, interface::dialogs, launch::activities, runtime::bitmaps,
    runtime::java,
};

pub const CAMERA_REQUEST: i32 = 0xA575;
pub const LIBRARY_REQUEST: i32 = 0xA577;
const PERMISSION_REQUEST: i32 = 0xA576;
const RESULT_OK: i32 = -1;
const GRANTED: i32 = 0;
const FIRST_LOOK_MS: i64 = 700;
const TICK_MS: i64 = 500;
const MODE_IN_CALL: i32 = 2;
const MODE_IN_COMMUNICATION: i32 = 3;
const FROM_MICROPHONE: i32 = 1;
const MPEG_4: i32 = 2;
const AAC: i32 = 3;
const SAMPLE_RATE: i32 = 44_100;
const BIT_RATE: i32 = 96_000;
const JPEG_QUALITY: i32 = 85;
const SDK_12: i32 = 31;
const SECONDS_PER_MINUTE: u64 = 60;
const EXIF_NORMAL: i32 = 1;
const EXIF_UPSIDE_DOWN: i32 = 3;
const EXIF_CLOCKWISE: i32 = 6;
const EXIF_COUNTERCLOCKWISE: i32 = 8;
const CAMERA_FACING: &str = "android.intent.extras.CAMERA_FACING";
const SDK_13: i32 = 33;
const ACTION_PICK_IMAGES: &str = "android.provider.action.PICK_IMAGES";
const ANY_IMAGE: &str = "image/*";
const ACTION_IMAGE_CAPTURE: &str = "android.media.action.IMAGE_CAPTURE";
const EXTRA_OUTPUT: &str = "output";
const CAMERA: &str = "android.permission.CAMERA";
const MICROPHONE: &str = "android.permission.RECORD_AUDIO";

enum Stage {
    Asking,
    Camera {
        uri: GlobalRef,
        max_side: i32,
    },
    Library {
        max_side: i32,
    },
    Recording {
        recorder: GlobalRef,
        dialog: GlobalRef,
        file: PathBuf,
        started: Instant,
        seconds: u64,
    },
}

struct Capture {
    request: u64,
    stage: Stage,
}

#[derive(Clone, Copy)]
enum Wanted {
    Photo { front: bool, max_side: i32 },
    Audio { seconds: u64 },
}

impl Wanted {
    fn permission(self) -> &'static str {
        match self {
            Self::Photo { .. } => CAMERA,
            Self::Audio { .. } => MICROPHONE,
        }
    }
}

static CURRENT: Mutex<Option<Capture>> = Mutex::new(None);

fn current() -> std::sync::MutexGuard<'static, Option<Capture>> {
    CURRENT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn take(request: u64) -> Option<Capture> {
    current().take_if(|capture| capture.request == request)
}

fn fail(request: u64, reason: &'static str) {
    drop(take(request));
    std::thread::spawn(move || app::complete_capture(request, Err(reason)));
}

fn in_a_call(env: &mut Env, activity: &JObject) -> Result<bool> {
    let audio = intents::system_service(env, activity, "audio")?;
    let mode = env
        .call_method(&audio, jni::jni_str!("getMode"), jni::jni_sig!("()I"), &[])?
        .i()?;

    Ok(matches!(mode, MODE_IN_CALL | MODE_IN_COMMUNICATION))
}

fn allowed(env: &mut Env, activity: &JObject, permission: &str) -> Result<bool> {
    let permission = env.new_string(permission)?;
    let state = env
        .call_method(
            activity,
            jni::jni_str!("checkSelfPermission"),
            jni::jni_sig!("(Ljava/lang/String;)I"),
            &[JValue::Object(&permission)],
        )?
        .i()?;

    Ok(state == GRANTED)
}

fn ask(env: &mut Env, activity: &JObject, permission: &str) -> Result<()> {
    let permissions = content::strings(env, &[permission])?;
    env.call_method(
        activity,
        jni::jni_str!("requestPermissions"),
        jni::jni_sig!("([Ljava/lang/String;I)V"),
        &[
            JValue::Object(&permissions),
            JValue::Int(PERMISSION_REQUEST),
        ],
    )?;

    Ok(())
}

fn begin(env: &mut Env, activity: &JObject, request: u64, wanted: Wanted) -> Result<()> {
    match wanted {
        Wanted::Photo { front, max_side } => open_camera(env, activity, request, front, max_side),
        Wanted::Audio { seconds } => start_recording(env, activity, request, seconds),
    }
}

fn after_answer(env: &mut Env, request: u64, wanted: Wanted, delay_ms: i64) -> Result<()> {
    java::on_main_after(env, delay_ms, move |env| {
        if current()
            .as_ref()
            .is_none_or(|capture| capture.request != request)
        {
            return Ok(());
        }

        let Some(activity) = activities::main(env)? else {
            fail(request, "unavailable");
            return Ok(());
        };

        if allowed(env, &activity, wanted.permission())? {
            return guarded(env, &activity, request, wanted);
        }

        let answered = env
            .call_method(
                &activity,
                jni::jni_str!("hasWindowFocus"),
                jni::jni_sig!("()Z"),
                &[],
            )?
            .z()?;

        if answered {
            fail(request, "denied");
            return Ok(());
        }

        after_answer(env, request, wanted, TICK_MS)
    })
}

fn guarded(env: &mut Env, activity: &JObject, request: u64, wanted: Wanted) -> Result<()> {
    let begun = begin(env, activity, request, wanted);

    if begun.is_err() {
        fail(request, "unavailable");
    }

    begun
}

fn start(env: &mut Env, request: u64, wanted: Wanted) -> Result<()> {
    java::on_main(env, move |env| {
        let Some(activity) = activities::usable_main(env)? else {
            fail(request, "unavailable");
            return Ok(());
        };

        if current().is_some() || in_a_call(env, &activity)? {
            std::thread::spawn(move || app::complete_capture(request, Err("busy")));
            return Ok(());
        }

        *current() = Some(Capture {
            request,
            stage: Stage::Asking,
        });

        if allowed(env, &activity, wanted.permission())? {
            return guarded(env, &activity, request, wanted);
        }

        ask(env, &activity, wanted.permission())?;
        after_answer(env, request, wanted, FIRST_LOOK_MS)
    })
}

pub fn photo(env: &mut Env, request: u64, front: bool, max_side: i64) -> Result<()> {
    let max_side = i32::try_from(max_side).unwrap_or(i32::MAX);

    start(env, request, Wanted::Photo { front, max_side })
}

pub fn record(env: &mut Env, request: u64, seconds: i64) -> Result<()> {
    let seconds = u64::try_from(seconds).unwrap_or(1);

    start(env, request, Wanted::Audio { seconds })
}

fn open_camera(
    env: &mut Env,
    activity: &JObject,
    request: u64,
    front: bool,
    max_side: i32,
) -> Result<()> {
    let collection = env
        .get_static_field(
            jni::jni_str!("android/provider/MediaStore$Images$Media"),
            jni::jni_str!("EXTERNAL_CONTENT_URI"),
            jni::jni_sig!("Landroid/net/Uri;"),
        )?
        .l()?;
    let name = format!("astral-capture-{request}.jpg");
    let values = intents::content_values(
        env,
        &[
            ("_display_name", name.as_str()),
            ("mime_type", "image/jpeg"),
        ],
    )?;
    let resolver = content::resolver(env, activity)?;
    let uri = env
        .call_method(
            &resolver,
            jni::jni_str!("insert"),
            jni::jni_sig!("(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;"),
            &[JValue::Object(&collection), JValue::Object(&values)],
        )?
        .l()?;

    if uri.is_null() {
        fail(request, "unavailable");
        return Ok(());
    }

    let held = java::keep(env, &uri)?;
    *current() = Some(Capture {
        request,
        stage: Stage::Camera {
            uri: held.clone(),
            max_side,
        },
    });
    let opened = launch_camera(env, activity, &uri, front);

    if let Err(error) = opened {
        let described = java::describe_failure(env, &error);
        log(&format!("Failed to open the camera: {described}"));
        delete(env, &resolver, held.as_obj());
        fail(request, "unavailable");
    }

    Ok(())
}

fn launch_camera(env: &mut Env, activity: &JObject, uri: &JObject, front: bool) -> Result<()> {
    let intent = intents::new(env, ACTION_IMAGE_CAPTURE)?;
    let key = env.new_string(EXTRA_OUTPUT)?;
    env.call_method(
        &intent,
        jni::jni_str!("putExtra"),
        jni::jni_sig!("(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;"),
        &[JValue::Object(&key), JValue::Object(uri)],
    )?;
    intents::put_int(env, &intent, CAMERA_FACING, i32::from(front))?;
    intents::grant_uri_access(env, &intent)?;
    intents::start_for_result(env, activity, &intent, CAMERA_REQUEST)
}

fn delete(env: &mut Env, resolver: &JObject, uri: &JObject) {
    let nothing = JObject::null();
    java::attempt(env, |env| {
        env.call_method(
            resolver,
            jni::jni_str!("delete"),
            jni::jni_sig!("(Landroid/net/Uri;Ljava/lang/String;[Ljava/lang/String;)I"),
            &[
                JValue::Object(uri),
                JValue::Object(&nothing),
                JValue::Object(&nothing),
            ],
        )
    });
}

fn library_intent<'local>(env: &mut Env<'local>) -> Result<JObject<'local>> {
    if java::sdk_level(env)? < SDK_13 {
        return intents::openable_document(env, intents::ACTION_OPEN_DOCUMENT, ANY_IMAGE);
    }

    let intent = intents::new(env, ACTION_PICK_IMAGES)?;
    let kind = env.new_string(ANY_IMAGE)?;
    env.call_method(
        &intent,
        jni::jni_str!("setType"),
        jni::jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&kind)],
    )?;

    Ok(intent)
}

pub fn pick_photo(env: &mut Env, request: u64, max_side: i64) -> Result<()> {
    let max_side = i32::try_from(max_side).unwrap_or(i32::MAX);
    java::on_main(env, move |env| {
        let Some(activity) = activities::usable_main(env)? else {
            fail(request, "unavailable");
            return Ok(());
        };

        if current()
            .as_ref()
            .is_some_and(|capture| !matches!(capture.stage, Stage::Library { .. }))
        {
            std::thread::spawn(move || app::complete_capture(request, Err("busy")));
            return Ok(());
        }

        *current() = Some(Capture {
            request,
            stage: Stage::Library { max_side },
        });
        let opened = library_intent(env)
            .and_then(|intent| intents::start_for_result(env, &activity, &intent, LIBRARY_REQUEST));

        if let Err(error) = opened {
            let described = java::describe_failure(env, &error);
            log(&format!("Failed to open the photo picker: {described}"));
            fail(request, "unavailable");
        }

        Ok(())
    })
}

pub fn library_result(env: &mut Env, activity: &JObject, picked: Option<&JObject>) -> Result<()> {
    let taken = current().take_if(|capture| matches!(capture.stage, Stage::Library { .. }));

    let Some(Capture {
        request,
        stage: Stage::Library { max_side },
    }) = taken
    else {
        return Ok(());
    };

    let Some(uri) = picked else {
        fail(request, "cancelled");
        return Ok(());
    };

    let resolver = content::resolver(env, activity)?;
    let resolver = java::keep(env, resolver)?;
    let uri = java::keep(env, uri)?;
    let vm = env.get_java_vm()?;

    std::thread::spawn(move || {
        let _ = java::attached(&vm, |env| {
            let photo = java::attempt(env, |env| {
                read_photo(env, resolver.as_obj(), uri.as_obj(), max_side)
            })
            .flatten();
            deliver(request, photo.as_ref().ok_or("unavailable"));
        });
    });

    Ok(())
}

fn deliver(request: u64, photo: core::result::Result<&Photo, &str>) {
    app::complete_capture(
        request,
        photo.map(|photo| Captured {
            data: &photo.data,
            format: "jpg",
            width: i64::from(photo.width),
            height: i64::from(photo.height),
            duration_ms: 0,
        }),
    );
}

pub fn camera_result(env: &mut Env, activity: &JObject, result: i32) -> Result<()> {
    let taken = current().take_if(|capture| matches!(capture.stage, Stage::Camera { .. }));

    let Some(Capture {
        request,
        stage: Stage::Camera { uri, max_side },
    }) = taken
    else {
        return Ok(());
    };

    let resolver = content::resolver(env, activity)?;
    let resolver = java::keep(env, resolver)?;
    let vm = env.get_java_vm()?;

    std::thread::spawn(move || {
        let _ = java::attached(&vm, |env| {
            let photo = if result == RESULT_OK {
                java::attempt(env, |env| {
                    read_photo(env, resolver.as_obj(), uri.as_obj(), max_side)
                })
                .flatten()
                .ok_or("unavailable")
            } else {
                Err("cancelled")
            };

            delete(env, resolver.as_obj(), uri.as_obj());
            deliver(request, photo.as_ref().map_err(|reason| *reason));
        });
    });

    Ok(())
}

struct Photo {
    data: Vec<u8>,
    width: i32,
    height: i32,
}

fn open_stream<'local>(
    env: &mut Env<'local>,
    resolver: &JObject,
    uri: &JObject,
) -> Result<JObject<'local>> {
    env.call_method(
        resolver,
        jni::jni_str!("openInputStream"),
        jni::jni_sig!("(Landroid/net/Uri;)Ljava/io/InputStream;"),
        &[JValue::Object(uri)],
    )?
    .l()
}

fn turned_degrees(env: &mut Env, resolver: &JObject, uri: &JObject) -> Result<f32> {
    let stream = open_stream(env, resolver, uri)?;
    let exif = env.new_object(
        jni::jni_str!("android/media/ExifInterface"),
        jni::jni_sig!("(Ljava/io/InputStream;)V"),
        &[JValue::Object(&stream)],
    )?;
    let tag = env.new_string("Orientation")?;
    let orientation = env
        .call_method(
            &exif,
            jni::jni_str!("getAttributeInt"),
            jni::jni_sig!("(Ljava/lang/String;I)I"),
            &[JValue::Object(&tag), JValue::Int(EXIF_NORMAL)],
        )?
        .i()?;
    content::close(env, &stream);

    Ok(match orientation {
        EXIF_UPSIDE_DOWN => 180.0,
        EXIF_CLOCKWISE => 90.0,
        EXIF_COUNTERCLOCKWISE => 270.0,
        _ => 0.0,
    })
}

fn sides(env: &mut Env, bitmap: &JObject) -> Result<(i32, i32)> {
    Ok((
        env.call_method(bitmap, jni::jni_str!("getWidth"), jni::jni_sig!("()I"), &[])?
            .i()?,
        env.call_method(
            bitmap,
            jni::jni_str!("getHeight"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?,
    ))
}

fn upright<'local>(
    env: &mut Env<'local>,
    bitmap: &JObject,
    degrees: f32,
    max_side: i32,
) -> Result<JObject<'local>> {
    let (width, height) = sides(env, bitmap)?;
    let scale = (max_side as f32 / width.max(height) as f32).min(1.0);
    let matrix = env.new_object(
        jni::jni_str!("android/graphics/Matrix"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    env.call_method(
        &matrix,
        jni::jni_str!("postScale"),
        jni::jni_sig!("(FF)Z"),
        &[JValue::Float(scale), JValue::Float(scale)],
    )?;
    env.call_method(
        &matrix,
        jni::jni_str!("postRotate"),
        jni::jni_sig!("(F)Z"),
        &[JValue::Float(degrees)],
    )?;

    env.call_static_method(
        jni::jni_str!("android/graphics/Bitmap"),
        jni::jni_str!("createBitmap"),
        jni::jni_sig!(
            "(Landroid/graphics/Bitmap;IIIILandroid/graphics/Matrix;Z)Landroid/graphics/Bitmap;"
        ),
        &[
            JValue::Object(bitmap),
            JValue::Int(0),
            JValue::Int(0),
            JValue::Int(width),
            JValue::Int(height),
            JValue::Object(&matrix),
            JValue::Bool(true),
        ],
    )?
    .l()
}

fn read_photo(
    env: &mut Env,
    resolver: &JObject,
    uri: &JObject,
    max_side: i32,
) -> Result<Option<Photo>> {
    let stream = open_stream(env, resolver, uri)?;
    let bytes = content::read_stream(env, &stream)?;
    let degrees = java::attempt(env, |env| turned_degrees(env, resolver, uri)).unwrap_or(0.0);

    let Some(bitmap) = bitmaps::decode_scaled(env, &bytes, max_side.saturating_mul(2))? else {
        return Ok(None);
    };

    let bitmap = upright(env, &bitmap, degrees, max_side)?;
    let (width, height) = sides(env, &bitmap)?;
    let output = env.new_object(
        jni::jni_str!("java/io/ByteArrayOutputStream"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    let format = env
        .get_static_field(
            jni::jni_str!("android/graphics/Bitmap$CompressFormat"),
            jni::jni_str!("JPEG"),
            jni::jni_sig!("Landroid/graphics/Bitmap$CompressFormat;"),
        )?
        .l()?;
    let written = env
        .call_method(
            &bitmap,
            jni::jni_str!("compress"),
            jni::jni_sig!("(Landroid/graphics/Bitmap$CompressFormat;ILjava/io/OutputStream;)Z"),
            &[
                JValue::Object(&format),
                JValue::Int(JPEG_QUALITY),
                JValue::Object(&output),
            ],
        )?
        .z()?;

    if !written {
        return Ok(None);
    }

    let data = crate::runtime::java::typed::<JByteArray>(
        env.call_method(
            &output,
            jni::jni_str!("toByteArray"),
            jni::jni_sig!("()[B"),
            &[],
        )?
        .l()?,
    );

    Ok(Some(Photo {
        data: env.convert_byte_array(&data)?,
        width,
        height,
    }))
}

fn new_recorder<'local>(env: &mut Env<'local>, activity: &JObject) -> Result<JObject<'local>> {
    if java::sdk_level(env)? >= SDK_12 {
        return env.new_object(
            jni::jni_str!("android/media/MediaRecorder"),
            jni::jni_sig!("(Landroid/content/Context;)V"),
            &[JValue::Object(activity)],
        );
    }

    env.new_object(
        jni::jni_str!("android/media/MediaRecorder"),
        jni::jni_sig!("()V"),
        &[],
    )
}

fn start_recorder<'local>(
    env: &mut Env<'local>,
    activity: &JObject,
    file: &std::path::Path,
) -> Result<JObject<'local>> {
    let recorder = new_recorder(env, activity)?;

    for (setter, value) in [
        ("setAudioSource", FROM_MICROPHONE),
        ("setOutputFormat", MPEG_4),
        ("setAudioEncoder", AAC),
        ("setAudioSamplingRate", SAMPLE_RATE),
        ("setAudioEncodingBitRate", BIT_RATE),
    ] {
        env.call_method(
            &recorder,
            crate::runtime::java::name(setter),
            jni::jni_sig!("(I)V"),
            &[JValue::Int(value)],
        )?;
    }

    let path = env.new_string(file.to_string_lossy())?;
    env.call_method(
        &recorder,
        jni::jni_str!("setOutputFile"),
        jni::jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&path)],
    )?;
    env.call_method(
        &recorder,
        jni::jni_str!("prepare"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    env.call_method(&recorder, jni::jni_str!("start"), jni::jni_sig!("()V"), &[])?;

    Ok(recorder)
}

fn clock(seconds: u64) -> String {
    format!(
        "{}:{:02}",
        seconds / SECONDS_PER_MINUTE,
        seconds % SECONDS_PER_MINUTE
    )
}

fn start_recording(env: &mut Env, activity: &JObject, request: u64, seconds: u64) -> Result<()> {
    let folder = env
        .call_method(
            activity,
            jni::jni_str!("getCacheDir"),
            jni::jni_sig!("()Ljava/io/File;"),
            &[],
        )?
        .l()?;
    let folder = env
        .call_method(
            &folder,
            jni::jni_str!("getAbsolutePath"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    let file =
        PathBuf::from(java::text(env, &folder)?).join(format!("astral-recording-{request}.m4a"));
    let recorder = start_recorder(env, activity, &file)?;
    let builder = dialogs::builder(env, activity)?;
    dialogs::set_text(env, &builder, "setTitle", "Recording")?;
    dialogs::set_text(
        env,
        &builder,
        "setMessage",
        &format!("0:00 / {}", clock(seconds)),
    )?;
    env.call_method(
        &builder,
        jni::jni_str!("setCancelable"),
        jni::jni_sig!("(Z)Landroid/app/AlertDialog$Builder;"),
        &[JValue::Bool(false)],
    )?;
    dialogs::button(env, &builder, "setPositiveButton", "Stop", move |env| {
        finish(env, request, true);
    })?;
    dialogs::button(env, &builder, "setNegativeButton", "Cancel", move |env| {
        finish(env, request, false);
    })?;
    let dialog = env
        .call_method(
            &builder,
            jni::jni_str!("show"),
            jni::jni_sig!("()Landroid/app/AlertDialog;"),
            &[],
        )?
        .l()?;

    let stage = Stage::Recording {
        recorder: java::keep(env, recorder)?,
        dialog: java::keep(env, dialog)?,
        file,
        started: Instant::now(),
        seconds,
    };

    *current() = Some(Capture { request, stage });

    tick(env, request)
}

fn tick(env: &mut Env, request: u64) -> Result<()> {
    java::on_main_after(env, TICK_MS, move |env| {
        let shown = match current().as_ref() {
            Some(Capture {
                request: held,
                stage:
                    Stage::Recording {
                        dialog,
                        started,
                        seconds,
                        ..
                    },
            }) if *held == request => Some((dialog.clone(), started.elapsed().as_secs(), *seconds)),
            _ => None,
        };

        let Some((dialog, elapsed, seconds)) = shown else {
            return Ok(());
        };

        if elapsed >= seconds {
            finish(env, request, true);
            return Ok(());
        }

        let message = env.new_string(format!("{} / {}", clock(elapsed), clock(seconds)))?;
        env.call_method(
            dialog.as_obj(),
            jni::jni_str!("setMessage"),
            jni::jni_sig!("(Ljava/lang/CharSequence;)V"),
            &[JValue::Object(&message)],
        )?;

        tick(env, request)
    })
}

fn finish(env: &mut Env, request: u64, keep: bool) {
    let Some(capture) = take(request) else {
        return;
    };

    let Stage::Recording {
        recorder,
        dialog,
        file,
        started,
        ..
    } = capture.stage
    else {
        return;
    };

    let duration_ms = i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX);
    let stopped = java::attempt(env, |env| {
        env.call_method(
            recorder.as_obj(),
            jni::jni_str!("stop"),
            jni::jni_sig!("()V"),
            &[],
        )
    })
    .is_some();
    java::attempt(env, |env| {
        env.call_method(
            recorder.as_obj(),
            jni::jni_str!("release"),
            jni::jni_sig!("()V"),
            &[],
        )
    });
    java::attempt(env, |env| {
        env.call_method(
            dialog.as_obj(),
            jni::jni_str!("dismiss"),
            jni::jni_sig!("()V"),
            &[],
        )
    });

    std::thread::spawn(move || {
        let data = std::fs::read(&file);
        let _ = std::fs::remove_file(&file);

        let outcome = match &data {
            _ if !keep => Err("cancelled"),
            Ok(data) if stopped => Ok(Captured {
                data,
                format: "m4a",
                width: 0,
                height: 0,
                duration_ms,
            }),
            _ => Err("unavailable"),
        };

        app::complete_capture(request, outcome);
    });
}

pub fn stop(env: &mut Env, request: u64) -> Result<()> {
    java::on_main(env, move |env| {
        finish(env, request, true);
        Ok(())
    })
}

pub fn cancel(env: &mut Env, request: u64) -> Result<()> {
    java::on_main(env, move |env| {
        let camera = current()
            .as_ref()
            .filter(|capture| capture.request == request)
            .is_some_and(|capture| matches!(capture.stage, Stage::Camera { .. }));

        if camera {
            if let Some(activity) = activities::main(env)? {
                env.call_method(
                    &activity,
                    jni::jni_str!("finishActivity"),
                    jni::jni_sig!("(I)V"),
                    &[JValue::Int(CAMERA_REQUEST)],
                )?;
            }

            return Ok(());
        }

        finish(env, request, false);

        Ok(())
    })
}
