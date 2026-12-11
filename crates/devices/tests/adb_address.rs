use std::net::SocketAddr;

use astral_devices::adb::device_address;

#[test]
fn emulator_serials_map_to_their_adbd_port() {
    let expected: SocketAddr = "127.0.0.1:5555".parse().expect("address");

    assert_eq!(device_address(""), Some(expected));
    assert_eq!(device_address("emulator-5554"), Some(expected));
    assert_eq!(
        device_address("emulator-5556"),
        Some("127.0.0.1:5557".parse().expect("address"))
    );
}

#[test]
fn network_serials_are_used_as_given() {
    assert_eq!(
        device_address("192.168.1.20:5555"),
        Some("192.168.1.20:5555".parse().expect("address"))
    );
    assert_eq!(device_address("R58M12345"), None);
}
