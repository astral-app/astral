use astral_core::settings::pages::update_route::update_links;
use serde_json::json;

const VERSION: &str = "0.61.0";
const RELEASE: &str = "https://github.com/astral-app/astral/releases";

fn android(build: &str) -> Vec<String> {
    let install = json!({ "android": true });
    let facts = json!({ "install": { "build": build } });
    update_links(VERSION, &install, &facts).expect("links")
}

#[test]
fn each_android_build_only_gets_its_own_file() {
    for (build, file, package) in [
        ("full", "astral.apks", "com.discord"),
        ("slim", "astral-slim.apks", "com.discord"),
        ("module", "astral-module.apk", "app.astral.android"),
    ] {
        let links = android(build);
        assert_eq!(links.len(), 2);
        assert!(links[0].starts_with("obtainium://app/%7B"), "{}", links[0]);
        assert!(links[0].contains(&format!("%22{package}%22")));
        assert_eq!(links[1], format!("{RELEASE}/download/v0.61.0/{file}"));
    }
}

#[test]
fn an_unknown_android_build_gets_the_release_page() {
    assert_eq!(android(""), [format!("{RELEASE}/tag/v0.61.0")]);
}

#[test]
fn a_jailbroken_install_opens_its_package_manager() {
    let install = json!({ "jailbreak": "Dopamine 2.4.9" });
    let mut facts = json!({
        "bundlePath": "/var/containers/Bundle/Application/1/Discord.app",
        "imagePath": "/var/jb/usr/lib/TweakInject/astral.dylib",
    });
    let rootless = update_links(VERSION, &install, &facts).expect("links");
    assert_eq!(rootless[0], "sileo://package/app.astral.ios");
    assert_eq!(rootless[1], "zbra://packages/app.astral.ios");
    assert_eq!(
        rootless[2],
        format!("{RELEASE}/download/v0.61.0/astral-0.61.0.deb")
    );

    facts["roothide"] = json!(true);
    let hidden = update_links(VERSION, &install, &facts).expect("links");
    assert!(hidden[2].ends_with("/astral-0.61.0-roothide.deb"));
}

#[test]
fn a_sideloaded_app_keeps_its_signer_even_on_a_jailbroken_phone() {
    let bundle = "/var/containers/Bundle/Application/1/Discord.app";
    let facts = json!({
        "bundlePath": bundle,
        "imagePath": format!("{bundle}/Frameworks/astral.dylib"),
    });
    let jailbroken = json!({ "jailbreak": "Dopamine" });
    let contained = json!({ "jailbreak": "Dopamine", "liveContainer": true });
    assert_eq!(update_links(VERSION, &jailbroken, &facts), None);
    assert_eq!(update_links(VERSION, &contained, &json!({})), None);
    assert_eq!(update_links(VERSION, &json!({}), &facts), None);
}
