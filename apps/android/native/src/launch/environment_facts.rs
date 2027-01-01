use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};
use serde_json::{Value, json};

use crate::host::part_installer;
use crate::runtime::java;

const CHROME_OS_FEATURE: &str = "org.chromium.arc";
const PLAY_GAMES_PC_FEATURE: &str = "com.google.android.play.feature.HPE_EXPERIENCE";
const HINGE_FEATURE: &str = "android.hardware.sensor.hinge_angle";
const UNFOLDED_WIDTH_DP: i32 = 600;
const FONT_WEIGHT_ADJUSTMENT: &str = "font_weight_adjustment";
const HARMONY_BUILD_CLASS: &str = "com.huawei.system.BuildEx";
const HARMONY_BRAND: &str = "harmony";
const UI_MODE_TYPE_TELEVISION: i32 = 4;
const UI_MODE_TYPE_CAR: i32 = 3;
const UI_MODE_TYPE_WATCH: i32 = 6;
const LAYOUT_DIRECTION_RTL: i32 = 1;

const STANDARD_DATA_PREFIXES: [&str; 4] = [
    "/data/user/",
    "/data/data/",
    "/data/user_de/",
    "/mnt/expand/",
];

pub fn application<'local>(env: &mut Env<'local>) -> Result<JObject<'local>> {
    env.call_static_method(
        jni::jni_str!("android/app/ActivityThread"),
        jni::jni_str!("currentApplication"),
        jni::jni_sig!("()Landroid/app/Application;"),
        &[],
    )?
    .l()
}

pub fn service<'local>(
    env: &mut Env<'local>,
    context: &JObject,
    class: &'static str,
) -> Result<JObject<'local>> {
    let class = java::framework_class(env, class)?;

    env.call_method(
        context,
        jni::jni_str!("getSystemService"),
        jni::jni_sig!("(Ljava/lang/Class;)Ljava/lang/Object;"),
        &[JValue::Object(&class)],
    )?
    .l()
}

fn string_field(env: &mut Env, object: &JObject, name: &str) -> Result<String> {
    let value = env
        .get_field(
            object,
            crate::runtime::java::name(name),
            jni::jni_sig!("Ljava/lang/String;"),
        )?
        .l()?;

    java::text(env, &value)
}

fn package_manager<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    env.call_method(
        context,
        jni::jni_str!("getPackageManager"),
        jni::jni_sig!("()Landroid/content/pm/PackageManager;"),
        &[],
    )?
    .l()
}

fn has_feature(env: &mut Env, packages: &JObject, feature: &str) -> Result<bool> {
    let feature = env.new_string(feature)?;

    env.call_method(
        packages,
        jni::jni_str!("hasSystemFeature"),
        jni::jni_sig!("(Ljava/lang/String;)Z"),
        &[JValue::Object(&feature)],
    )?
    .z()
}

fn application_info<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    env.call_method(
        context,
        jni::jni_str!("getApplicationInfo"),
        jni::jni_sig!("()Landroid/content/pm/ApplicationInfo;"),
        &[],
    )?
    .l()
}

fn package_name(env: &mut Env, context: &JObject) -> Result<String> {
    let name = env
        .call_method(
            context,
            jni::jni_str!("getPackageName"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    java::text(env, &name)
}

fn split_names(env: &mut Env, info: &JObject) -> Result<Vec<String>> {
    let names = env
        .get_field(
            info,
            jni::jni_str!("splitNames"),
            jni::jni_sig!("[Ljava/lang/String;"),
        )?
        .l()?;

    if names.is_null() {
        return Ok(Vec::new());
    }

    let names = crate::runtime::java::typed::<jni::objects::JObjectArray>(names);
    let mut texts = Vec::new();

    for index in 0..names.len(env)? {
        let name = names.get_element(env, index)?;
        texts.push(java::text(env, &name)?);
    }

    Ok(texts)
}

fn configuration<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    let resources = env
        .call_method(
            context,
            jni::jni_str!("getResources"),
            jni::jni_sig!("()Landroid/content/res/Resources;"),
            &[],
        )?
        .l()?;

    env.call_method(
        &resources,
        jni::jni_str!("getConfiguration"),
        jni::jni_sig!("()Landroid/content/res/Configuration;"),
        &[],
    )?
    .l()
}

fn fold_state(env: &mut Env, context: &JObject) -> Result<String> {
    let packages = package_manager(env, context)?;

    if !has_feature(env, &packages, HINGE_FEATURE)? {
        return Ok(String::new());
    }

    let configuration = configuration(env, context)?;
    let width = env
        .get_field(
            &configuration,
            jni::jni_str!("smallestScreenWidthDp"),
            jni::jni_sig!("I"),
        )?
        .i()?;

    Ok(if width >= UNFOLDED_WIDTH_DP {
        "foldable, unfolded"
    } else {
        "foldable, folded"
    }
    .to_owned())
}

fn form_factor(env: &mut Env, context: &JObject) -> Result<String> {
    let modes = service(env, context, "android/app/UiModeManager")?;

    let kind = if modes.is_null() {
        0
    } else {
        env.call_method(
            &modes,
            jni::jni_str!("getCurrentModeType"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?
    };

    Ok(match kind {
        UI_MODE_TYPE_TELEVISION => "Android TV".to_owned(),
        UI_MODE_TYPE_WATCH => "Wear OS".to_owned(),
        UI_MODE_TYPE_CAR => "Android Automotive".to_owned(),
        _ => fold_state(env, context)?,
    })
}

fn is_harmony(env: &mut Env) -> Result<bool> {
    let class = env.find_class(crate::runtime::java::name(HARMONY_BUILD_CLASS))?;
    let brand = env
        .call_static_method(
            &class,
            jni::jni_str!("getOsBrand"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    Ok(java::text(env, &brand)? == HARMONY_BRAND)
}

pub fn refresh_rate(env: &mut Env, context: &JObject) -> Result<i32> {
    let windows = service(env, context, "android/view/WindowManager")?;
    let display = env
        .call_method(
            &windows,
            jni::jni_str!("getDefaultDisplay"),
            jni::jni_sig!("()Landroid/view/Display;"),
            &[],
        )?
        .l()?;

    Ok(env
        .call_method(
            &display,
            jni::jni_str!("getRefreshRate"),
            jni::jni_sig!("()F"),
            &[],
        )?
        .f()? as i32)
}

fn content_resolver<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    env.call_method(
        context,
        jni::jni_str!("getContentResolver"),
        jni::jni_sig!("()Landroid/content/ContentResolver;"),
        &[],
    )?
    .l()
}

fn is_bold_text(env: &mut Env, context: &JObject) -> Result<bool> {
    if java::sdk_level(env)? < 31 {
        return Ok(false);
    }

    let resolver = content_resolver(env, context)?;
    let key = env.new_string(FONT_WEIGHT_ADJUSTMENT)?;
    let adjustment = env
        .call_static_method(
            jni::jni_str!("android/provider/Settings$Secure"),
            jni::jni_str!("getInt"),
            jni::jni_sig!("(Landroid/content/ContentResolver;Ljava/lang/String;I)I"),
            &[
                JValue::Object(&resolver),
                JValue::Object(&key),
                JValue::Int(0),
            ],
        )?
        .i()?;

    Ok(adjustment > 0)
}

fn locale_facts(env: &mut Env) -> Result<Value> {
    let locale = env
        .call_static_method(
            jni::jni_str!("java/util/Locale"),
            jni::jni_str!("getDefault"),
            jni::jni_sig!("()Ljava/util/Locale;"),
            &[],
        )?
        .l()?;
    let calendar = env
        .call_static_method(
            jni::jni_str!("android/icu/util/Calendar"),
            jni::jni_str!("getInstance"),
            jni::jni_sig!("(Ljava/util/Locale;)Landroid/icu/util/Calendar;"),
            &[JValue::Object(&locale)],
        )?
        .l()?;
    let calendar_type = env
        .call_method(
            &calendar,
            jni::jni_str!("getType"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    let symbols = env
        .call_static_method(
            jni::jni_str!("java/text/DecimalFormatSymbols"),
            jni::jni_str!("getInstance"),
            jni::jni_sig!("(Ljava/util/Locale;)Ljava/text/DecimalFormatSymbols;"),
            &[JValue::Object(&locale)],
        )?
        .l()?;
    let zero = env
        .call_method(
            &symbols,
            jni::jni_str!("getZeroDigit"),
            jni::jni_sig!("()C"),
            &[],
        )?
        .c()?;
    let direction = env
        .call_static_method(
            jni::jni_str!("android/text/TextUtils"),
            jni::jni_str!("getLayoutDirectionFromLocale"),
            jni::jni_sig!("(Ljava/util/Locale;)I"),
            &[JValue::Object(&locale)],
        )?
        .i()?;

    Ok(json!({
        "calendar": java::text(env, &calendar_type)?,
        "nonLatinDigits": zero != u16::from(b'0'),
        "rtl": direction == LAYOUT_DIRECTION_RTL,
    }))
}

fn host_feature(env: &mut Env, context: &JObject) -> Result<String> {
    let packages = package_manager(env, context)?;

    Ok(if has_feature(env, &packages, PLAY_GAMES_PC_FEATURE)? {
        "Play Games PC".to_owned()
    } else if has_feature(env, &packages, CHROME_OS_FEATURE)? {
        "ChromeOS".to_owned()
    } else {
        String::new()
    })
}

fn label_of(env: &mut Env, packages: &JObject, name: &str) -> String {
    java::attempt(env, |env| {
        let package = env.new_string(name)?;
        let info = env
            .call_method(
                packages,
                jni::jni_str!("getApplicationInfo"),
                jni::jni_sig!("(Ljava/lang/String;I)Landroid/content/pm/ApplicationInfo;"),
                &[JValue::Object(&package), JValue::Int(0)],
            )?
            .l()?;
        let label = env
            .call_method(
                packages,
                jni::jni_str!("getApplicationLabel"),
                jni::jni_sig!("(Landroid/content/pm/ApplicationInfo;)Ljava/lang/CharSequence;"),
                &[JValue::Object(&info)],
            )?
            .l()?;
        let label = env
            .call_method(
                &label,
                jni::jni_str!("toString"),
                jni::jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        java::text(env, &label)
    })
    .filter(|label| !label.trim().is_empty())
    .unwrap_or_else(|| name.to_owned())
}

fn virtual_host(env: &mut Env, context: &JObject) -> Result<String> {
    let packages = package_manager(env, context)?;
    let uid = env
        .call_static_method(
            jni::jni_str!("android/os/Process"),
            jni::jni_str!("myUid"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?;
    let owner = env
        .call_method(
            &packages,
            jni::jni_str!("getNameForUid"),
            jni::jni_sig!("(I)Ljava/lang/String;"),
            &[JValue::Int(uid)],
        )?
        .l()?;
    let owner = java::text(env, &owner)?;
    let owner = owner.split(':').next().unwrap_or_default().to_owned();
    let package = package_name(env, context)?;
    let info = application_info(env, context)?;
    let data_directory = string_field(env, &info, "dataDir")?;

    Ok(if !owner.is_empty() && owner != package {
        format!("inside {}", label_of(env, &packages, &owner))
    } else if !data_directory.is_empty()
        && !STANDARD_DATA_PREFIXES
            .iter()
            .any(|prefix| data_directory.starts_with(prefix))
    {
        "virtual storage".to_owned()
    } else {
        String::new()
    })
}

fn background(env: &mut Env, context: &JObject) -> Result<Value> {
    let package = package_name(env, context)?;
    let package = env.new_string(package)?;
    let power = service(env, context, "android/os/PowerManager")?;
    let optimized = !power.is_null()
        && !env
            .call_method(
                &power,
                jni::jni_str!("isIgnoringBatteryOptimizations"),
                jni::jni_sig!("(Ljava/lang/String;)Z"),
                &[JValue::Object(&package)],
            )?
            .z()?;
    let modern = java::sdk_level(env)? >= 28;
    let manager = service(env, context, "android/app/ActivityManager")?;
    let restricted = modern
        && !manager.is_null()
        && env
            .call_method(
                &manager,
                jni::jni_str!("isBackgroundRestricted"),
                jni::jni_sig!("()Z"),
                &[],
            )?
            .z()?;
    let usage = service(env, context, "android/app/usage/UsageStatsManager")?;

    let bucket = if modern && !usage.is_null() {
        env.call_method(
            &usage,
            jni::jni_str!("getAppStandbyBucket"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()?
    } else {
        0
    };

    Ok(json!({ "optimized": optimized, "restricted": restricted, "bucket": bucket }))
}

fn profile(env: &mut Env, context: &JObject) -> Result<String> {
    let users = service(env, context, "android/os/UserManager")?;

    if users.is_null() {
        return Ok(String::new());
    }

    let private = java::attempt(env, |env| {
        env.call_method(
            &users,
            jni::jni_str!("isPrivateProfile"),
            jni::jni_sig!("()Z"),
            &[],
        )?
        .z()
    })
    .unwrap_or(false);

    if private {
        return Ok("Private Space".to_owned());
    }

    let managed = java::sdk_level(env)? >= 30
        && java::attempt(env, |env| {
            env.call_method(
                &users,
                jni::jni_str!("isManagedProfile"),
                jni::jni_sig!("()Z"),
                &[],
            )?
            .z()
        })
        .unwrap_or(false);

    Ok(if managed {
        "work profile".to_owned()
    } else {
        String::new()
    })
}

fn web_view(env: &mut Env) -> Result<String> {
    let package = env
        .call_static_method(
            jni::jni_str!("android/webkit/WebView"),
            jni::jni_str!("getCurrentWebViewPackage"),
            jni::jni_sig!("()Landroid/content/pm/PackageInfo;"),
            &[],
        )?
        .l()?;

    if package.is_null() {
        return Ok(String::new());
    }

    let name = string_field(env, &package, "packageName")?;
    let version = string_field(env, &package, "versionName")?;
    let major = version.split('.').next().unwrap_or_default();

    Ok([name.as_str(), major]
        .iter()
        .filter(|part| !part.trim().is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" "))
}

fn low_ram(env: &mut Env, context: &JObject) -> Result<bool> {
    let manager = service(env, context, "android/app/ActivityManager")?;

    Ok(!manager.is_null()
        && env
            .call_method(
                &manager,
                jni::jni_str!("isLowRamDevice"),
                jni::jni_sig!("()Z"),
                &[],
            )?
            .z()?)
}

const LOADER_FRAMEWORK: &str = "astral loader";

fn framework(env: &mut Env) -> Result<String> {
    if java::runs_in_loader() {
        return Ok(LOADER_FRAMEWORK.to_owned());
    }

    let module = java::module(env)?;
    let class = env
        .call_method(
            &module,
            jni::jni_str!("getClass"),
            jni::jni_sig!("()Ljava/lang/Class;"),
            &[],
        )?
        .l()?;
    let mut parts = Vec::new();

    for name in ["getFrameworkName", "getFrameworkVersion"] {
        let method = java::public_method(env, &class, name)?;
        let arguments =
            env.new_object_array(0, jni::jni_str!("java/lang/Object"), JObject::null())?;
        let value = env
            .call_method(
                &method,
                jni::jni_str!("invoke"),
                jni::jni_sig!("(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;"),
                &[JValue::Object(&module), JValue::Object(&arguments)],
            )?
            .l()?;
        parts.push(java::text(env, &value)?);
    }

    Ok(parts.join(" ").trim().to_owned())
}

fn build_text(env: &mut Env, name: &str) -> Result<String> {
    let value = env
        .get_static_field(
            jni::jni_str!("android/os/Build"),
            crate::runtime::java::name(name),
            jni::jni_sig!("Ljava/lang/String;"),
        )?
        .l()?;

    java::text(env, &value)
}

fn device(env: &mut Env, context: &JObject) -> Value {
    json!({
        "webView": java::attempt(env, web_view).unwrap_or_default(),
        "hostFeature": java::attempt(env, |env| host_feature(env, context)).unwrap_or_default(),
        "virtualHost": java::attempt(env, |env| virtual_host(env, context)).unwrap_or_default(),
        "background": java::attempt(env, |env| background(env, context)).unwrap_or_else(|| json!({})),
        "lowRam": java::attempt(env, |env| low_ram(env, context)).unwrap_or(false),
        "harmony": java::attempt(env, is_harmony).unwrap_or(false),
        "refreshRate": java::attempt(env, |env| refresh_rate(env, context)).unwrap_or(0),
        "boldText": java::attempt(env, |env| is_bold_text(env, context)).unwrap_or(false),
        "formFactor": java::attempt(env, |env| form_factor(env, context)).unwrap_or_default(),
        "duplicateCopy": "",
        "locale": java::attempt(env, locale_facts).unwrap_or_else(|| json!({})),
    })
}

fn install(env: &mut Env, context: &JObject) -> Result<Value> {
    let info = application_info(env, context)?;

    Ok(json!({
        "splitNames": split_names(env, &info)?,
        "installsSilently": part_installer::silent(env)?,
        "sourceDir": string_field(env, &info, "sourceDir")?,
        "profile": java::attempt(env, |env| profile(env, context)).unwrap_or_default(),
    }))
}

fn collect_from(env: &mut Env) -> Result<String> {
    let context = application(env)?;

    if context.is_null() {
        return Ok("{}".to_owned());
    }

    let manufacturer = build_text(env, "MANUFACTURER")?;
    let model = build_text(env, "MODEL")?;
    let facts = json!({
        "install": install(env, &context)?,
        "device": device(env, &context),
        "framework": java::attempt(env, framework).unwrap_or_default(),
        "device_name": format!("{manufacturer} {model}").trim(),
    });

    Ok(facts.to_string())
}

pub fn collect(env: &mut Env) -> String {
    match collect_from(env) {
        Ok(facts) => facts,
        Err(error) => {
            let described = java::describe_failure(env, &error);
            crate::runtime::bridge::log(&format!(
                "Failed to read the environment facts: {described}"
            ));
            "{}".to_owned()
        }
    }
}
