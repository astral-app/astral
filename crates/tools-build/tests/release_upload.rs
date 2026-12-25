use astral_tools_build::release_upload::{largest_first, leftover};
use serde_json::json;

#[test]
fn the_largest_file_goes_first_and_folders_stay_behind() {
    let folder = astral_tools_build::repo::scratch().expect("folder");

    for (name, size) in [("b.deb", 10), ("a.deb", 10), ("astral.apks", 500)] {
        std::fs::write(folder.0.join(name), vec![0; size]).expect("file");
    }

    std::fs::create_dir(folder.0.join("inner")).expect("inner folder");

    let names: Vec<String> = largest_first(&folder.0)
        .expect("files")
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["astral.apks", "a.deb", "b.deb"]);
}

#[test]
fn only_a_file_of_the_same_name_is_replaced() {
    let assets = json!([{ "id": 7, "name": "astral.apks" }, { "id": 8, "name": "astral.ipa" }]);

    assert_eq!(leftover(&assets, "astral.ipa"), Some(8));
    assert_eq!(leftover(&assets, "astral-slim.ipa"), None);
    assert_eq!(leftover(&json!({}), "astral.ipa"), None);
}
