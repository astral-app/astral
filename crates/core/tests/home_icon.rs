use astral_core::app::home_icon::{Clip, finish, link_to_this_app, profile, square};
use image::{ImageFormat, Rgb, RgbImage};
use serde_json::json;

const RED: Rgb<u8> = Rgb([200, 0, 0]);
const BLUE: Rgb<u8> = Rgb([0, 0, 200]);

fn wide_picture() -> Vec<u8> {
    let picture = RgbImage::from_fn(300, 100, |column, _| {
        if (100..200).contains(&column) {
            BLUE
        } else {
            RED
        }
    });
    let mut bytes = Vec::new();
    picture
        .write_to(&mut std::io::Cursor::new(&mut bytes), ImageFormat::Png)
        .expect("png");
    bytes
}

#[test]
fn an_icon_is_the_middle_square_of_the_picture() {
    let icon = square(&wide_picture(), 180).expect("icon");
    let icon = image::load_from_memory(&icon).expect("decodes").to_rgb8();
    assert_eq!(icon.dimensions(), (180, 180));
    assert!(icon.pixels().all(|pixel| *pixel == BLUE));
    assert_eq!(square(b"not a picture", 180), None);
}

#[test]
fn the_web_clip_opens_this_discord_and_can_be_removed() {
    let profile = profile(&Clip {
        icon: b"icon",
        opens: "astral://",
        bundle: "com.example.<discord>",
        description: "Adds an icon & opens Discord.",
        ids: [[0x1a; 16], [0x2b; 16]],
    });

    for expected in [
        "<key>PayloadType</key><string>com.apple.webClip.managed</string>",
        "<key>URL</key><string>astral://</string>",
        "<key>Icon</key><data>aWNvbg==</data>",
        "<key>IsRemovable</key><true/>",
        "<key>PayloadRemovalDisallowed</key><false/>",
        "<string>com.example.&lt;discord&gt;</string>",
        "<string>Adds an icon &amp; opens Discord.</string>",
        "<string>1A1A1A1A-1A1A-1A1A-1A1A-1A1A1A1A1A1A</string>",
        "<string>app.astral.icon.profile.2B2B2B2B-2B2B-2B2B-2B2B-2B2B2B2B2B2B</string>",
    ] {
        assert!(profile.contains(expected), "{expected}");
    }
}

#[test]
fn the_icon_uses_the_link_only_this_app_answers() {
    let link = |schemes: serde_json::Value| link_to_this_app(&json!({ "urlSchemes": schemes }));

    assert_eq!(link(json!(["discord", "astral"])), "astral://");
    assert_eq!(link(json!(["discord"])), "discord://");
    assert_eq!(link(json!(null)), "discord://");
}

#[test]
fn an_answer_nobody_asked_for_is_not_taken() {
    assert!(!finish(0, Ok(b"photo")));
}
