//! Compiles astral's Icon Composer files into the catalog that `build-ipa` adds to Discord's.

use std::path::Path;
use std::process::Command;

use astral_tools_build::asset_catalog::{ANY_DEVICE, AssetCatalog, IPHONE};
use astral_tools_build::repo;
use serde_json::json;

use crate::ipa::ALTERNATE_ICONS;

const USAGE: &str = "usage: astral app-icons (needs Xcode)";
pub const CATALOG: &str = "AppIcons.car";
const FLAT_SIZES: [(&str, &str, &str, &str); 2] = [
    ("iphone", "60x60", "2x", "60x60@2x"),
    ("iphone", "60x60", "3x", "60x60@3x"),
];

fn write_flat_icons(source: &Path, catalog: &Path) -> Result<(), String> {
    for name in ALTERNATE_ICONS {
        let folder = catalog.join(format!("{name}.appiconset"));
        std::fs::create_dir_all(&folder)
            .map_err(|error| format!("{}: {error}", folder.display()))?;
        let mut images = Vec::new();

        for (idiom, size, scale, suffix) in FLAT_SIZES {
            let file = format!("{name}{suffix}.png");
            std::fs::copy(source.join(&file), folder.join(&file))
                .map_err(|error| format!("{file}: {error}"))?;
            images.push(json!({ "idiom": idiom, "size": size, "scale": scale, "filename": file }));
        }

        let contents = json!({ "images": images, "info": { "author": "xcode", "version": 1 } });
        std::fs::write(folder.join("Contents.json"), contents.to_string())
            .map_err(|error| format!("{}: {error}", folder.display()))?;
    }

    Ok(())
}

fn compile(inputs: &[&Path], output: &Path) -> Result<AssetCatalog, String> {
    std::fs::create_dir_all(output).map_err(|error| format!("{}: {error}", output.display()))?;
    let result = Command::new("xcrun")
        .arg("actool")
        .args(inputs)
        .arg("--compile")
        .arg(output)
        .args(["--platform", "iphoneos"])
        .args(["--minimum-deployment-target", "18.0"])
        .args(["--target-device", "iphone"])
        .args(["--app-icon", ALTERNATE_ICONS[0]])
        .args(["--alternate-app-icon", ALTERNATE_ICONS[1]])
        .arg("--output-partial-info-plist")
        .arg(output.join("partial.plist"))
        .output()
        .map_err(|error| format!("Failed to run actool: {error}"))?;
    let compiled = output.join("Assets.car");

    if !compiled.exists() {
        return Err(format!(
            "actool compiled nothing: {}",
            String::from_utf8_lossy(&result.stdout)
        ));
    }

    AssetCatalog::read(
        std::fs::read(&compiled).map_err(|error| format!("{}: {error}", compiled.display()))?,
    )
}

/// Before iOS 26 the flat pictures are shown, from then on the layered ones.
pub fn run(arguments: &[String]) -> Result<(), String> {
    if !arguments.is_empty() {
        return Err(USAGE.to_owned());
    }

    let source = repo::root()?.join("apps/ios/app-icons");
    let work = repo::scratch()?;
    let flat = work.0.join("Assets.xcassets");
    write_flat_icons(&source, &flat)?;
    let mut catalog = compile(&[&flat], &work.0.join("flat"))?;
    catalog.keep_device(IPHONE)?;
    let layered = ALTERNATE_ICONS.map(|name| source.join(format!("{name}.icon")));
    let mut glass = compile(&[&layered[0], &layered[1]], &work.0.join("glass"))?;
    glass.keep_device(ANY_DEVICE)?;
    catalog.add(&glass)?;
    let bytes = catalog.write()?;
    let output = source.join(CATALOG);
    std::fs::write(&output, &bytes).map_err(|error| format!("{}: {error}", output.display()))?;
    println!("wrote {} ({} KB)", output.display(), bytes.len() / 1000);

    Ok(())
}
