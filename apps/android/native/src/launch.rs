pub mod activities;
pub mod background_refresh;
pub mod environment_facts;
pub mod exit_diagnostics;
pub mod facts;
pub mod react_native_libraries;
pub mod signature;
pub mod stand_aside;
pub mod startup;
pub mod tombstone;

use std::sync::{Arc, OnceLock};

use astral_core::app::state::Platform;
use astral_core::app::{self, DiscordBuild, Launch};
use astral_core::diagnostics::launch_guard::Build;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JClass, JObject, JObjectArray};
use serde_json::{Value, json};

use crate::runtime::bridge::{self, JniBridge};

use crate::{
    assets::font_packs, assets::resource_images, assets::web_scripts, host::web_auth,
    interface::composer, interface::cutout_overlay, interface::documents,
    interface::navigation_back, interface::picture_in_picture, interface::tooltips,
    network::cronet_hooks, network::gateway_session, network::host_names, network::okhttp,
    phoenix::classes, phoenix::guest_host, phoenix::property_table, runtime::java,
};

const DISCORD_PACKAGE: &str = "com.discord";
const APPLICATION_INFO: &str = "()Landroid/content/pm/ApplicationInfo;";

static HOST_BRIDGE: OnceLock<Arc<JniBridge>> = OnceLock::new();

struct Application {
    data_directory: String,
    source_directory: String,
    split_sources: Vec<String>,
    native_directory: String,
    package_name: String,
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

fn strings_field(env: &mut Env, object: &JObject, name: &str) -> Result<Vec<String>> {
    let value = env
        .get_field(
            object,
            crate::runtime::java::name(name),
            jni::jni_sig!("[Ljava/lang/String;"),
        )?
        .l()?;
    strings(env, &crate::runtime::java::typed::<JObjectArray>(value))
}

fn strings(env: &mut Env, array: &JObjectArray) -> Result<Vec<String>> {
    if array.is_null() {
        return Ok(Vec::new());
    }

    let length = array.len(env)?;
    let mut values = Vec::with_capacity(length);

    for index in 0..length {
        let element = array.get_element(env, index)?;
        values.push(java::text(env, &element)?);
        env.delete_local_ref(element);
    }

    Ok(values)
}

impl Application {
    fn read(env: &mut Env, info: &JObject) -> Result<Self> {
        Ok(Self {
            data_directory: string_field(env, info, "dataDir")?,
            source_directory: string_field(env, info, "sourceDir")?,
            split_sources: strings_field(env, info, "splitSourceDirs")?,
            native_directory: string_field(env, info, "nativeLibraryDir")?,
            package_name: string_field(env, info, "packageName")?,
        })
    }

    fn state_directory(&self) -> String {
        format!("{}/files/astral", self.data_directory)
    }

    fn apks(&self) -> Vec<String> {
        std::iter::once(self.source_directory.clone())
            .chain(self.split_sources.iter().cloned())
            .collect()
    }
}

fn build_text(env: &mut Env, class: &str, name: &str) -> String {
    java::attempt(env, |env| {
        let value = env
            .get_static_field(
                crate::runtime::java::name(class),
                java::name(name),
                jni::jni_sig!("Ljava/lang/String;"),
            )?
            .l()?;
        java::text(env, &value)
    })
    .unwrap_or_default()
}

fn first_abi(env: &mut Env) -> String {
    java::attempt(env, |env| {
        let value = env
            .get_static_field(
                jni::jni_str!("android/os/Build"),
                jni::jni_str!("SUPPORTED_ABIS"),
                jni::jni_sig!("[Ljava/lang/String;"),
            )?
            .l()?;
        strings(env, &crate::runtime::java::typed::<JObjectArray>(value))
    })
    .and_then(|abis| abis.into_iter().next())
    .unwrap_or_default()
}

fn language_tag(env: &mut Env, locale: &JObject) -> Result<String> {
    let tag = env
        .call_method(
            locale,
            jni::jni_str!("toLanguageTag"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    java::text(env, &tag)
}

fn default_locale(env: &mut Env) -> String {
    java::attempt(env, |env| {
        let locale = env
            .call_static_method(
                jni::jni_str!("java/util/Locale"),
                jni::jni_str!("getDefault"),
                jni::jni_sig!("()Ljava/util/Locale;"),
                &[],
            )?
            .l()?;
        language_tag(env, &locale)
    })
    .unwrap_or_default()
}

pub fn languages(env: &mut Env) -> Vec<String> {
    java::attempt(env, |env| {
        let list = env
            .call_static_method(
                jni::jni_str!("android/os/LocaleList"),
                jni::jni_str!("getDefault"),
                jni::jni_sig!("()Landroid/os/LocaleList;"),
                &[],
            )?
            .l()?;
        let size = env
            .call_method(&list, jni::jni_str!("size"), jni::jni_sig!("()I"), &[])?
            .i()?;
        let mut tags = Vec::with_capacity(usize::try_from(size).unwrap_or(0));

        for index in 0..size {
            let locale = env
                .call_method(
                    &list,
                    jni::jni_str!("get"),
                    jni::jni_sig!("(I)Ljava/util/Locale;"),
                    &[jni::objects::JValue::Int(index)],
                )?
                .l()?;
            tags.push(language_tag(env, &locale)?);
            env.delete_local_ref(locale);
        }

        Ok(tags)
    })
    .unwrap_or_default()
}

fn environment(env: &mut Env) -> Value {
    let manufacturer = build_text(env, "android/os/Build", "MANUFACTURER");
    let model = build_text(env, "android/os/Build", "MODEL");
    let release = build_text(env, "android/os/Build$VERSION", "RELEASE");
    let sdk = java::attempt(env, java::sdk_level).unwrap_or_default();
    let abi = first_abi(env);
    json!({
        "schema": 2,
        "platform": "android",
        "install_mode": "injected",
        "device": format!("{manufacturer} {model}").trim(),
        "system": format!("Android {release} (API {sdk})"),
        "os_build": build_text(env, "android/os/Build", "ID"),
        "architecture": abi,
        "abi": abi,
        "locale": default_locale(env),
    })
}

struct DiscordVersion {
    name: String,
    code: i64,
}

impl DiscordVersion {
    fn described(&self) -> String {
        format!("{} · {}", self.name, self.code)
    }
}

fn discord_version(env: &mut Env) -> Option<DiscordVersion> {
    java::attempt(env, |env| {
        let thread = env
            .call_static_method(
                jni::jni_str!("android/app/ActivityThread"),
                jni::jni_str!("currentActivityThread"),
                jni::jni_sig!("()Landroid/app/ActivityThread;"),
                &[],
            )?
            .l()?;
        let context = env
            .call_method(
                &thread,
                jni::jni_str!("getSystemContext"),
                jni::jni_sig!("()Landroid/app/ContextImpl;"),
                &[],
            )?
            .l()?;
        let manager = env
            .call_method(
                &context,
                jni::jni_str!("getPackageManager"),
                jni::jni_sig!("()Landroid/content/pm/PackageManager;"),
                &[],
            )?
            .l()?;
        let package = env.new_string(DISCORD_PACKAGE)?;
        let info = env
            .call_method(
                &manager,
                jni::jni_str!("getPackageInfo"),
                jni::jni_sig!("(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;"),
                &[(&package).into(), jni::objects::JValue::Int(0)],
            )?
            .l()?;
        let name = string_field(env, &info, "versionName")?;
        let code = env
            .call_method(
                &info,
                jni::jni_str!("getLongVersionCode"),
                jni::jni_sig!("()J"),
                &[],
            )?
            .j()?;
        Ok(DiscordVersion { name, code })
    })
}

fn attach_bridge(env: &Env) {
    let Ok(vm) = env.get_java_vm() else { return };
    let bridge = Arc::new(JniBridge::new(vm));
    let _ = HOST_BRIDGE.set(Arc::clone(&bridge));
    astral_core::wire::host_send::astral_host_calls_set_invoker(Some(invoke_host));
    astral_core::wire::host_send::astral_host_calls_set_answering_invoker(Some(
        invoke_host_answered,
    ));
    astral_core::wire::send_event::set_sender(Some(send_view_event));
    app::set_bridge(bridge);
}

fn send_view_event(frame: &[u8]) -> bool {
    HOST_BRIDGE
        .get()
        .is_some_and(|bridge| bridge.send_view_event(frame))
}

unsafe fn invoke_host(frame: *const u8, length: usize) -> core::ffi::c_int {
    let Some(bridge) = HOST_BRIDGE.get() else {
        return 0;
    };

    if frame.is_null() || length == 0 {
        return 0;
    }

    let frame = unsafe { core::slice::from_raw_parts(frame, length) };
    core::ffi::c_int::from(bridge.invoke_host(frame))
}

unsafe fn invoke_host_answered(frame: *const u8, length: usize, token: u64) -> core::ffi::c_int {
    let Some(bridge) = HOST_BRIDGE.get() else {
        return 0;
    };

    if frame.is_null() || length == 0 {
        return 0;
    }

    let frame = unsafe { core::slice::from_raw_parts(frame, length) }.to_vec();
    std::thread::spawn(move || {
        let answer = bridge.invoke_host_answered(&frame).unwrap_or_default();

        unsafe {
            astral_core::wire::host_send::astral_host_call_answered(
                token,
                answer.as_ptr(),
                answer.len(),
            )
        };
    });
    1
}

fn property_names(env: &mut Env, application: &Application) -> Vec<String> {
    match property_table::names(
        env,
        &application.data_directory,
        &application.source_directory,
    ) {
        Ok(Some(names)) => names,
        Ok(None) => {
            bridge::log(
                "Phoenix's property table was not found; astral uses its built-in property ids",
            );
            Vec::new()
        }
        Err(error) => {
            let described = java::describe_failure(env, &error);
            bridge::log(&format!(
                "Failed to read Phoenix's property table: {described}"
            ));
            Vec::new()
        }
    }
}

fn initialize(
    env: &mut Env,
    application: &Application,
    names: &[String],
    resources: String,
    discord: Option<&DiscordVersion>,
) -> usize {
    let launch = Launch {
        platform: Platform::Android,
        version: env!("ASTRAL_VERSION").to_owned(),
        commit: env!("ASTRAL_COMMIT").to_owned(),
        property_names: names.to_vec(),
        state_directory: application.state_directory(),
        discord_directory: format!("{}/files", application.data_directory),
        resource_directory: resources,
        languages: languages(env),
        discord_version: discord.map(DiscordVersion::described).unwrap_or_default(),
        environment: environment(env),
    };

    astral_core::discord::strings::set_source(astral_core::discord::strings::Source::Archive(
        application.source_directory.clone().into(),
    ));
    app::initialize_in_background(launch)
}

fn install_upkeep_hooks(env: &mut Env, data_directory: &str) {
    let crashes = startup::record_java_crashes(env, data_directory);
    java::log_failure(env, "record Java crashes", crashes);
    let refresh = background_refresh::install(env);
    java::log_failure(
        env,
        "refresh addons during Discord's background sync",
        refresh,
    );
    let followed = activities::install(env);
    java::log_failure(env, "follow Discord's activities", followed);
    let watched = activities::note_background_launch(env);
    java::log_failure(env, "notice a launch in the background", watched);
}

fn install_startup_hooks(env: &mut Env, data_directory: &str, names: &[String]) {
    guest_host::set_capturing(startup::configure_capture(data_directory, names));
    let guest = startup::watch_guest_source(env);
    java::log_failure(env, "watch where Phoenix loads its app code", guest);
    let safe_start = startup::watch_safe_start(env);
    java::log_failure(env, "watch for safe start", safe_start);
    let links = startup::route_incoming_links(env);
    java::log_failure(env, "route incoming astral links", links);
    let back = navigation_back::install(env);
    java::log_failure(env, "route system back", back);
    let pip = picture_in_picture::install(env);
    java::log_failure(env, "install picture in picture", pip);
    let touches = tooltips::watch_touches(env);
    java::log_failure(env, "watch touches for tooltips", touches);
    let pushes = crate::host::push_rewrite::install(env);
    java::log_failure(env, "rewrite push notifications", pushes);
    let scheduled = crate::host::scheduled_notifications::install(env);
    java::log_failure(env, "show scheduled notifications", scheduled);
    let fonts = font_packs::install(env);
    java::log_failure(env, "install font packs", fonts);
    let web = web_scripts::install(env);
    java::log_failure(env, "install web scripts", web);
}

fn install_guest_host(env: &mut Env) {
    let host = guest_host::install(env);
    java::log_failure(env, "hook Phoenix's GuestHost", host);
    let documents = documents::install(env);
    java::log_failure(env, "hook Phoenix's document results", documents);
    let sign_in = web_auth::install(env);
    java::log_failure(env, "follow destroyed sign-in activities", sign_in);
    let composer = composer::install(env);
    java::log_failure(env, "hook Phoenix's message composer", composer);
}

fn install_network(env: &mut Env, application: &Application) {
    let resolved = classes::resolve(
        env,
        &application.source_directory,
        &application.data_directory,
    );
    java::log_failure(env, "find Phoenix's OkHttp classes", resolved);
    let cronet = cronet_hooks::install(env);
    java::log_failure(env, "hook Cronet for telemetry", cronet);
    let okhttp = okhttp::install(env);
    java::log_failure(env, "hook Phoenix's OkHttp client", okhttp);
    let sockets = gateway_session::install(env);
    java::log_failure(env, "hook Phoenix's WebSockets", sockets);
}

fn resolve_host_names(env: &Env, application: &Application) {
    let Ok(vm) = env.get_java_vm() else { return };
    host_names::resolve_in_background(
        vm,
        application.data_directory.clone(),
        application.source_directory.clone(),
    );
}

fn read_param<'local>(
    env: &mut Env<'local>,
    module: &JObject,
    param: &JObject,
) -> Result<(Application, String, JObject<'local>)> {
    let info = env
        .call_method(
            param,
            jni::jni_str!("getApplicationInfo"),
            crate::runtime::java::signature(APPLICATION_INFO)?.method_signature(),
            &[],
        )?
        .l()?;
    let module_info = env
        .call_method(
            module,
            jni::jni_str!("getModuleApplicationInfo"),
            crate::runtime::java::signature(APPLICATION_INFO)?.method_signature(),
            &[],
        )?
        .l()?;
    let loader = env
        .call_method(
            param,
            jni::jni_str!("getClassLoader"),
            jni::jni_sig!("()Ljava/lang/ClassLoader;"),
            &[],
        )?
        .l()?;
    Ok((
        Application::read(env, &info)?,
        string_field(env, &module_info, "sourceDir")?,
        loader,
    ))
}

pub fn start(
    env: &mut Env,
    module: &JObject,
    param: &JObject,
    handler: &JClass,
) -> std::result::Result<(), String> {
    let (application, module_apk, loader) =
        read_param(env, module, param).map_err(|error| java::describe_failure(env, &error))?;
    java::prepare(env, module, &loader, handler)
        .map_err(|error| java::describe_failure(env, &error))?;
    run(env, &application, &module_apk)
}

pub fn boot(
    env: &mut Env,
    loader: &JObject,
    info: &JObject,
    signature: &str,
    handler: &JClass,
) -> std::result::Result<(), String> {
    crate::runtime::art_hook::exempt_hidden_apis(env)
        .map_err(|error| format!("Failed to open hidden APIs: {error}"))?;

    crate::runtime::art_hook::init(env)
        .map_err(|error| format!("Failed to prepare ART for hooks: {error}"))?;

    let application =
        Application::read(env, info).map_err(|error| java::describe_failure(env, &error))?;
    java::prepare_loader(env, loader, handler)
        .map_err(|error| java::describe_failure(env, &error))?;
    let spoofed = signature::install(env, &application.source_directory, signature);
    java::log_failure(env, "keep Discord's original signature", spoofed);
    let astral_apk = facts::astral_apk(&application.source_directory);
    run(env, &application, &astral_apk.to_string_lossy())
}

fn may_start(application: &Application, discord: Option<&DiscordVersion>) -> bool {
    app::stand_aside::may_start(
        &application.state_directory(),
        &Build {
            astral: app::astral_build(env!("ASTRAL_VERSION"), env!("ASTRAL_COMMIT")),
            discord: discord.map(DiscordVersion::described).unwrap_or_default(),
        },
    )
}

fn may_start(application: &Application, discord: Option<&DiscordVersion>) -> bool {
    app::stand_aside::may_start(
        &application.state_directory(),
        &Build {
            astral: app::astral_build(env!("ASTRAL_VERSION"), env!("ASTRAL_COMMIT")),
            discord: discord.map(DiscordVersion::described).unwrap_or_default(),
        },
    )
}

fn run(
    env: &mut Env,
    application: &Application,
    module_apk: &str,
) -> std::result::Result<(), String> {
    let discord = discord_version(env);

    if !may_start(application, discord.as_ref()) {
        let offered = stand_aside::offer_astral(env, application.state_directory());
        java::log_failure(env, "offer to start astral again", offered);
        return Ok(());
    }

    if let Err(error) = startup::keep_phoenix(&application.data_directory) {
        bridge::log(&format!(
            "Failed to keep Phoenix as Discord's client: {error}"
        ));
    }

    startup::drop_react_native_updates(&application.data_directory);
    let idle = react_native_libraries::install(env);
    java::log_failure(env, "skip React Native's idle libraries", idle);

    if let Err(error) =
        startup::open_phoenix_access(env, &application.native_directory, &application.apks())
    {
        bridge::log(&format!("Failed to prepare Phoenix access: {error}"));
    }

    let names = property_names(env, application);
    let resources = startup::extract_resources(module_apk, &application.data_directory)
        .map_err(|error| format!("Failed to extract astral's resources: {error}"))?;
    cutout_overlay::set_logo(&resources);
    attach_bridge(env);
    initialize(env, application, &names, resources, discord.as_ref());
    install_upkeep_hooks(env, &application.data_directory);

    if let Some(reason) = discord
        .and_then(|discord| app::stop_list_reason(DiscordBuild::AndroidVersionCode(discord.code)))
    {
        bridge::log(&format!("Stopped by the catalog: {reason}"));
        return Ok(());
    }

    let images = resource_images::install(
        env,
        &application.source_directory,
        &application.package_name,
    );
    java::log_failure(env, "install astral's images", images);
    install_startup_hooks(env, &application.data_directory, &names);
    install_guest_host(env);
    resolve_host_names(env, application);
    install_network(env, application);
    Ok(())
}
