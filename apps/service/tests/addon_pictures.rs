use astral_service::addon_pictures::{digest, picture_type};

#[test]
fn only_pictures_of_packs_are_stored() {
    for (path, kind) in [
        ("catalog/emoji-packs/fluent/emoji/1f30c.png", "image/png"),
        (
            "catalog/emoji-packs/fluent/animated/1f30c.webp",
            "image/webp",
        ),
        (
            "catalog/bundles/fair-dinkum/emoji-pack/emoji/1f30c.png",
            "image/png",
        ),
    ] {
        assert_eq!(picture_type(path), Some(kind), "{path}");
    }

    for path in [
        "catalog/index.toml",
        "catalog/emoji-packs/fluent/signature",
        "catalog/emoji-packs/../emoji/a.png",
        "catalog/emoji-packs/fluent/emoji/a.html",
        "catalog/emoji-packs/fluent/emoji/deep/a.png",
        "catalog/plugins/fluent/emoji/a.png",
        "catalog/emoji-packs/fluent/emoji/.png",
    ] {
        assert_eq!(picture_type(path), None, "{path}");
    }
}

#[test]
fn a_digest_is_64_lowercase_hex_digits() {
    let sum = "0a".repeat(32);

    assert_eq!(digest(&sum), Some(vec![10; 32]));
    assert_eq!(digest(&sum.to_uppercase()), None);
    assert_eq!(digest(&sum[2..]), None);
}
