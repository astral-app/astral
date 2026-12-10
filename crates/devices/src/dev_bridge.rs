use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

use serde_json::{Value, json};

use crate::dev::DevClient;

pub const BRIDGE_PORT: &str = "9325";
const MAXIMUM_BODY: usize = 8 * 1024 * 1024;
const PLAYGROUND_ORIGIN: &str = "https://astral.llc";

pub struct Request {
    pub method: String,
    pub path: String,
    pub origin: String,
    pub body: Vec<u8>,
}

pub fn allowed_origin(origin: &str) -> bool {
    origin == PLAYGROUND_ORIGIN
        || ["http://localhost:", "http://127.0.0.1:"]
            .iter()
            .any(|prefix| {
                origin.strip_prefix(prefix).is_some_and(|port| {
                    !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit())
                })
            })
}

fn read_request(stream: &TcpStream) -> Result<Request, String> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|error| error.to_string())?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let path = parts.next().unwrap_or_default().to_owned();
    let mut origin = String::new();
    let mut length = 0;

    loop {
        let mut header = String::new();
        reader
            .read_line(&mut header)
            .map_err(|error| error.to_string())?;
        let header = header.trim_end();

        if header.is_empty() {
            break;
        }

        let Some((name, value)) = header.split_once(':') else {
            continue;
        };

        match name.trim().to_ascii_lowercase().as_str() {
            "origin" => origin = value.trim().to_owned(),
            "content-length" => length = value.trim().parse().unwrap_or(0),
            _ => {}
        }
    }

    if length > MAXIMUM_BODY {
        return Err(format!("a push is at most {MAXIMUM_BODY} bytes"));
    }

    let mut body = vec![0; length];
    reader
        .read_exact(&mut body)
        .map_err(|error| error.to_string())?;
    Ok(Request {
        method,
        path,
        origin,
        body,
    })
}

fn respond(mut stream: &TcpStream, status: &str, origin: &str, body: &str) {
    let cors = if allowed_origin(origin) {
        format!(
            "Access-Control-Allow-Origin: {origin}\r\nAccess-Control-Allow-Methods: GET, POST\r\nAccess-Control-Allow-Headers: Content-Type\r\nAccess-Control-Allow-Private-Network: true\r\nVary: Origin\r\n"
        )
    } else {
        String::new()
    };

    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\n{cors}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

fn push(client: &DevClient, body: &[u8]) -> Result<String, String> {
    let parsed: Value = serde_json::from_slice(body).map_err(|error| error.to_string())?;

    let text = |key: &str| {
        parsed
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("the push has no {key}"))
    };

    client.json(
        "PUT",
        "/plugin",
        &json!({"manifest": text("manifest")?, "main": text("main")?, "modules": {}, "assets": {}}),
    )
}

pub fn handle(client: &DevClient, request: &Request) -> (&'static str, String) {
    if !allowed_origin(&request.origin) {
        return (
            "403 Forbidden",
            json!({"error": "only the astral playground may push through this bridge"}).to_string(),
        );
    }

    match (request.method.as_str(), request.path.as_str()) {
        ("OPTIONS", _) => ("204 No Content", String::new()),
        ("GET", "/status") => match client.request("GET", "/status", None) {
            Ok(reply) => ("200 OK", reply),
            Err(error) => ("502 Bad Gateway", json!({"error": error}).to_string()),
        },
        ("POST", "/push") => match push(client, &request.body) {
            Ok(reply) => ("200 OK", reply),
            Err(error) => ("502 Bad Gateway", json!({"error": error}).to_string()),
        },
        _ => (
            "404 Not Found",
            json!({"error": "unknown route"}).to_string(),
        ),
    }
}

pub fn serve(client: &DevClient) -> Result<(), String> {
    let address = format!("127.0.0.1:{BRIDGE_PORT}");
    let listener = TcpListener::bind(&address).map_err(|error| format!("{address}: {error}"))?;
    println!("the playground can push to this device through http://{address}; stop with Ctrl-C");

    for stream in listener.incoming().flatten() {
        match read_request(&stream) {
            Ok(request) => {
                let (status, body) = handle(client, &request);

                if request.path == "/push" && status == "200 OK" {
                    println!("pushed a plugin from {}", request.origin);
                }

                respond(&stream, status, &request.origin, &body);
            }
            Err(error) => respond(
                &stream,
                "400 Bad Request",
                "",
                &json!({"error": error}).to_string(),
            ),
        }
    }

    Ok(())
}
