use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::UnixStream;
use std::thread;

use plist::{Dictionary, Value};

const SOCKET: &str = "/var/run/usbmuxd";
const HEADER_LENGTH: usize = 16;
const PROTOCOL_VERSION: u32 = 1;
const PLIST_MESSAGE: u32 = 8;
const CLIENT_NAME: &str = "astral";

pub struct Forward {
    _listener: thread::JoinHandle<()>,
}

pub fn encode(tag: u32, message: &Dictionary) -> Result<Vec<u8>, String> {
    let mut payload = Vec::new();
    Value::Dictionary(message.clone())
        .to_writer_xml(&mut payload)
        .map_err(|error| error.to_string())?;
    let length = u32::try_from(HEADER_LENGTH + payload.len()).map_err(|error| error.to_string())?;
    let mut packet = Vec::with_capacity(HEADER_LENGTH + payload.len());

    for field in [length, PROTOCOL_VERSION, PLIST_MESSAGE, tag] {
        packet.extend_from_slice(&field.to_le_bytes());
    }

    packet.extend_from_slice(&payload);
    Ok(packet)
}

pub fn request(message_type: &str) -> Dictionary {
    let mut message = Dictionary::new();
    message.insert("MessageType".into(), Value::from(message_type));
    message.insert("ClientVersionString".into(), Value::from(CLIENT_NAME));
    message.insert("ProgName".into(), Value::from(CLIENT_NAME));
    message
}

pub fn connect_request(device_id: u64, port: u16) -> Dictionary {
    let mut message = request("Connect");
    message.insert("DeviceID".into(), Value::from(device_id));
    message.insert("PortNumber".into(), Value::from(u64::from(port.to_be())));
    message
}

pub fn device_id(devices: &Value, udid: &str) -> Option<u64> {
    let list = devices.as_dictionary()?.get("DeviceList")?.as_array()?;

    let matching = || {
        list.iter()
            .filter_map(Value::as_dictionary)
            .filter(|device| {
                device
                    .get("Properties")
                    .and_then(Value::as_dictionary)
                    .and_then(|properties| properties.get("SerialNumber"))
                    .and_then(Value::as_string)
                    .is_some_and(|serial| serial.eq_ignore_ascii_case(udid))
            })
    };

    let usb = |device: &&Dictionary| {
        device
            .get("Properties")
            .and_then(Value::as_dictionary)
            .and_then(|properties| properties.get("ConnectionType"))
            .and_then(Value::as_string)
            == Some("USB")
    };

    matching()
        .find(usb)
        .or_else(|| matching().next())
        .and_then(|device| device.get("DeviceID")?.as_unsigned_integer())
}

pub fn result_number(reply: &Value) -> Option<u64> {
    reply.as_dictionary()?.get("Number")?.as_unsigned_integer()
}

fn exchange(stream: &mut UnixStream, tag: u32, message: &Dictionary) -> Result<Value, String> {
    stream
        .write_all(&encode(tag, message)?)
        .map_err(|error| format!("{SOCKET}: {error}"))?;
    let mut header = [0_u8; HEADER_LENGTH];
    stream
        .read_exact(&mut header)
        .map_err(|error| format!("{SOCKET}: {error}"))?;
    let length = u32::from_le_bytes([header[0], header[1], header[2], header[3]]) as usize;
    let mut payload = vec![0_u8; length.saturating_sub(HEADER_LENGTH)];
    stream
        .read_exact(&mut payload)
        .map_err(|error| format!("{SOCKET}: {error}"))?;
    Value::from_reader(std::io::Cursor::new(payload)).map_err(|error| error.to_string())
}

fn find_device(udid: &str) -> Result<u64, String> {
    let mut stream = UnixStream::connect(SOCKET).map_err(|error| format!("{SOCKET}: {error}"))?;
    let devices = exchange(&mut stream, 1, &request("ListDevices"))?;
    device_id(&devices, udid).ok_or_else(|| format!("no device {udid} is connected to usbmuxd"))
}

fn open(device: u64, port: u16) -> Result<UnixStream, String> {
    let mut stream = UnixStream::connect(SOCKET).map_err(|error| format!("{SOCKET}: {error}"))?;
    let reply = exchange(&mut stream, 2, &connect_request(device, port))?;

    match result_number(&reply) {
        Some(0) => Ok(stream),
        number => Err(format!("usbmuxd refused port {port}: {number:?}")),
    }
}

fn pipe(mut from: impl Read, mut to: impl Write) {
    let _ = std::io::copy(&mut from, &mut to);
}

fn bridge(client: TcpStream, device: UnixStream) -> Result<(), String> {
    let client_reader = client.try_clone().map_err(|error| error.to_string())?;
    let device_reader = device.try_clone().map_err(|error| error.to_string())?;
    let upstream = thread::spawn(move || pipe(client_reader, device));
    pipe(device_reader, client);
    let _ = upstream.join();
    Ok(())
}

pub fn forward(udid: &str, port: &str) -> Result<Forward, String> {
    let number: u16 = port.parse().map_err(|_| format!("bad port {port}"))?;
    forward_to(udid, number, number)
}

pub fn forward_to(udid: &str, local: u16, remote: u16) -> Result<Forward, String> {
    let device = find_device(udid)?;
    let listener = TcpListener::bind(("127.0.0.1", local))
        .map_err(|error| format!("127.0.0.1:{local}: {error}"))?;
    let handle = thread::spawn(move || {
        for client in listener.incoming().filter_map(Result::ok) {
            thread::spawn(move || {
                if let Ok(stream) = open(device, remote) {
                    let _ = bridge(client, stream);
                }
            });
        }
    });
    Ok(Forward { _listener: handle })
}
