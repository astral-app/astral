use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};
use jni::strings::JNIStr;
use serde_json::json;

use super::{content, intents};
use crate::runtime::java;

const ANDROID_8: i32 = 26;
const ASTRAL_PREFIX: &str = "app.astral.icon.";
const ACTION_MAIN: &str = "android.intent.action.MAIN";
const CATEGORY_LAUNCHER: &str = "android.intent.category.LAUNCHER";
const MATCH_DISABLED_COMPONENTS: i32 = 0x200;
const STATE_DEFAULT: i32 = 0;
const STATE_ENABLED: i32 = 1;
const STATE_DISABLED: i32 = 2;
const DONT_KILL_APP: i32 = 1;
const PREFERENCES: &str = "astral_app_icon";
const DISCORD_ICON: &str = "discord";

#[derive(Clone, Debug, PartialEq, Eq)]
struct LauncherEntry {
    name: String,
    target: String,
    shown: bool,
    shown_by_default: bool,
}

impl LauncherEntry {
    fn is_astral(&self) -> bool {
        self.name.starts_with(ASTRAL_PREFIX)
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Switch {
    show: String,
    hide: Vec<String>,
}

fn icon_name(entry: &str) -> &str {
    entry.strip_prefix(ASTRAL_PREFIX).unwrap_or_default()
}

fn icons(entries: &[LauncherEntry]) -> Vec<&str> {
    entries
        .iter()
        .filter(|entry| entry.is_astral())
        .map(|entry| icon_name(&entry.name))
        .collect()
}

fn shown_icon(entries: &[LauncherEntry]) -> &str {
    if shown_discord_entry(entries).is_some() {
        return "";
    }

    entries
        .iter()
        .find(|entry| entry.is_astral() && entry.shown)
        .map_or("", |entry| icon_name(&entry.name))
}

fn shown_discord_entry(entries: &[LauncherEntry]) -> Option<&LauncherEntry> {
    entries
        .iter()
        .find(|entry| !entry.is_astral() && entry.shown)
}

fn switch(entries: &[LauncherEntry], icon: &str, remembered: Option<&str>) -> Option<Switch> {
    let wanted = if icon.is_empty() {
        shown_discord_entry(entries)
            .or_else(|| {
                entries
                    .iter()
                    .find(|entry| !entry.is_astral() && Some(entry.name.as_str()) == remembered)
            })
            .or_else(|| {
                entries
                    .iter()
                    .find(|entry| !entry.is_astral() && entry.shown_by_default)
            })
    } else {
        entries
            .iter()
            .find(|entry| entry.is_astral() && icon_name(&entry.name) == icon)
    }?;

    Some(Switch {
        show: wanted.name.clone(),
        hide: entries
            .iter()
            .filter(|entry| entry.shown && entry.name != wanted.name)
            .map(|entry| entry.name.clone())
            .collect(),
    })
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

fn component<'local>(
    env: &mut Env<'local>,
    context: &JObject,
    name: &str,
) -> Result<JObject<'local>> {
    let package = intents::package_name(env, context)?;
    let name = env.new_string(name)?;

    env.new_object(
        jni::jni_str!("android/content/ComponentName"),
        jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
        &[JValue::Object(&package), JValue::Object(&name)],
    )
}

fn is_shown(
    env: &mut Env,
    context: &JObject,
    manager: &JObject,
    name: &str,
    shown_by_default: bool,
) -> Result<bool> {
    let component = component(env, context, name)?;
    let state = env
        .call_method(
            manager,
            jni::jni_str!("getComponentEnabledSetting"),
            jni::jni_sig!("(Landroid/content/ComponentName;)I"),
            &[JValue::Object(&component)],
        )?
        .i()?;

    Ok(state == STATE_ENABLED || (state == STATE_DEFAULT && shown_by_default))
}

fn text_field(env: &mut Env, activity: &JObject, name: &JNIStr) -> Result<String> {
    let value = env
        .get_field(activity, name, jni::jni_sig!("Ljava/lang/String;"))?
        .l()?;

    java::text(env, &value)
}

fn launcher_entry(
    env: &mut Env,
    context: &JObject,
    manager: &JObject,
    resolved: &JObject,
) -> Result<LauncherEntry> {
    let activity = env
        .get_field(
            resolved,
            jni::jni_str!("activityInfo"),
            jni::jni_sig!("Landroid/content/pm/ActivityInfo;"),
        )?
        .l()?;
    let name = text_field(env, &activity, jni::jni_str!("name"))?;
    let target = text_field(env, &activity, jni::jni_str!("targetActivity"))?;
    let shown_by_default = env
        .get_field(&activity, jni::jni_str!("enabled"), jni::jni_sig!("Z"))?
        .z()?;

    Ok(LauncherEntry {
        shown: is_shown(env, context, manager, &name, shown_by_default)?,
        name,
        target,
        shown_by_default,
    })
}

fn launcher_query<'local>(env: &mut Env<'local>, context: &JObject) -> Result<JObject<'local>> {
    let intent = intents::new(env, ACTION_MAIN)?;
    let category = env.new_string(CATEGORY_LAUNCHER)?;
    env.call_method(
        &intent,
        jni::jni_str!("addCategory"),
        jni::jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&category)],
    )?;
    let package = intents::package_name(env, context)?;
    intents::set_package(env, &intent, &package)?;

    Ok(intent)
}

fn launcher_entries(env: &mut Env, context: &JObject) -> Result<Vec<LauncherEntry>> {
    let manager = package_manager(env, context)?;
    let query = launcher_query(env, context)?;
    let found = env
        .call_method(
            &manager,
            jni::jni_str!("queryIntentActivities"),
            jni::jni_sig!("(Landroid/content/Intent;I)Ljava/util/List;"),
            &[
                JValue::Object(&query),
                JValue::Int(MATCH_DISABLED_COMPONENTS),
            ],
        )?
        .l()?;
    let size = env
        .call_method(&found, jni::jni_str!("size"), jni::jni_sig!("()I"), &[])?
        .i()?;
    let mut entries = Vec::new();

    for index in 0..size {
        let resolved = env
            .call_method(
                &found,
                jni::jni_str!("get"),
                jni::jni_sig!("(I)Ljava/lang/Object;"),
                &[JValue::Int(index)],
            )?
            .l()?;
        entries.push(launcher_entry(env, context, &manager, &resolved)?);
    }

    Ok(interchangeable(entries))
}

fn interchangeable(entries: Vec<LauncherEntry>) -> Vec<LauncherEntry> {
    let Some(target) = entries
        .iter()
        .find(|entry| entry.is_astral())
        .map(|entry| entry.target.clone())
    else {
        return Vec::new();
    };

    entries
        .into_iter()
        .filter(|entry| entry.target == target)
        .collect()
}

fn set_state(env: &mut Env, context: &JObject, name: &str, state: i32) -> Result<()> {
    let manager = package_manager(env, context)?;
    let component = component(env, context, name)?;
    env.call_method(
        &manager,
        jni::jni_str!("setComponentEnabledSetting"),
        jni::jni_sig!("(Landroid/content/ComponentName;II)V"),
        &[
            JValue::Object(&component),
            JValue::Int(state),
            JValue::Int(DONT_KILL_APP),
        ],
    )?;

    Ok(())
}

fn apply(env: &mut Env, context: &JObject, switch: &Switch) -> Result<()> {
    set_state(env, context, &switch.show, STATE_ENABLED)?;

    for name in &switch.hide {
        set_state(env, context, name, STATE_DISABLED)?;
    }

    Ok(())
}

pub fn state(env: &mut Env) -> Result<Option<String>> {
    if java::sdk_level(env)? < ANDROID_8 {
        return Ok(None);
    }

    let context = content::application(env)?;
    let entries = launcher_entries(env, &context)?;
    let shown = entries.iter().filter(|entry| entry.shown).count();

    if shown > 1
        && let Some(switch) = switch(&entries, shown_icon(&entries), None)
    {
        apply(env, &context, &switch)?;
    }

    Ok(Some(
        json!({
            "supported": !entries.is_empty(),
            "current": shown_icon(&entries),
            "icons": icons(&entries),
        })
        .to_string(),
    ))
}

pub fn set(env: &mut Env, icon: &str) -> Result<bool> {
    if java::sdk_level(env)? < ANDROID_8 {
        return Ok(false);
    }

    let context = content::application(env)?;
    let entries = launcher_entries(env, &context)?;
    let preferences = content::preferences(env, &context, PREFERENCES)?;
    let remembered = content::preference(env, &preferences, DISCORD_ICON)?;

    let Some(switch) = switch(&entries, icon, remembered.as_deref()) else {
        return Ok(false);
    };

    if let Some(entry) = shown_discord_entry(&entries) {
        content::edit_preference(env, &preferences, DISCORD_ICON, Some(&entry.name))?;
    }

    apply(env, &context, &switch)?;

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, shown: bool, shown_by_default: bool) -> LauncherEntry {
        LauncherEntry {
            name: name.to_owned(),
            target: "MainActivity".to_owned(),
            shown,
            shown_by_default,
        }
    }

    fn entries(shown: &str) -> Vec<LauncherEntry> {
        [
            "MainDefault",
            "MainPastel",
            "app.astral.icon.AstralIcon",
            "app.astral.icon.AstralMidnightIcon",
        ]
        .iter()
        .map(|name| entry(name, *name == shown, *name == "MainDefault"))
        .collect()
    }

    #[test]
    fn replaces_the_shown_icon() {
        assert_eq!(
            switch(&entries("MainPastel"), "AstralIcon", None),
            Some(Switch {
                show: "app.astral.icon.AstralIcon".to_owned(),
                hide: vec!["MainPastel".to_owned()],
            })
        );
    }

    #[test]
    fn returns_to_the_discord_icon_that_was_shown_before() {
        let entries = entries("app.astral.icon.AstralIcon");
        let back = switch(&entries, "", Some("MainPastel")).expect("switch");
        assert_eq!(back.show, "MainPastel");
        assert_eq!(back.hide, ["app.astral.icon.AstralIcon"]);
        assert_eq!(
            switch(&entries, "", Some("gone")).expect("switch").show,
            "MainDefault"
        );
    }

    #[test]
    fn keeps_the_discord_icon_when_discord_switched_on_its_own() {
        let mut entries = entries("app.astral.icon.AstralIcon");
        entries[1].shown = true;
        assert_eq!(shown_icon(&entries), "");
        let settled = switch(&entries, shown_icon(&entries), None).expect("switch");
        assert_eq!(settled.show, "MainPastel");
        assert_eq!(settled.hide, ["app.astral.icon.AstralIcon"]);
    }

    #[test]
    fn offers_nothing_without_astral_entries_and_skips_other_apps_screens() {
        assert!(interchangeable(vec![entry("MainDefault", true, true)]).is_empty());
        let mut entries = entries("MainDefault");
        entries.push(LauncherEntry {
            target: String::new(),
            ..entry("LeakActivity", true, true)
        });
        let entries = interchangeable(entries);
        assert_eq!(entries.len(), 4);
        assert_eq!(icons(&entries), ["AstralIcon", "AstralMidnightIcon"]);
        assert_eq!(switch(&entries, "AstralGoneIcon", None), None);
    }
}
