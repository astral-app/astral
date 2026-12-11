use astral_tools::apt_site::{
    depiction, grouped, landing, manager_links, parse_packages, with_depiction,
};

const PACKAGES: &str = "Package: app.astral.ios\nName: astral\nDescription: Native client mod\nVersion: 0.10.0\nArchitecture: iphoneos-arm64e\nFilename: debs/astral-0.10.0-roothide.deb\nSize: 6914426\n\nPackage: app.astral.ios\nName: astral\nDescription: Native client mod\nVersion: 0.10.0\nArchitecture: iphoneos-arm64\nFilename: debs/astral-0.10.0.deb\nSize: 6914448\n";
const BASE: &str = "https://astral.llc/repo/";

#[test]
fn adds_a_depiction_once() {
    let control = "Package: app.astral.ios\nName: astral";
    let added = with_depiction(control, BASE);
    assert!(added.ends_with("Depiction: https://astral.llc/repo/depictions/app.astral.ios.html"));
    assert_eq!(with_depiction(&added, BASE), added);
}

#[test]
fn groups_architectures_of_one_package() {
    let stanzas = parse_packages(PACKAGES);
    assert_eq!(stanzas.len(), 2);
    assert_eq!(grouped(&stanzas)["app.astral.ios"].len(), 2);
}

#[test]
fn landing_offers_every_package_manager_and_package() {
    let page = landing(BASE, &parse_packages(PACKAGES));

    for (name, _) in manager_links(BASE) {
        assert!(page.contains(&format!("Add to {name}")), "{name}");
    }

    assert!(page.contains("sileo://source/https://astral.llc/repo/"));
    assert!(page.contains("href=\"depictions/app.astral.ios.html\""));
}

#[test]
fn depiction_links_each_download() {
    let stanzas = parse_packages(PACKAGES);
    let page = depiction(BASE, &grouped(&stanzas)["app.astral.ios"]);
    assert!(page.contains("https://astral.llc/repo/debs/astral-0.10.0-roothide.deb"));
    assert!(page.contains("<code>iphoneos-arm64</code> · 6.9 MB"));
}
