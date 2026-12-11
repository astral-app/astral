use astral_tools::usbmux::{connect_request, device_id, encode, request, result_number};
use plist::{Dictionary, Value};

fn device(id: u64, serial: &str, connection: &str) -> Value {
    let mut properties = Dictionary::new();
    properties.insert("SerialNumber".into(), Value::from(serial));
    properties.insert("ConnectionType".into(), Value::from(connection));
    let mut entry = Dictionary::new();
    entry.insert("DeviceID".into(), Value::from(id));
    entry.insert("Properties".into(), Value::Dictionary(properties));
    Value::Dictionary(entry)
}

fn device_list(devices: Vec<Value>) -> Value {
    let mut reply = Dictionary::new();
    reply.insert("DeviceList".into(), Value::Array(devices));
    Value::Dictionary(reply)
}

#[test]
fn a_packet_carries_a_little_endian_header_and_an_xml_plist() {
    let packet = encode(7, &request("ListDevices")).expect("packet");

    let field =
        |index: usize| u32::from_le_bytes(packet[index * 4..index * 4 + 4].try_into().unwrap());

    assert_eq!(field(0) as usize, packet.len());
    assert_eq!((field(1), field(2), field(3)), (1, 8, 7));
    let body = Value::from_reader(std::io::Cursor::new(&packet[16..])).expect("plist");
    let message = body.as_dictionary().expect("dictionary");
    assert_eq!(
        message.get("MessageType").and_then(Value::as_string),
        Some("ListDevices")
    );
}

#[test]
fn connect_sends_the_port_in_network_byte_order() {
    let message = connect_request(3, 9325);
    assert_eq!(
        message.get("DeviceID").and_then(Value::as_unsigned_integer),
        Some(3)
    );
    assert_eq!(
        message
            .get("PortNumber")
            .and_then(Value::as_unsigned_integer),
        Some(u64::from(9325_u16.to_be()))
    );
}

#[test]
fn the_usb_connection_of_a_device_wins_over_its_network_one() {
    let devices = device_list(vec![
        device(1, "00008030-AAA", "Network"),
        device(2, "00008030-aaa", "USB"),
        device(3, "00008030-BBB", "USB"),
    ]);
    assert_eq!(device_id(&devices, "00008030-AAA"), Some(2));
    assert_eq!(device_id(&devices, "00008030-CCC"), None);
    assert_eq!(
        device_id(&device_list(vec![device(4, "X", "Network")]), "X"),
        Some(4)
    );
}

#[test]
fn a_result_reply_reads_its_number() {
    let mut reply = Dictionary::new();
    reply.insert("MessageType".into(), Value::from("Result"));
    reply.insert("Number".into(), Value::from(0_u64));
    assert_eq!(result_number(&Value::Dictionary(reply)), Some(0));
}
