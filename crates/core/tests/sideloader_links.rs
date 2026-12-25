use astral_core::settings::pages::{
    Installed, Variant, installs_with_side_store, release_ipa, sideloader_links,
};

const IPA: &str =
    "https://github.com/astral-app/astral/releases/download/v0.13.0/astral-0.13.0.ipa";

#[test]
fn every_sideloader_gets_an_install_link() {
    assert_eq!(release_ipa("0.13.0", Variant::Full), IPA);
    assert_eq!(
        release_ipa("0.13.0", Variant::Slim),
        "https://github.com/astral-app/astral/releases/download/v0.13.0/astral-0.13.0-slim.ipa"
    );
    let links = sideloader_links(IPA, &Installed::default(), |_| false);
    let names: Vec<&str> = links.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["AltStore", "SideStore", "Feather"]);
    assert_eq!(links[2].1, format!("feather://install/{IPA}"));
    assert!(
        links[0]
            .1
            .starts_with("altstore-classic://install?url=https%3A%2F%2Fgithub.com%2F")
    );
    assert!(
        links[1]
            .1
            .starts_with("sidestore://install?url=https%3A%2F%2F")
    );
}

#[test]
fn the_installing_sideloader_comes_first() {
    let names = |signing: &str| {
        let install = Installed {
            signing: signing.to_owned(),
            live_container: false,
        };

        sideloader_links(IPA, &install, |scheme| scheme == "feather://")
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        names("Development · SideStore"),
        ["SideStore", "Feather", "AltStore"]
    );
    assert_eq!(
        names("Development · AltStore/SideStore"),
        ["AltStore", "SideStore", "Feather"]
    );
    assert_eq!(names(""), ["Feather", "AltStore", "SideStore"]);
}

#[test]
fn live_container_comes_first_without_asking_ios() {
    let install = Installed {
        signing: "Development · SideStore".to_owned(),
        live_container: true,
    };

    let links = sideloader_links(IPA, &install, |scheme| {
        assert_ne!(scheme, "livecontainer://");
        false
    });
    let names: Vec<&str> = links.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["LiveContainer", "SideStore", "AltStore", "Feather"]);
    assert_eq!(
        links[0].1,
        "livecontainer://install?url=https%3A%2F%2Fgithub.com%2Fastral-app%2Fastral%2Freleases%2Fdownload%2Fv0.13.0%2Fastral-0.13.0.ipa"
    );
}

#[test]
fn only_side_store_gets_the_built_update_directly() {
    let direct = |signing: &str, live_container: bool, present: &[&str]| {
        let install = Installed {
            signing: signing.to_owned(),
            live_container,
        };

        installs_with_side_store(&install, |scheme| present.contains(&scheme))
    };

    let both = ["sidestore://", "altstore-classic://"];

    assert!(direct("Development · SideStore", false, &both));
    assert!(direct(
        "Development · AltStore/SideStore",
        false,
        &["sidestore://"]
    ));
    assert!(!direct("Development · AltStore/SideStore", false, &both));
    assert!(!direct("Development · Feather", false, &both));
    assert!(!direct("Development · SideStore", false, &[]));
    assert!(!direct("Development · SideStore", true, &both));
}
