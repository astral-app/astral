use astral_core::app::host::{Bridge, Reply, Request};
use astral_phone::{Device, PhoneBridge};
use serde_json::{Value, json};

fn bridge(android: bool) -> PhoneBridge {
    let device: Device = serde_json::from_value(json!({ "android": android })).expect("a device");

    PhoneBridge::new(device, |_| Value::Null)
}

fn pin(bridge: &PhoneBridge) -> Reply {
    bridge.request(Request::PinShortcut {
        title: "Discord",
        url: "discord://",
        icon: b"png",
    })
}

#[test]
fn an_android_phone_refuses_what_android_has_nothing_for() {
    let android = bridge(true);

    assert!(matches!(
        android.request(Request::SetAudioRate {
            rate_permille: 1500
        }),
        Reply::Flag(false)
    ));

    for request in [
        Request::KeepAlive { on: true },
        Request::DismissSheets,
        Request::OfferPick {
            name: "wave.png",
            data: b"png",
        },
        Request::ContinueWork {
            request: 1,
            title: "Upload",
        },
    ] {
        let named = format!("{request:?}");
        assert!(
            matches!(android.request(request), Reply::Unsupported),
            "{named}"
        );
    }

    assert!(android.take_effects().is_empty());
}

#[test]
fn an_iphone_does_the_same_calls() {
    let iphone = bridge(false);

    for request in [
        Request::SetAudioRate {
            rate_permille: 1500,
        },
        Request::KeepAlive { on: true },
        Request::DismissSheets,
        Request::OfferPick {
            name: "wave.png",
            data: b"png",
        },
    ] {
        let named = format!("{request:?}");
        assert!(iphone.request(request).flag(), "{named}");
    }
}

#[test]
fn only_android_puts_an_icon_on_the_home_screen() {
    let android = bridge(true);

    assert!(pin(&android).flag());
    assert!(
        android.take_effects()[0]["line"]
            .as_str()
            .is_some_and(|line| line.contains("Discord"))
    );
    assert!(matches!(pin(&bridge(false)), Reply::Unsupported));
}

#[test]
fn an_iphone_keeps_work_going_until_it_ends() {
    let iphone = bridge(false);

    let report = || {
        iphone
            .request(Request::ReportWork {
                request: 7,
                title: "Upload",
                permille: 500,
                subtitle: "",
            })
            .flag()
    };

    assert!(!report());
    assert!(
        iphone
            .request(Request::ContinueWork {
                request: 7,
                title: "Upload"
            })
            .flag()
    );
    assert!(report());
    assert!(
        iphone
            .request(Request::EndWork {
                request: 7,
                success: true
            })
            .flag()
    );
    assert!(!report());
}
