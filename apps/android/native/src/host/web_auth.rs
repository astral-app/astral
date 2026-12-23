use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::runtime::java::GlobalRef;
use astral_core::app::{self, web_auth};
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use crate::runtime::bridge::log;
use crate::{interface::dialogs, launch::activities, runtime::java, runtime::reflection};

const CLIENT_SHIM: &str = "app.astral.android.NativeWebViewClient";
const CANCEL_LISTENER: &str = "android/content/DialogInterface$OnCancelListener";
const DISMISS_LISTENER: &str = "android/content/DialogInterface$OnDismissListener";
const MATCH_PARENT: i32 = -1;
const HEIGHT_FRACTION: f32 = 0.68;
const CANCELLED: &str = "cancelled";
const UNAVAILABLE: &str = "unavailable";

struct Session {
    activity: java::WeakRef,
    dialog: GlobalRef,
    webview: GlobalRef,
}

static SESSIONS: Mutex<Option<HashMap<u64, Session>>> = Mutex::new(None);

fn take_session(request: u64) -> Option<Session> {
    SESSIONS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_mut()
        .and_then(|sessions| sessions.remove(&request))
}

fn keep_session(request: u64, session: Session) {
    SESSIONS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(request, session);
}

fn close_session(env: &mut Env, session: &Session) -> Result<()> {
    env.call_method(
        session.webview.as_obj(),
        jni::jni_str!("stopLoading"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    env.call_method(
        session.dialog.as_obj(),
        jni::jni_str!("dismiss"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    env.call_method(
        session.webview.as_obj(),
        jni::jni_str!("destroy"),
        jni::jni_sig!("()V"),
        &[],
    )?;

    Ok(())
}

fn finish(
    env: &mut Env,
    request: u64,
    url: Option<String>,
    cookies: Option<String>,
    error: Option<&str>,
) {
    let Some(session) = take_session(request) else {
        return;
    };

    let closed = close_session(env, &session);
    java::log_failure(env, "close the sign-in window", closed);
    app::complete_web_auth(request, url, cookies, error.map(str::to_owned));
}

fn cookie_header(env: &mut Env, url: &str) -> Result<String> {
    let manager = env
        .call_static_method(
            jni::jni_str!("android/webkit/CookieManager"),
            jni::jni_str!("getInstance"),
            jni::jni_sig!("()Landroid/webkit/CookieManager;"),
            &[],
        )?
        .l()?;
    let url = env.new_string(url)?;
    let cookies = env
        .call_method(
            &manager,
            jni::jni_str!("getCookie"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
            &[JValue::Object(&url)],
        )?
        .l()?;

    java::text(env, &cookies)
}

fn accept_cookies(env: &mut Env) -> Result<()> {
    let manager = env
        .call_static_method(
            jni::jni_str!("android/webkit/CookieManager"),
            jni::jni_str!("getInstance"),
            jni::jni_sig!("()Landroid/webkit/CookieManager;"),
            &[],
        )?
        .l()?;
    env.call_method(
        &manager,
        jni::jni_str!("setAcceptCookie"),
        jni::jni_sig!("(Z)V"),
        &[JValue::Bool(true)],
    )?;

    Ok(())
}

fn web_view<'local>(env: &mut Env<'local>, activity: &JObject) -> Result<JObject<'local>> {
    let view = env.new_object(
        jni::jni_str!("android/webkit/WebView"),
        jni::jni_sig!("(Landroid/content/Context;)V"),
        &[JValue::Object(activity)],
    )?;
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
    let height = env
        .get_field(&metrics, jni::jni_str!("heightPixels"), jni::jni_sig!("I"))?
        .i()?;
    let height = (height as f32 * HEIGHT_FRACTION) as i32;
    let parameters = env.new_object(
        jni::jni_str!("android/view/ViewGroup$LayoutParams"),
        jni::jni_sig!("(II)V"),
        &[JValue::Int(MATCH_PARENT), JValue::Int(height)],
    )?;
    env.call_method(
        &view,
        jni::jni_str!("setLayoutParams"),
        jni::jni_sig!("(Landroid/view/ViewGroup$LayoutParams;)V"),
        &[JValue::Object(&parameters)],
    )?;
    let settings = env
        .call_method(
            &view,
            jni::jni_str!("getSettings"),
            jni::jni_sig!("()Landroid/webkit/WebSettings;"),
            &[],
        )?
        .l()?;
    env.call_method(
        &settings,
        jni::jni_str!("setJavaScriptEnabled"),
        jni::jni_sig!("(Z)V"),
        &[JValue::Bool(true)],
    )?;
    env.call_method(
        &settings,
        jni::jni_str!("setDomStorageEnabled"),
        jni::jni_sig!("(Z)V"),
        &[JValue::Bool(true)],
    )?;

    Ok(view)
}

fn navigation_url(env: &mut Env, navigation: &JObject) -> Result<String> {
    let uri = env
        .call_method(
            navigation,
            jni::jni_str!("getUrl"),
            jni::jni_sig!("()Landroid/net/Uri;"),
            &[],
        )?
        .l()?;

    reflection::to_text(env, &uri)
}

fn intercepted(env: &mut Env, request: u64, navigation: &JObject) -> Result<bool> {
    let main_frame = env
        .call_method(
            navigation,
            jni::jni_str!("isForMainFrame"),
            jni::jni_sig!("()Z"),
            &[],
        )?
        .z()?;
    let address = navigation_url(env, navigation)?;

    if !main_frame || !web_auth::is_callback(request, &address) {
        return Ok(false);
    }

    let cookies = web_auth::new_cookies(request, &cookie_header(env, &address)?);
    finish(env, request, Some(address), Some(cookies), None);

    Ok(true)
}

fn client<'local>(env: &mut Env<'local>, request: u64) -> Result<JObject<'local>> {
    java::shim(
        env,
        CLIENT_SHIM,
        Arc::new(move |env, invocation| {
            if invocation.method != "shouldOverrideUrlLoading" {
                return java::boxed_bool(env, false);
            }

            let navigation = java::element(env, &invocation.arguments, 1)?;
            let handled = !navigation.is_null() && intercepted(env, request, &navigation)?;
            java::boxed_bool(env, handled)
        }),
    )
}

fn cancel_on(
    env: &mut Env,
    dialog: &JObject,
    setter: &str,
    interface: &'static str,
    request: u64,
) -> Result<()> {
    let vm = env.get_java_vm()?;

    dialogs::on_dialog(env, dialog, setter, interface, move || {
        let _ = java::attached(&vm, |env| finish(env, request, None, None, Some(CANCELLED)));
    })
}

fn show(
    env: &mut Env,
    activity: &JObject,
    request: u64,
    url: &str,
    callback_url: &str,
) -> Result<()> {
    let view = web_view(env, activity)?;
    accept_cookies(env)?;
    web_auth::note_initial_cookies(request, &cookie_header(env, callback_url)?);
    let builder = dialogs::builder(env, activity)?;
    dialogs::set_text(env, &builder, "setTitle", "Authorize")?;
    dialogs::set_view(env, &builder, &view)?;
    dialogs::button(env, &builder, "setNegativeButton", "Cancel", move |env| {
        finish(env, request, None, None, Some(CANCELLED));
    })?;
    let dialog = env
        .call_method(
            &builder,
            jni::jni_str!("create"),
            jni::jni_sig!("()Landroid/app/AlertDialog;"),
            &[],
        )?
        .l()?;
    let client = client(env, request)?;
    env.call_method(
        &view,
        jni::jni_str!("setWebViewClient"),
        jni::jni_sig!("(Landroid/webkit/WebViewClient;)V"),
        &[JValue::Object(&client)],
    )?;
    cancel_on(
        env,
        &dialog,
        "setOnCancelListener",
        CANCEL_LISTENER,
        request,
    )?;
    cancel_on(
        env,
        &dialog,
        "setOnDismissListener",
        DISMISS_LISTENER,
        request,
    )?;
    let activity_ref = java::watch(env, activity)?;
    keep_session(
        request,
        Session {
            activity: activity_ref,
            dialog: java::keep(env, &dialog)?,
            webview: java::keep(env, &view)?,
        },
    );
    env.call_method(&dialog, jni::jni_str!("show"), jni::jni_sig!("()V"), &[])?;
    let url = env.new_string(url)?;
    env.call_method(
        &view,
        jni::jni_str!("loadUrl"),
        jni::jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&url)],
    )?;

    Ok(())
}

pub fn open(env: &mut Env, request: u64, url: String, callback_url: String) -> Result<()> {
    java::on_main(env, move |env| {
        let Some(activity) = activities::usable_main(env)? else {
            app::complete_web_auth(request, None, None, Some(UNAVAILABLE.to_owned()));
            return Ok(());
        };

        if let Err(error) = show(env, &activity, request, &url, &callback_url) {
            let described = java::describe_failure(env, &error);
            log(&format!(
                "Failed to open the sign-in window {request}: {described}"
            ));
            take_session(request);
            app::complete_web_auth(request, None, None, Some(UNAVAILABLE.to_owned()));
        }

        Ok(())
    })
}

pub fn cancel(env: &mut Env, request: u64) -> Result<()> {
    java::on_main(env, move |env| {
        finish(env, request, None, None, Some(CANCELLED));
        Ok(())
    })
}

fn sessions_of(env: &mut Env, activity: &JObject) -> Result<Vec<u64>> {
    let held: Vec<(u64, java::WeakRef)> = SESSIONS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .map(|sessions| {
            sessions
                .iter()
                .map(|(request, session)| (*request, session.activity.clone()))
                .collect()
        })
        .unwrap_or_default();
    let mut matching = Vec::new();

    for (request, weak) in held {
        if weak.is_same_object(env, activity)? {
            matching.push(request);
        }
    }

    Ok(matching)
}

pub fn install(env: &mut Env) -> Result<()> {
    let activity = env.find_class(jni::jni_str!("android/app/Activity"))?;
    let destroy = java::declared_method(env, &activity, "onDestroy", &[])?;

    java::hook(env, &destroy, |env, chain| {
        let activity = java::this_object(env, chain)?;

        if let Some(requests) = java::attempt(env, |env| sessions_of(env, &activity)) {
            for request in requests {
                finish(env, request, None, None, Some(CANCELLED));
            }
        }

        java::proceed(env, chain)
    })
}
