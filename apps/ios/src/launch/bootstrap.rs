use core::ffi::c_void;
use core::time::Duration;
use std::sync::{Mutex, OnceLock};

use block2::{DynBlock, RcBlock};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::{NSArray, NSDictionary, NSString};
use serde_json::{Value, json};

use astral_core::app::{self, Launch, state::Platform};
use astral_core::diagnostics::launch_guard::Build;
use astral_core::lua::enums::Event;
use astral_core::support::locale_format::{DayClock, set_phone_clock};

use crate::runtime::bridging::json_value;

const VERSION: &str = env!("ASTRAL_VERSION");
const COMMIT: &str = env!("ASTRAL_COMMIT");
const PACKAGE_VERSION: &str = env!("ASTRAL_PACKAGE_VERSION");
const READINESS_START: i32 = 0;
const READINESS_RETRY: i32 = 1;
const READINESS_RETRY_DELAY: Duration = Duration::from_secs(5);
const UNSEEN_AFTER: Duration = Duration::from_secs(10);
const LAUNCH_SUCCESS_DELAY: Duration = Duration::from_secs(30);
const DOCUMENT_DIRECTORY: usize = 9;
const APPLICATION_SUPPORT_DIRECTORY: usize = 14;
const USER_DOMAIN: usize = 1;
const ACTIVE_STATE: isize = 0;
const BACKGROUND_STATE: isize = 2;
const PREWARMING: &str = "ActivePrewarm";
const PATH_SATISFIED: i32 = 1;
const PATH_UNSATISFIED: i32 = 2;
const SIDELOAD_BUNDLE: &str = "astral.bundle";
const PREFERRED_HOUR: &str = "j";
const DAY_HALF: char = 'a';

const REBUILT_FOLDERS: [&str; 4] = [
    "image-cache",
    "bytecode",
    "web-answers",
    app::name_fonts::FOLDER,
];

unsafe extern "C" {
    static NSURLIsExcludedFromBackupKey: &'static NSString;
    static UIApplicationDidReceiveMemoryWarningNotification: &'static NSString;
    static UIApplicationUserDidTakeScreenshotNotification: &'static NSString;
    static UIApplicationDidBecomeActiveNotification: &'static NSString;
    static UIApplicationDidEnterBackgroundNotification: &'static NSString;
    static UIApplicationWillResignActiveNotification: &'static NSString;
    static UIAccessibilityReduceMotionStatusDidChangeNotification: &'static NSString;
    static NSProcessInfoPowerStateDidChangeNotification: &'static NSString;
    static NSProcessInfoThermalStateDidChangeNotification: &'static NSString;
    fn NSLog(format: &NSString, ...);
    fn nw_path_monitor_create() -> *mut c_void;
    fn nw_path_monitor_set_queue(monitor: *mut c_void, queue: &DispatchQueue);
    fn nw_path_monitor_set_update_handler(
        monitor: *mut c_void,
        handler: &DynBlock<dyn Fn(*mut c_void)>,
    );
    fn nw_path_monitor_start(monitor: *mut c_void);
    fn nw_path_get_status(path: *mut c_void) -> i32;
}

#[derive(Default)]
struct Settings {
    integration: Option<String>,
    refusal: Option<String>,
}

static STATE_DIRECTORY: OnceLock<String> = OnceLock::new();
static ENGINE: OnceLock<Value> = OnceLock::new();
static MISSING_EXTENSIONS: OnceLock<Vec<String>> = OnceLock::new();

static SETTINGS: Mutex<Settings> = Mutex::new(Settings {
    integration: None,
    refusal: None,
});

fn taken<T: objc2::Message>(pointer: *mut T) -> Option<Retained<T>> {
    unsafe { Retained::retain_autoreleased(pointer) }
}

fn text_of(pointer: *mut NSString) -> String {
    taken(pointer)
        .map(|text| text.to_string())
        .unwrap_or_default()
}

fn dictionary_json(pointer: *mut NSDictionary) -> Value {
    taken(pointer).map_or_else(|| json!({}), |dictionary| json_value(&dictionary))
}

fn status(stage: &str) {
    let settings = SETTINGS
        .lock()
        .map(|settings| (settings.integration.clone(), settings.refusal.clone()))
        .unwrap_or_default();
    let facts = json!({
        "engine": ENGINE.get().cloned().unwrap_or_else(|| json!({})),
        "phoenixAccess": crate::launch::access_gate::status(),
        "settings": settings.0.unwrap_or_default(),
        "settingsRefusal": settings.1.unwrap_or_default(),
        "missingExtensions": MISSING_EXTENSIONS.get().cloned().unwrap_or_default(),
        "browserLogin": dictionary_json(crate::host::browser_login::astral_browser_login_status().cast()),
        "route": crate::phoenix::settings::route(),
        "device": text_of(crate::launch::virtual_camera::astral_device_model()),
        "timings": crate::phoenix::settings::timings(),
    });
    app::launch::write_status(stage, &facts.to_string());

    unsafe {
        NSLog(
            &NSString::from_str("astral %@"),
            &*NSString::from_str(stage),
        )
    };
}

pub fn state_directory() -> &'static str {
    STATE_DIRECTORY.get().map_or("", String::as_str)
}

fn own_image() -> Option<libc::Dl_info> {
    let mut info: libc::Dl_info = unsafe { core::mem::zeroed() };
    let address = astral_resource_directory as *const c_void;
    let found = unsafe { libc::dladdr(address, &mut info) } != 0 && !info.dli_fname.is_null();

    found.then_some(info)
}

fn standardized(path: &str) -> String {
    let path = NSString::from_str(path);
    let standard: Retained<NSString> = unsafe { msg_send![&*path, stringByStandardizingPath] };

    standard.to_string()
}

fn tweak_resource_directory() -> Option<String> {
    let image = own_image()?;
    let loaded = unsafe { core::ffi::CStr::from_ptr(image.dli_fname) }
        .to_string_lossy()
        .into_owned();
    let parent = std::path::Path::new(&loaded)
        .parent()?
        .to_string_lossy()
        .into_owned();

    Some(standardized(&format!("{parent}/../../../usr/lib/astral")))
}

fn bundle_path() -> String {
    let bundle: Retained<AnyObject> = unsafe { msg_send![class!(NSBundle), mainBundle] };
    let path: Retained<NSString> = unsafe { msg_send![&*bundle, bundlePath] };

    path.to_string()
}

pub fn resource_directory() -> &'static str {
    static DIRECTORY: OnceLock<String> = OnceLock::new();

    DIRECTORY.get_or_init(|| {
        tweak_resource_directory()
            .filter(|tweak| std::path::Path::new(tweak).exists())
            .unwrap_or_else(|| format!("{}/{SIDELOAD_BUNDLE}", bundle_path()))
    })
}

pub fn astral_resource_directory() -> *mut NSString {
    Retained::autorelease_return(NSString::from_str(resource_directory()))
}

fn info_string(key: &str) -> Option<String> {
    let bundle: Retained<AnyObject> = unsafe { msg_send![class!(NSBundle), mainBundle] };

    let value: Option<Retained<AnyObject>> =
        unsafe { msg_send![&*bundle, objectForInfoDictionaryKey: &*NSString::from_str(key)] };

    value.map(|value| {
        let description: Retained<NSString> = unsafe { msg_send![&*value, description] };
        description.to_string()
    })
}

fn discord_version() -> String {
    let short = info_string("CFBundleShortVersionString").unwrap_or_else(|| "?".into());
    let build = info_string("CFBundleVersion").unwrap_or_else(|| "?".into());

    format!("{short} ({build})")
}

pub fn preferred_languages() -> Vec<String> {
    let languages: Retained<NSArray<NSString>> =
        unsafe { msg_send![class!(NSLocale), preferredLanguages] };

    languages
        .iter()
        .map(|language| language.to_string())
        .collect()
}

fn read_phone_clock() {
    let locale: Retained<AnyObject> = unsafe { msg_send![class!(NSLocale), currentLocale] };

    let pattern: Option<Retained<NSString>> = unsafe {
        msg_send![
            class!(NSDateFormatter),
            dateFormatFromTemplate: &*NSString::from_str(PREFERRED_HOUR),
            options: 0usize,
            locale: &*locale
        ]
    };

    let Some(pattern) = pattern else { return };

    set_phone_clock(if pattern.to_string().contains(DAY_HALF) {
        DayClock::TwelveHours
    } else {
        DayClock::TwentyFourHours
    });
}

fn system() -> String {
    let device: Retained<AnyObject> = unsafe { msg_send![class!(UIDevice), currentDevice] };
    let name: Retained<NSString> = unsafe { msg_send![&*device, systemName] };
    let version: Retained<NSString> = unsafe { msg_send![&*device, systemVersion] };

    format!("{name} {version}")
}

fn launch_environment() -> Value {
    let binary_uuid = own_image()
        .map(|image| crate::phoenix::image::image_uuid(image.dli_fbase.cast_const()))
        .unwrap_or_default();
    let sideloaded = resource_directory().ends_with(SIDELOAD_BUNDLE);

    json!({
        "package_version": PACKAGE_VERSION,
        "binary_uuid": binary_uuid,
        "phoenix_uuid": text_of(crate::phoenix::image::astral_phoenix_uuid()),
        "install_mode": if sideloaded { "sideload" } else { "package" },
        "device": text_of(crate::launch::virtual_camera::astral_device_model()),
        "architecture": if cfg!(target_arch = "aarch64") { "arm64" } else { "unknown" },
        "system": system(),
        "locale": preferred_languages().first().cloned().unwrap_or_default(),
    })
}

fn user_directory(directory: usize) -> Option<String> {
    let manager: Retained<AnyObject> = unsafe { msg_send![class!(NSFileManager), defaultManager] };

    let urls: Retained<NSArray<AnyObject>> =
        unsafe { msg_send![&*manager, URLsForDirectory: directory, inDomains: USER_DOMAIN] };

    let url = urls.firstObject()?;
    let path: Option<Retained<NSString>> = unsafe { msg_send![&*url, path] };

    path.map(|path| path.to_string())
}

fn prepare(state_directory: &str) {
    app::prepare(Launch {
        platform: Platform::Ios,
        version: VERSION.to_owned(),
        commit: COMMIT.to_owned(),
        property_names: Vec::new(),
        state_directory: state_directory.to_owned(),
        discord_directory: user_directory(APPLICATION_SUPPORT_DIRECTORY).unwrap_or_default(),
        resource_directory: resource_directory().to_owned(),
        languages: preferred_languages()
            .into_iter()
            .filter(|language| !language.is_empty())
            .collect(),
        discord_version: discord_version(),
        environment: launch_environment(),
    });
}

fn route_changed() {
    let stage = app::launch::last_stage();
    status(if stage.is_empty() {
        "route-changed"
    } else {
        &stage
    });
}

fn install_settings() -> bool {
    if SETTINGS
        .lock()
        .is_ok_and(|settings| settings.integration.is_some())
    {
        return true;
    }

    let refusal = crate::phoenix::settings::install();

    let Ok(mut settings) = SETTINGS.lock() else {
        return false;
    };

    match refusal {
        None => {
            settings.integration = Some("phoenix".into());
            true
        }
        Some(refusal) => {
            settings.refusal = Some(refusal);
            false
        }
    }
}

pub fn after(delay: Duration, action: impl FnOnce() + Send + 'static) {
    let later = DispatchTime::try_from(delay).unwrap_or(DispatchTime::NOW);
    let _ = DispatchQueue::main().after(later, action);
}

fn is_recovering() -> bool {
    app::state::app().is_some_and(|current| current.recovering())
}

fn use_discord_strings() {
    let assets = std::path::PathBuf::from(bundle_path());
    let data = assets.join("Frameworks/PhoenixFatClient.framework/Data");
    astral_core::discord::strings::set_source(astral_core::discord::strings::Source::Pack {
        pack: data.join("strings.pack"),
        data,
        assets,
    });
}

fn start_plugins() {
    if !app::launch::claim_start() {
        return;
    }

    use_discord_strings();
    crate::phoenix::dynamic_cutout::astral_initialize_dynamic_cutout();
    crate::phoenix::key_commands::astral_install_key_commands();
    crate::interface::reduced_motion::astral_install_reduced_motion();
    app::start();
    crate::phoenix::message_menu::astral_install_message_menu();
    crate::interface::audio_rate::astral_install_audio_rate();
    crate::phoenix::tooltips::astral_install_tooltips();
    crate::interface::emoji_composer::astral_install_emoji_composer();
    crate::interface::lua_composer::astral_install_lua_composer();
    crate::launch::crash_reports::astral_start_crash_reports();
    crate::interface::motion_recorder::astral_start_motion_recorder();
    after(LAUNCH_SUCCESS_DELAY, app::mark_ready);
    crate::phoenix::settings::record_moment("pluginsMs");
    crate::phoenix::settings::plugins_ready();
    crate::phoenix::settings::astral_phoenix_refresh_decorations();
    status(if is_recovering() {
        "plugins-recovery"
    } else {
        "ready"
    });
}

fn emit(event: Event) {
    app::emit_event(event.value());
}

fn check_readiness() {
    let compatibility = text_of(crate::phoenix::image::astral_phoenix_compatibility());
    let readiness = app::launch::check_readiness(&compatibility);

    if readiness.action == READINESS_START {
        let installed = install_settings();
        start_plugins();

        if !installed {
            status("settings-hook-refused");
        }

        emit(Event::AppForeground);
        crate::host::trait_events::watch();
        return;
    }

    if readiness.report {
        status(&compatibility);
    }

    if readiness.action == READINESS_RETRY {
        after(READINESS_RETRY_DELAY, check_readiness);
    }
}

fn foregrounded() {
    app::mark_visible();
    crate::interface::reduced_motion::read();
    crate::interface::power_saving::read();
    read_phone_clock();
    crate::host::requests::hold_next();

    if app::launch::foregrounded() {
        check_readiness();
    }
}

fn backgrounded() {
    if app::launch::started() {
        emit(Event::AppBackground);
    }

    app::mark_hidden();
}

pub fn emit_host_event(event: Event) {
    if app::launch::started() {
        emit(event);
    }
}

fn observe_network() {
    static LAST_STATUS: Mutex<Option<i32>> = Mutex::new(None);
    let monitor = unsafe { nw_path_monitor_create() };

    if monitor.is_null() {
        return;
    }

    unsafe { nw_path_monitor_set_queue(monitor, DispatchQueue::main()) };
    let handler = RcBlock::new(|path: *mut c_void| {
        let status = if unsafe { nw_path_get_status(path) } == PATH_SATISFIED {
            PATH_SATISFIED
        } else {
            PATH_UNSATISFIED
        };

        let Ok(mut last) = LAST_STATUS.lock() else {
            return;
        };

        let changed = last.is_some_and(|previous| previous != status);
        *last = Some(status);
        drop(last);

        if changed {
            emit_host_event(if status == PATH_SATISFIED {
                Event::NetworkOnline
            } else {
                Event::NetworkOffline
            });
        }
    });
    unsafe { nw_path_monitor_set_update_handler(monitor, &handler) };
    unsafe { nw_path_monitor_start(monitor) };
}

fn observe(center: &AnyObject, name: &NSString, action: fn()) {
    let main: Retained<AnyObject> = unsafe { msg_send![class!(NSOperationQueue), mainQueue] };
    let handler = RcBlock::new(move |_: core::ptr::NonNull<AnyObject>| action());
    let nothing: *const AnyObject = core::ptr::null();

    let _: Retained<AnyObject> = unsafe {
        msg_send![center, addObserverForName: name, object: nothing, queue: &*main, usingBlock: &*handler]
    };
}

fn notification_center() -> Retained<AnyObject> {
    unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] }
}

pub fn when_active(action: fn()) {
    observe(
        &notification_center(),
        unsafe { UIApplicationDidBecomeActiveNotification },
        action,
    );
}

fn observe_lifecycle() {
    let center = notification_center();

    observe(
        &center,
        unsafe { UIApplicationDidReceiveMemoryWarningNotification },
        || emit_host_event(Event::AppMemoryWarning),
    );
    observe(
        &center,
        unsafe { UIApplicationUserDidTakeScreenshotNotification },
        || emit_host_event(Event::AppScreenshot),
    );
    observe_network();
    observe(
        &center,
        unsafe { UIAccessibilityReduceMotionStatusDidChangeNotification },
        crate::interface::reduced_motion::read,
    );

    for name in unsafe {
        [
            NSProcessInfoPowerStateDidChangeNotification,
            NSProcessInfoThermalStateDidChangeNotification,
        ]
    } {
        observe(&center, name, crate::interface::power_saving::read);
    }

    observe(
        &center,
        unsafe { UIApplicationDidBecomeActiveNotification },
        foregrounded,
    );
    observe(
        &center,
        unsafe { UIApplicationDidEnterBackgroundNotification },
        backgrounded,
    );
    observe(
        &center,
        unsafe { UIApplicationWillResignActiveNotification },
        || emit_host_event(Event::AppInactive),
    );
}

fn application_state() -> isize {
    let application: Retained<AnyObject> =
        unsafe { msg_send![class!(UIApplication), sharedApplication] };

    unsafe { msg_send![&*application, applicationState] }
}

fn create_state_directory() -> Option<String> {
    let documents = user_directory(DOCUMENT_DIRECTORY)?;
    let directory = format!("{documents}/astral");
    std::fs::create_dir_all(&directory).ok()?;

    Some(directory)
}

/// Keeps what astral can download or build again out of the phone's backups.
fn leave_out_of_backups(state_directory: &str) {
    for folder in REBUILT_FOLDERS {
        let path = format!("{state_directory}/{folder}");

        if std::fs::create_dir_all(&path).is_err() {
            continue;
        }

        let url: Retained<AnyObject> = unsafe {
            msg_send![class!(NSURL), fileURLWithPath: &*NSString::from_str(&path), isDirectory: true]
        };

        let yes: Retained<AnyObject> = unsafe { msg_send![class!(NSNumber), numberWithBool: true] };

        let excluded: bool = unsafe {
            msg_send![&*url, setResourceValue: &*yes, forKey: NSURLIsExcludedFromBackupKey, error: core::ptr::null_mut::<*mut AnyObject>()]
        };

        if !excluded {
            app::host::log(&format!("Failed to keep {folder} out of backups"));
        }
    }
}

fn may_start(state_directory: &str) -> bool {
    app::stand_aside::may_start(
        state_directory,
        &Build {
            astral: app::astral_build(VERSION, COMMIT),
            discord: discord_version(),
        },
    )
}

fn note_background_launch() {
    if application_state() == BACKGROUND_STATE {
        app::opened_unseen();
    }
}

extern "C" fn bootstrap() {
    if !crate::phoenix::image::astral_is_discord_app().as_bool() {
        return;
    }

    astral_data::give_to_app();

    if !crate::launch::environment_report::in_live_container() {
        astral_app_group::install(astral_app_group::Fallback::PrivateFolder);
    }

    crate::launch::build_number::astral_restore_discord_build();
    crate::host::browser_login::astral_install_browser_login();
    crate::launch::virtual_camera::astral_fix_virtual_camera();
    let state_directory = create_state_directory();

    if let Some(directory) = &state_directory {
        let _ = STATE_DIRECTORY.set(directory.clone());
        crate::launch::virtual_session::astral_sync_virtual_session(&NSString::from_str(directory));

        if !may_start(directory) {
            crate::launch::stand_aside::offer_astral();
            return;
        }
    }

    crate::host::incoming_links::astral_route_incoming_links();
    crate::host::notification_taps::install();
    crate::host::shortcut_notifications::install();
    crate::host::background_refresh::install();
    crate::host::network_filter::install();
    let _ = ENGINE.set(dictionary_json(
        crate::launch::engine_selection::astral_force_phoenix().cast(),
    ));
    crate::launch::access_gate::arm();
    crate::assets::image_assets::astral_install_image_assets();
    crate::assets::font_packs::astral_install_font_packs();
    crate::assets::name_fonts::install();
    crate::assets::web_scripts::astral_install_web_scripts();

    let Some(state_directory) = state_directory else {
        return;
    };

    crate::host::requests::attach();
    prepare(&state_directory);

    if std::env::var_os(PREWARMING).is_some() {
        app::opened_unseen();
    }

    let rebuilt = state_directory.clone();
    astral_core::support::executor::spawn(move || leave_out_of_backups(&rebuilt));
    let _ = MISSING_EXTENSIONS.set(crate::launch::app_extensions::missing_extensions());
    crate::phoenix::settings::on_route_change(route_changed);
    crate::phoenix::settings::start_route_when_loaded(start_plugins);
    DispatchQueue::main().exec_async(|| {
        status("injected");
        crate::launch::environment_report::astral_start_https_check();
        crate::launch::app_extensions::astral_report_missing_app_extensions();
        observe_lifecycle();

        if application_state() == BACKGROUND_STATE {
            app::opened_maybe_unseen();
        } else {
            app::opened_seen();
        }

        after(UNSEEN_AFTER, note_background_launch);

        if application_state() == ACTIVE_STATE {
            app::visibility::set(true);
            check_readiness();
        }
    });
}

#[used]
#[unsafe(link_section = "__DATA,__mod_init_func")]
static BOOTSTRAP: extern "C" fn() = bootstrap;
