use astral_service::website::bundle_key;

#[test]
fn only_digests_name_a_bundle() {
    let digest = "0123456789abcdef".repeat(4);

    assert_eq!(
        bundle_key(&format!("{digest}.tar.zst")),
        Some(format!("website/{digest}.tar.zst"))
    );

    for name in [
        digest.clone(),
        format!("{}.tar.zst", digest.to_uppercase()),
        format!("{}.tar.zst", &digest[1..]),
        "../astral/shared.tar.zst".to_owned(),
    ] {
        assert_eq!(bundle_key(&name), None, "{name}");
    }
}
