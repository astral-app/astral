use std::collections::BTreeSet;

use astral_tools_build::asset_catalog::{ANY_DEVICE, AssetCatalog, IPHONE};

const ICONS: &[u8] = include_bytes!("../../../apps/ios/app-icons/AppIcons.car");
const OURS: &str = "Astral";
const OTHERS: &str = "Others";

/// The same catalog with other names, so that every number in it is taken.
fn renamed() -> Vec<u8> {
    let mut bytes = ICONS.to_vec();

    for at in 0..bytes.len() - OURS.len() {
        if bytes[at..].starts_with(OURS.as_bytes()) {
            bytes[at..at + OURS.len()].copy_from_slice(OTHERS.as_bytes());
        }
    }

    bytes
}

fn read(bytes: &[u8]) -> AssetCatalog {
    AssetCatalog::read(bytes.to_vec()).unwrap()
}

fn rewritten(catalog: AssetCatalog) -> AssetCatalog {
    read(&catalog.write().unwrap())
}

#[test]
fn the_icons_are_made_of_their_own_layers() {
    let catalog = read(ICONS);

    for icon in ["AstralIcon", "AstralMidnightIcon"] {
        let expected: BTreeSet<String> = ["Ring back", "Ring front", "Star"]
            .into_iter()
            .map(|layer| format!("{icon}/{layer}"))
            .collect();
        assert!(catalog.layers(icon).unwrap().is_superset(&expected));
    }
}

#[test]
fn an_icon_keeps_its_layers_when_its_numbers_are_taken() {
    let mut merged = read(&renamed());
    merged.add(&read(ICONS)).unwrap();
    let merged = rewritten(merged);
    let before = read(ICONS);
    assert_eq!(merged.names().len(), before.names().len() * 2);

    for name in before.names() {
        let layers = before.layers(&name).unwrap();
        let others = |name: &String| name.replacen(OURS, OTHERS, 1);
        assert_eq!(merged.layers(&name).unwrap(), layers, "{name}");
        assert_eq!(
            merged.layers(&others(&name)).unwrap(),
            layers.iter().map(others).collect(),
            "{name}"
        );
    }
}

#[test]
fn adding_icons_twice_changes_nothing() {
    let mut catalog = read(ICONS);
    catalog.add(&read(ICONS)).unwrap();
    let catalog = rewritten(catalog);

    assert_eq!(catalog.names(), read(ICONS).names());
}

#[test]
fn a_catalog_can_be_cut_down_to_one_device() {
    let mut flat = read(ICONS);
    flat.keep_device(IPHONE).unwrap();
    assert_eq!(flat.names(), ["AstralIcon", "AstralMidnightIcon"]);

    let mut layered = read(ICONS);
    layered.keep_device(ANY_DEVICE).unwrap();
    assert_eq!(layered.names(), read(ICONS).names());
}

#[test]
fn other_files_are_refused() {
    assert!(AssetCatalog::read(b"PNG".to_vec()).is_err());
    assert!(AssetCatalog::read(ICONS[..ICONS.len() / 2].to_vec()).is_err());
}
