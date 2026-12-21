use astral_core::settings::pages::{Variant, release_ipa, sideloader_links};

const IPA: &str =
    "https://github.com/astral-app/astral/releases/download/v0.13.0/astral-0.13.0.ipa";

#[test]
fn every_sideloader_gets_an_install_link() {
    assert_eq!(release_ipa("0.13.0", Variant::Full), IPA);
    assert_eq!(
        release_ipa("0.13.0", Variant::Slim),
        "https://github.com/astral-app/astral/releases/download/v0.13.0/astral-0.13.0-slim.ipa"
    );
    let links = sideloader_links(IPA, "", |_| false);
    let names: Vec<&str> = links.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["AltStore", "SideStore", "Feather", "RyukSign"]);
    assert_eq!(links[2].1, format!("feather://install/{IPA}"));
    assert_eq!(links[3].1, format!("feather://install/{IPA}"));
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
    let names = |install: &str| {
        sideloader_links(IPA, install, |scheme| scheme == "feather://")
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        names("Development · SideStore"),
        ["SideStore", "Feather", "AltStore", "RyukSign"]
    );
    assert_eq!(
        names("Development · AltStore/SideStore"),
        ["AltStore", "SideStore", "Feather", "RyukSign"]
    );
    assert_eq!(
        names("Development · RyukSign"),
        ["RyukSign", "Feather", "AltStore", "SideStore"]
    );
    assert_eq!(names(""), ["Feather", "AltStore", "SideStore", "RyukSign"]);
}
