use astral_core::app::links::{
    addon_page, astral_form, discord_settings_page, find_after, from_card, from_the_site,
    install_target, settings_routes,
};

use astral_core::settings::pages::known_route;

#[test]
fn reads_install_links() {
    let target = |kind: &str, identifier: &str| Some((kind.to_owned(), identifier.to_owned()));
    assert_eq!(
        install_target("astral://install/plugin/astral.reviewdb"),
        target("plugin", "astral.reviewdb")
    );
    assert_eq!(
        install_target("astral://install/theme/midnight/?ref=x"),
        target("theme", "midnight")
    );
    assert_eq!(
        install_target("discord://app/astral/install/plugin/astral.translate"),
        None
    );
    assert_eq!(
        install_target("astral://install/bundle/campfire"),
        target("bundle", "campfire")
    );
    assert_eq!(install_target("astral://install/font/x"), None);
    assert_eq!(install_target("astral://install/plugin/../etc"), None);
    assert_eq!(install_target("astral://-/channels/@me"), None);
    assert_eq!(install_target("https://astral/install/plugin/x"), None);
}

#[test]
fn reads_astral_links_that_travel_as_discord_links() {
    for form in ["discord://app/astral/", "discord://-/astral/"] {
        assert_eq!(
            astral_form(&format!("{form}install/plugin/astral.translate?ref=x")),
            "astral://install/plugin/astral.translate?ref=x"
        );
    }

    assert_eq!(astral_form("astral://settings"), "astral://settings");
    assert_eq!(
        astral_form("discord://-/channels/1/2"),
        "discord://-/channels/1/2"
    );
}

#[test]
fn an_addon_page_of_the_site_opens_the_same_page_here() {
    let page =
        |url: &str| from_the_site(url).and_then(|link| addon_page(&link).map(ToOwned::to_owned));

    assert_eq!(
        page("https://astral.llc/addons/astral.translate/?ref=x#reviews").as_deref(),
        Some("astral.translate")
    );
    assert_eq!(
        page("https://astral.llc/addons/campfire").as_deref(),
        Some("campfire")
    );

    for elsewhere in [
        "https://astral.llc/addons/",
        "https://astral.llc/install",
        "https://astral.llc/addons/a/b",
        "https://astral.llc.example.com/addons/campfire",
    ] {
        assert_eq!(page(elsewhere), None, "{elsewhere}");
    }
}

#[test]
fn reads_settings_links() {
    let routes = |list: &[&str]| {
        Some(
            list.iter()
                .map(|route| (*route).to_owned())
                .collect::<Vec<_>>(),
        )
    };

    assert_eq!(settings_routes("astral://settings"), routes(&[""]));
    assert_eq!(
        settings_routes("astral://settings/plugins/"),
        routes(&["plugins"])
    );
    assert_eq!(
        settings_routes("astral://settings/search"),
        routes(&["search"])
    );
    assert_eq!(
        settings_routes("astral://settings/plugins/plugin:astral.support-gate?from=cli"),
        routes(&["plugins", "plugin:astral.support-gate"])
    );
    assert_eq!(
        settings_routes("astral://install/plugin/astral.reviewdb"),
        None
    );
    assert_eq!(settings_routes("discord://-/settings"), None);
}

#[test]
fn reads_discord_settings_links() {
    let page = |name: &str| Some(name.to_owned());
    assert_eq!(discord_settings_page("discord://-/settings"), page(""));
    assert_eq!(discord_settings_page("discord://-/settings/"), page(""));
    assert_eq!(
        discord_settings_page("discord://-/settings/account"),
        page("account")
    );
    assert_eq!(
        discord_settings_page("discord://-/settings/premium?source=x"),
        page("premium")
    );
    assert_eq!(discord_settings_page("discord://-/settingsx"), None);
    assert_eq!(discord_settings_page("discord://-/channels/1/2"), None);
    assert_eq!(discord_settings_page("astral://settings"), None);
}

#[test]
fn reads_percent_encoded_link_queries() {
    let url =
        "astral://repo/add?url=https%3A%2F%2Fexample.com%2Findex.toml&key=ab%2Bc%3D&name=My+Repo";
    assert_eq!(
        astral_core::app::links::query(url, "url").as_deref(),
        Some("https://example.com/index.toml")
    );
    assert_eq!(
        astral_core::app::links::query(url, "key").as_deref(),
        Some("ab+c=")
    );
    assert_eq!(
        astral_core::app::links::query(url, "name").as_deref(),
        Some("My Repo")
    );
    assert_eq!(astral_core::app::links::query(url, "missing"), None);
}

#[test]
fn a_link_waits_for_the_catalog_before_it_says_an_addon_is_unknown() {
    let loads = std::cell::Cell::new(0);
    let load = || loads.set(loads.get() + 1);

    let found_after = |needed: u32| {
        loads.set(0);
        find_after(
            || (loads.get() >= needed).then_some("addon"),
            &[&load, &load],
        )
    };

    assert_eq!((found_after(0), loads.get()), (Some("addon"), 0));
    assert_eq!((found_after(1), loads.get()), (Some("addon"), 1));
    assert_eq!((found_after(2), loads.get()), (Some("addon"), 2));
    assert_eq!((found_after(3), loads.get()), (None, 2));
}

#[test]
fn only_pages_this_version_has_are_known() {
    for route in [
        "",
        "general",
        "plugins",
        "updates",
        "search",
        "plugin:astral.dashless",
        "bundle:x",
    ] {
        assert!(known_route(route), "{route}");
    }

    for route in ["anything", "plugin:", "plugin", "updates-page"] {
        assert!(!known_route(route), "{route}");
    }
}

#[test]
fn only_the_button_of_a_card_opens_an_addon_inside_discord() {
    assert_eq!(
        from_card("https://astral.llc/addons/campfire?open=astral").as_deref(),
        Some("astral://addon/campfire")
    );
    assert_eq!(from_card("https://astral.llc/addons/campfire"), None);
    assert_eq!(
        from_card("https://elsewhere.test/addons/a?open=astral"),
        None
    );
}
