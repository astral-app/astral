use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TOKEN_BYTES: usize = 16;
const MAX_HEAD: usize = 16 << 10;
const HEAD_END: &[u8] = b"\r\n\r\n";
const CLIENT_TIMEOUT: Duration = Duration::from_secs(10);
const NOT_FOUND: &str = "404 Not Found";
const FOUND: &str = "200 OK";
const BINARY_TYPE: &str = "application/octet-stream";
const PROFILE_TYPE: &str = "application/x-apple-aspen-config";
const PROFILE_EXTENSION: &str = "mobileconfig";

pub struct Offer {
    listener: TcpListener,
    file: PathBuf,
    route: String,
}

pub fn random() -> std::io::Result<[u8; TOKEN_BYTES]> {
    let mut bytes = [0u8; TOKEN_BYTES];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;

    Ok(bytes)
}

fn token() -> std::io::Result<String> {
    Ok(crate::support::crypto::hex(&random()?))
}

fn content_type(file: &Path) -> &'static str {
    if file
        .extension()
        .is_some_and(|extension| extension == PROFILE_EXTENSION)
    {
        PROFILE_TYPE
    } else {
        BINARY_TYPE
    }
}

fn head(status: &str, kind: &str, length: u64) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
    )
}

fn read_head(client: &mut TcpStream) -> std::io::Result<String> {
    let mut received = Vec::new();
    let mut chunk = [0u8; 1024];

    while !received
        .windows(HEAD_END.len())
        .any(|window| window == HEAD_END)
    {
        let read = client.read(&mut chunk)?;

        if read == 0 || received.len() + read > MAX_HEAD {
            return Err(ErrorKind::InvalidData.into());
        }

        received.extend_from_slice(&chunk[..read]);
    }

    Ok(String::from_utf8_lossy(&received).into_owned())
}

impl Offer {
    pub fn new(file: &Path) -> std::io::Result<Self> {
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or(ErrorKind::InvalidInput)?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;

        Ok(Self {
            listener,
            route: format!("/{}/{name}", token()?),
            file: file.to_owned(),
        })
    }

    pub fn address(&self) -> std::io::Result<String> {
        let port = self.listener.local_addr()?.port();

        Ok(format!(
            "http://{}:{port}{}",
            Ipv4Addr::LOCALHOST,
            self.route
        ))
    }

    fn answer(&self, client: &mut TcpStream) -> std::io::Result<bool> {
        client.set_nonblocking(false)?;
        client.set_read_timeout(Some(CLIENT_TIMEOUT))?;
        client.set_write_timeout(Some(CLIENT_TIMEOUT))?;
        let request = read_head(client)?;
        let mut words = request.split_ascii_whitespace();
        let (method, path) = (words.next(), words.next());

        if path != Some(self.route.as_str()) || !matches!(method, Some("GET" | "HEAD")) {
            client.write_all(head(NOT_FOUND, BINARY_TYPE, 0).as_bytes())?;

            return Ok(false);
        }

        let mut file = File::open(&self.file)?;
        client
            .write_all(head(FOUND, content_type(&self.file), file.metadata()?.len()).as_bytes())?;

        if method == Some("HEAD") {
            return Ok(false);
        }

        std::io::copy(&mut file, client)?;
        client.flush()?;

        Ok(true)
    }

    fn wait_for_client(&self, patience: Duration) -> bool {
        let mut listener = libc::pollfd {
            fd: self.listener.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let milliseconds = i32::try_from(patience.as_millis()).unwrap_or(i32::MAX);

        milliseconds > 0 && unsafe { libc::poll(&raw mut listener, 1, milliseconds) } != 0
    }

    pub fn wait_for_pickup(self, patience: Duration) -> bool {
        let deadline = Instant::now() + patience;

        while self.wait_for_client(deadline.saturating_duration_since(Instant::now())) {
            match self.listener.accept() {
                Ok((mut client, _)) => {
                    if self.answer(&mut client).unwrap_or(false) {
                        return true;
                    }
                }
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
                Err(_) => return false,
            }
        }

        false
    }
}
