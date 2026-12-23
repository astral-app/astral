use jni::Env;
use jni::errors::{Error, Result};
use jni::objects::{JClass, JObject, JObjectArray, JValue};

use crate::runtime::seen::Seen;
use crate::runtime::{java, reflection};

static HOOKED: Seen<String> = Seen::new();
static FRAMED: Seen<i32> = Seen::new();

const GLUE: &str = "org.chromium.support_lib_glue.SupportLibReflectionUtil";

const FACTORY_BOUNDARY: &str =
    "org.chromium.support_lib_boundary.WebViewProviderFactoryBoundaryInterface";

const PROVIDER_BOUNDARY: &str =
    "org.chromium.support_lib_boundary.WebViewProviderBoundaryInterface";

const DOCUMENT_START_FEATURE: &str = "DOCUMENT_START_SCRIPT:1";
const FIRST_WEB_VIEW_LOADER_SDK: i32 = 28;

const INVOKE: &str =
    "(Ljava/lang/Object;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;";

fn identity(env: &mut Env, object: &JObject) -> Result<i32> {
    env.call_static_method(
        jni::jni_str!("java/lang/System"),
        jni::jni_str!("identityHashCode"),
        jni::jni_sig!("(Ljava/lang/Object;)I"),
        &[JValue::Object(object)],
    )?
    .i()
}

fn unframed_script(env: &mut Env, view: &JObject) -> Result<Option<(i32, String)>> {
    let script = astral_core::lua::host::web_scripts::running_document_script();

    if view.is_null() || script.is_empty() {
        return Ok(None);
    }

    let key = identity(env, view)?;

    Ok((!FRAMED.contains(&key)).then_some((key, script)))
}

fn call_boundary<'local>(
    env: &mut Env<'local>,
    handler: &JObject,
    method: &JObject,
    arguments: &[&JObject],
) -> Result<JObject<'local>> {
    let array = reflection::object_array(env, arguments)?;

    env.call_method(
        handler,
        jni::jni_str!("invoke"),
        crate::runtime::java::signature(INVOKE)?.method_signature(),
        &[
            JValue::Object(&JObject::null()),
            JValue::Object(method),
            JValue::Object(&array),
        ],
    )?
    .l()
}

fn supports_document_start(env: &mut Env, factory: &JObject, boundary: &JClass) -> Result<bool> {
    let features = reflection::method_named(env, boundary, "getSupportedFeatures", &[])?;
    let list = call_boundary(env, factory, &features, &[])?;

    if list.is_null() {
        return Ok(false);
    }

    let list = crate::runtime::java::typed::<JObjectArray>(list);

    for index in 0..list.len(env)? {
        let feature = list.get_element(env, index)?;

        if java::text(env, &feature)? == DOCUMENT_START_FEATURE {
            return Ok(true);
        }
    }

    Ok(false)
}

fn add_document_start(env: &mut Env, view: &JObject, script: &str) -> Result<bool> {
    if java::sdk_level(env)? < FIRST_WEB_VIEW_LOADER_SDK {
        return Ok(false);
    }

    let loader = env
        .call_static_method(
            jni::jni_str!("android/webkit/WebView"),
            jni::jni_str!("getWebViewClassLoader"),
            jni::jni_sig!("()Ljava/lang/ClassLoader;"),
            &[],
        )?
        .l()?;
    let glue = java::class_in(env, &loader, GLUE, false)?;
    let create_factory = java::declared_method(env, &glue, "createWebViewProviderFactory", &[])?;
    let factory = env
        .call_method(
            &create_factory,
            jni::jni_str!("invoke"),
            jni::jni_sig!("(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;"),
            &[
                JValue::Object(&JObject::null()),
                JValue::Object(&JObject::null()),
            ],
        )?
        .l()?;
    let factory_boundary = java::class_in(env, &loader, FACTORY_BOUNDARY, false)?;

    if factory.is_null() || !supports_document_start(env, &factory, &factory_boundary)? {
        return Ok(false);
    }

    let web_view = java::framework_class(env, "android/webkit/WebView")?;
    let create_web_view =
        reflection::method_named(env, &factory_boundary, "createWebView", &[&web_view])?;
    let provider = call_boundary(env, &factory, &create_web_view, &[view])?;
    let provider_boundary = java::class_in(env, &loader, PROVIDER_BOUNDARY, false)?;
    let string = java::framework_class(env, "java/lang/String")?;
    let strings = env.find_class(jni::jni_str!("[Ljava/lang/String;"))?;
    let add = reflection::method_named(
        env,
        &provider_boundary,
        "addDocumentStartJavaScript",
        &[&string, &strings],
    )?;
    let script = env.new_string(script)?;
    let every_origin = env.new_string("*")?;
    let origins = env.new_object_array(1, jni::jni_str!("java/lang/String"), &every_origin)?;
    call_boundary(env, &provider, &add, &[&script, &origins])?;

    Ok(true)
}

fn inject_into_frames(env: &mut Env, chain: &JObject) -> Result<()> {
    let view = java::this_object(env, chain)?;

    let Some((key, script)) = unframed_script(env, &view)? else {
        return Ok(());
    };

    if java::attempt(env, |env| add_document_start(env, &view, &script)) == Some(true) {
        FRAMED.first(key);
    }

    Ok(())
}

fn page_started<'local>(
    env: &mut Env<'local>,
    client: &JObject,
) -> Result<Option<JObject<'local>>> {
    let web_view = java::framework_class(env, "android/webkit/WebView")?;
    let string = java::framework_class(env, "java/lang/String")?;
    let bitmap = java::framework_class(env, "android/graphics/Bitmap")?;
    let mut current = Some(env.get_object_class(client)?);

    while let Some(class) = current {
        match java::declared_method(env, &class, "onPageStarted", &[&web_view, &string, &bitmap]) {
            Ok(method) => return Ok(Some(method)),
            Err(Error::JavaException) => env.exception_clear(),
            Err(other) => return Err(other),
        }

        current = reflection::superclass(env, &class)?;
    }

    Ok(None)
}

fn run_script(env: &mut Env, chain: &JObject) -> Result<()> {
    let view = java::argument(env, chain, 0)?;

    let Some((_, script)) = unframed_script(env, &view)? else {
        return Ok(());
    };

    let script = env.new_string(script)?;
    env.call_method(
        &view,
        jni::jni_str!("evaluateJavascript"),
        jni::jni_sig!("(Ljava/lang/String;Landroid/webkit/ValueCallback;)V"),
        &[JValue::Object(&script), JValue::Object(&JObject::null())],
    )?;

    Ok(())
}

fn hook_page_start(env: &mut Env, client: &JObject) -> Result<()> {
    if client.is_null() {
        return Ok(());
    }

    let Some(method) = page_started(env, client)? else {
        return Ok(());
    };

    if !HOOKED.first(reflection::to_text(env, &method)?) {
        return Ok(());
    }

    java::hook(env, &method, |env, chain| {
        let result = java::proceed(env, chain)?;
        let ran = run_script(env, chain);
        java::log_failure(env, "run plugin web scripts", ran);
        Ok(result)
    })
}

pub fn install(env: &mut Env) -> Result<()> {
    let web_view = env.find_class(jni::jni_str!("android/webkit/WebView"))?;
    let client = env.find_class(jni::jni_str!("android/webkit/WebViewClient"))?;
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
