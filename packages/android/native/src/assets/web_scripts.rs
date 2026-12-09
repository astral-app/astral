use std::collections::HashSet;
use std::sync::Mutex;

use jni::JNIEnv;
use jni::errors::{Error, Result};
use jni::objects::{JClass, JObject, JValue};

use crate::runtime::java;

static HOOKED: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static FRAMED: Mutex<Option<HashSet<i32>>> = Mutex::new(None);

const GLUE: &str = "org.chromium.support_lib_glue.SupportLibReflectionUtil";
const FACTORY_BOUNDARY: &str =
    "org.chromium.support_lib_boundary.WebViewProviderFactoryBoundaryInterface";
const PROVIDER_BOUNDARY: &str =
    "org.chromium.support_lib_boundary.WebViewProviderBoundaryInterface";
const DOCUMENT_START_FEATURE: &str = "DOCUMENT_START_SCRIPT:1";
const FIRST_WEB_VIEW_LOADER_SDK: i32 = 28;
const INVOKE: &str =
    "(Ljava/lang/Object;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;";

fn identity(env: &mut JNIEnv, object: &JObject) -> Result<i32> {
    env.call_static_method(
        "java/lang/System",
        "identityHashCode",
        "(Ljava/lang/Object;)I",
        &[JValue::Object(object)],
    )?
    .i()
}

fn framed(key: i32) -> bool {
    FRAMED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .is_some_and(|views| views.contains(&key))
}

fn mark_framed(key: i32) {
    FRAMED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get_or_insert_with(HashSet::new)
        .insert(key);
}

fn chromium_class<'local>(
    env: &mut JNIEnv<'local>,
    loader: &JObject,
    name: &str,
) -> Result<JClass<'local>> {
    let name = env.new_string(name)?;
    let class = env
        .call_static_method(
            "java/lang/Class",
            "forName",
            "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
            &[
                JValue::Object(&name),
                JValue::Bool(0),
                JValue::Object(loader),
            ],
        )?
        .l()?;
    Ok(JClass::from(class))
}

fn boundary_method<'local>(
    env: &mut JNIEnv<'local>,
    class: &JClass,
    name: &str,
    parameters: &[&JClass],
) -> Result<JObject<'local>> {
    let name = env.new_string(name)?;
    let parameters = java::class_array(env, parameters)?;
    env.call_method(
        class,
        "getMethod",
        "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
        &[JValue::Object(&name), JValue::Object(&parameters)],
    )?
    .l()
}

fn call_boundary<'local>(
    env: &mut JNIEnv<'local>,
    handler: &JObject,
    method: &JObject,
    arguments: &[&JObject],
) -> Result<JObject<'local>> {
    let length = i32::try_from(arguments.len()).unwrap_or(i32::MAX);
    let array = env.new_object_array(length, "java/lang/Object", JObject::null())?;
    for (index, argument) in arguments.iter().enumerate() {
        env.set_object_array_element(&array, i32::try_from(index).unwrap_or(i32::MAX), argument)?;
    }
    env.call_method(
        handler,
        "invoke",
        INVOKE,
        &[
            JValue::Object(&JObject::null()),
            JValue::Object(method),
            JValue::Object(&array),
        ],
    )?
    .l()
}

fn supports_document_start(env: &mut JNIEnv, factory: &JObject, boundary: &JClass) -> Result<bool> {
    let features = boundary_method(env, boundary, "getSupportedFeatures", &[])?;
    let list = call_boundary(env, factory, &features, &[])?;
    if list.is_null() {
        return Ok(false);
    }
    let list = jni::objects::JObjectArray::from(list);
    for index in 0..env.get_array_length(&list)? {
        let feature = env.get_object_array_element(&list, index)?;
        if java::text(env, &feature)? == DOCUMENT_START_FEATURE {
            return Ok(true);
        }
    }
    Ok(false)
}

fn add_document_start(env: &mut JNIEnv, view: &JObject, script: &str) -> Result<bool> {
    if java::sdk_level(env)? < FIRST_WEB_VIEW_LOADER_SDK {
        return Ok(false);
    }
    let loader = env
        .call_static_method(
            "android/webkit/WebView",
            "getWebViewClassLoader",
            "()Ljava/lang/ClassLoader;",
            &[],
        )?
        .l()?;
    let glue = chromium_class(env, &loader, GLUE)?;
    let create_factory = java::declared_method(env, &glue, "createWebViewProviderFactory", &[])?;
    let factory = env
        .call_method(
            &create_factory,
            "invoke",
            "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
            &[
                JValue::Object(&JObject::null()),
                JValue::Object(&JObject::null()),
            ],
        )?
        .l()?;
    let factory_boundary = chromium_class(env, &loader, FACTORY_BOUNDARY)?;
    if factory.is_null() || !supports_document_start(env, &factory, &factory_boundary)? {
        return Ok(false);
    }
    let web_view = java::framework_class(env, "android/webkit/WebView")?;
    let create_web_view = boundary_method(env, &factory_boundary, "createWebView", &[&web_view])?;
    let provider = call_boundary(env, &factory, &create_web_view, &[view])?;
    let provider_boundary = chromium_class(env, &loader, PROVIDER_BOUNDARY)?;
    let string = java::framework_class(env, "java/lang/String")?;
    let strings = env.find_class("[Ljava/lang/String;")?;
    let add = boundary_method(
        env,
        &provider_boundary,
        "addDocumentStartJavaScript",
        &[&string, &strings],
    )?;
    let script = env.new_string(script)?;
    let every_origin = env.new_string("*")?;
    let origins = env.new_object_array(1, "java/lang/String", &every_origin)?;
    call_boundary(env, &provider, &add, &[&script, &origins])?;
    Ok(true)
}

fn inject_into_frames(env: &mut JNIEnv, chain: &JObject) -> Result<()> {
    let view = java::this_object(env, chain)?;
    let script = astral_core::lua::host::web_scripts::running_document_script();
    if view.is_null() || script.is_empty() {
        return Ok(());
    }
    let key = identity(env, &view)?;
    if framed(key) {
        return Ok(());
    }
    if java::attempt(env, |env| add_document_start(env, &view, &script)) == Some(true) {
        mark_framed(key);
    }
    Ok(())
}

fn page_started<'local>(
    env: &mut JNIEnv<'local>,
    client: &JObject,
) -> Result<Option<JObject<'local>>> {
    let web_view = java::framework_class(env, "android/webkit/WebView")?;
    let string = java::framework_class(env, "java/lang/String")?;
    let bitmap = java::framework_class(env, "android/graphics/Bitmap")?;
    let mut current = env.get_object_class(client)?;
    while !current.is_null() {
        match java::declared_method(
            env,
            &current,
            "onPageStarted",
            &[&web_view, &string, &bitmap],
        ) {
            Ok(method) => return Ok(Some(method)),
            Err(Error::JavaException) => env.exception_clear()?,
            Err(other) => return Err(other),
        }
        current = JClass::from(
            env.call_method(&current, "getSuperclass", "()Ljava/lang/Class;", &[])?
                .l()?,
        );
    }
    Ok(None)
}

fn first_time(env: &mut JNIEnv, method: &JObject) -> Result<bool> {
    let described = env
        .call_method(method, "toString", "()Ljava/lang/String;", &[])?
        .l()?;
    let described = java::text(env, &described)?;
    Ok(HOOKED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get_or_insert_with(HashSet::new)
        .insert(described))
}

fn run_script(env: &mut JNIEnv, chain: &JObject) -> Result<()> {
    let view = java::argument(env, chain, 0)?;
    let script = astral_core::lua::host::web_scripts::running_document_script();
    if view.is_null() || script.is_empty() {
        return Ok(());
    }
    let key = identity(env, &view)?;
    if framed(key) {
        return Ok(());
    }
    let script = env.new_string(script)?;
    env.call_method(
        &view,
        "evaluateJavascript",
        "(Ljava/lang/String;Landroid/webkit/ValueCallback;)V",
        &[JValue::Object(&script), JValue::Object(&JObject::null())],
    )?;
    Ok(())
}

fn hook_page_start(env: &mut JNIEnv, client: &JObject) -> Result<()> {
    if client.is_null() {
        return Ok(());
    }
    let Some(method) = page_started(env, client)? else {
        return Ok(());
    };
    if !first_time(env, &method)? {
        return Ok(());
    }
    java::hook(env, &method, |env, chain| {
        let result = java::proceed(env, chain)?;
        let ran = run_script(env, chain);
        java::log_failure(env, "run plugin web scripts", ran);
        Ok(result)
    })
}

pub fn install(env: &mut JNIEnv) -> Result<()> {
    let web_view = env.find_class("android/webkit/WebView")?;
    let client = env.find_class("android/webkit/WebViewClient")?;
    let set_client = java::declared_method(env, &web_view, "setWebViewClient", &[&client])?;
    java::hook(env, &set_client, |env, chain| {
        let client = java::argument(env, chain, 0)?;
        let hooked = hook_page_start(env, &client);
        java::log_failure(env, "hook a web page's start", hooked);
        let framed = inject_into_frames(env, chain);
        java::log_failure(env, "add plugin web scripts to every frame", framed);
        java::proceed(env, chain)
    })
}
