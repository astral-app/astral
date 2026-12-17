use astral_service::pictures::picture_url;

#[test]
fn only_discords_shop_and_content_pictures_are_passed_on() {
    let hash = "7f9a09ebd607761f239bf5d2dc8a3a42dd384d04854d0a0fee2811cbf5d21325";

    for path in [
        "media/v1/collectibles-shop/1346499610830573669/static".to_owned(),
        "media/v1/collectibles-shop/1346499610830573669/animated".to_owned(),
        format!("assets/content/{hash}"),
        format!("assets/content/{hash}.png"),
    ] {
        assert_eq!(
            picture_url(&path),
            Some(format!("https://cdn.discordapp.com/{path}"))
        );
    }

    for path in [
        "media/v1/collectibles-shop/../x/static",
        "media/v1/collectibles-shop/1346499610830573669/other",
        "assets/content/short.png",
        "attachments/1/2/file.png",
        "",
    ] {
        assert_eq!(picture_url(path), None, "{path}");
    }
}
