use std::sync::OnceLock;

use crate::runtime::java::GlobalRef;
use astral_core::app;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use crate::runtime::bridge::log;
use crate::runtime::java;

const GG_SANS: &str = "fonts/ggsans-";
const FONT_SLANT_UPRIGHT: i32 = 0;
const FONT_SLANT_ITALIC: i32 = 1;

static ASSET_PATHS: OnceLock<GlobalRef> = OnceLock::new();

fn asset_paths(env: &mut Env) -> Result<&'static GlobalRef> {
    if let Some(paths) = ASSET_PATHS.get() {
        return Ok(paths);
    }

    let weak = env.new_object(
        jni::jni_str!("java/util/WeakHashMap"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    let synchronized = env
        .call_static_method(
            jni::jni_str!("java/util/Collections"),
            jni::jni_str!("synchronizedMap"),
            jni::jni_sig!("(Ljava/util/Map;)Ljava/util/Map;"),
            &[JValue::Object(&weak)],
        )?
        .l()?;
    let global = java::keep(env, synchronized)?;

    Ok(ASSET_PATHS.get_or_init(|| global))
}

fn remember_path(env: &mut Env, chain: &JObject) -> Result<()> {
    let path = java::argument(env, chain, 1)?;

    if !java::text(env, &path)?.starts_with(GG_SANS) {
        return Ok(());
    }

    let builder = java::this_object(env, chain)?;
    let paths = asset_paths(env)?;
    env.call_method(
        paths.as_obj(),
        jni::jni_str!("put"),
        jni::jni_sig!("(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;"),
        &[JValue::Object(&builder), JValue::Object(&path)],
    )?;

    Ok(())
}

fn requested_path(env: &mut Env, chain: &JObject) -> Result<String> {
    let builder = java::this_object(env, chain)?;
    let paths = asset_paths(env)?;
    let path = env
        .call_method(
            paths.as_obj(),
            jni::jni_str!("get"),
            jni::jni_sig!("(Ljava/lang/Object;)Ljava/lang/Object;"),
            &[JValue::Object(&builder)],
        )?
        .l()?;

    java::text(env, &path)
}

fn replacement<'local>(env: &mut Env<'local>, requested: &str) -> Result<Option<JObject<'local>>> {
    let Some(found) = app::fonts::replacement(requested) else {
        return Ok(None);
    };

    let file = found.face.file.as_str();

    if file.is_empty() || !std::path::Path::new(file).is_file() {
        return Ok(None);
    }

    let weight = i32::from(found.weight);

    let slant = if found.italic {
        FONT_SLANT_ITALIC
    } else {
        FONT_SLANT_UPRIGHT
    };

    let path = env.new_string(file)?;
    let file = env.new_object(
        jni::jni_str!("java/io/File"),
        jni::jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&path)],
    )?;
    let builder = env.new_object(
        jni::jni_str!("android/graphics/fonts/Font$Builder"),
        jni::jni_sig!("(Ljava/io/File;)V"),
        &[JValue::Object(&file)],
    )?;
    env.call_method(
        &builder,
        jni::jni_str!("setWeight"),
        jni::jni_sig!("(I)Landroid/graphics/fonts/Font$Builder;"),
        &[JValue::Int(weight)],
    )?;
    env.call_method(
        &builder,
        jni::jni_str!("setSlant"),
        jni::jni_sig!("(I)Landroid/graphics/fonts/Font$Builder;"),
        &[JValue::Int(slant)],
    )?;

    Ok(Some(
        env.call_method(
            &builder,
            jni::jni_str!("build"),
            jni::jni_sig!("()Landroid/graphics/fonts/Font;"),
            &[],
        )?
        .l()?,
    ))
}

fn replaced_font<'local>(env: &mut Env<'local>, chain: &JObject) -> Option<JObject<'local>> {
    let requested = requested_path(env, chain)
        .ok()
        .filter(|path| !path.is_empty())?;

    match replacement(env, &requested) {
        Ok(font) => font,
        Err(error) => {
            let described = java::describe_failure(env, &error);
            log(&format!(
                "Failed to load the font pack face for {requested}: {described}"
            ));
            None
        }
    }
}

pub fn install(env: &mut Env) -> Result<()> {
    let builder = env.find_class(jni::jni_str!("android/graphics/fonts/Font$Builder"))?;
    let assets = env.find_class(jni::jni_str!("android/content/res/AssetManager"))?;
    let string = env.find_class(jni::jni_str!("java/lang/String"))?;
    let parameters = java::class_array(env, &[&assets, &string])?;
    let from_asset = env
        .call_method(
            &builder,
            jni::jni_str!("getDeclaredConstructor"),
            jni::jni_sig!("([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;"),
            &[JValue::Object(&parameters)],
        )?
        .l()?;
    asset_paths(env)?;
    java::hook(env, &from_asset, |env, chain| {
        let result = java::proceed(env, chain)?;
        let remembered = remember_path(env, chain);
        java::log_failure(env, "remember a font asset path", remembered);
        Ok(result)
    })?;
    let build = java::declared_method(env, &builder, "build", &[])?;

    java::hook(env, &build, |env, chain| match replaced_font(env, chain) {
        Some(font) => Ok(font),
        None => java::proceed(env, chain),
    })
}
