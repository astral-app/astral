use astral_tools::lua_icons::unknown_images;
use std::collections::BTreeSet;

#[test]
fn images_must_exist_in_phoenix() {
    let known: BTreeSet<String> = ["ic_mana_bell".to_owned()].into();
    let source =
        "icon = 'res://ic_mana_bell' other = 'res://ic_mana_nope' mine = 'res://astral_code'";
    assert_eq!(
        unknown_images(&known, source)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["ic_mana_nope".to_owned()]
    );
}

#[test]
fn source_prefixes_match_known_images() {
    let known: BTreeSet<String> = ["rn_status_idle".to_owned()].into();
    let source = "dot = 'res://rn_status_' gone = 'res://rn_missing_'";
    assert_eq!(
        unknown_images(&known, source)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["rn_missing_".to_owned()]
    );
}
