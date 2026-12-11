use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use russh::ChannelMsg;
use russh::client;
use russh::keys::PublicKeyOrCertificate;
use serde_json::Value;
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Runtime;

use astral_tools_build::flags::{Flags, environment};

const USER: &str = "mobile";
const PASSWORD: &str = "alpine";

pub fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

pub fn address(name: &str) -> Result<(String, String), String> {
    let configured = environment("VPHONE_SSH");

    if !configured.is_empty() {
        let (host, port) = configured.rsplit_once(':').unwrap_or((&configured, "22"));
        return Ok((host.to_owned(), port.to_owned()));
    }

    let raw = Command::new("vphone-cli")
        .args(["vm", "leases", "--json"])
        .output()
        .map_err(|error| format!("vphone-cli vm leases: {error}"))?;
    let leases: Vec<Value> =
        serde_json::from_slice(&raw.stdout).map_err(|error| error.to_string())?;
    leases
        .iter()
        .find(|lease| {
            lease.get("machine").and_then(Value::as_str) == Some(name)
                && lease
                    .get("address")
                    .and_then(Value::as_str)
                    .is_some_and(|address| !address.is_empty())
        })
        .and_then(|lease| lease.get("address").and_then(Value::as_str))
        .map(|address| (address.to_owned(), "22".to_owned()))
        .ok_or_else(|| {
            format!("{name} has no DHCP lease yet; is it booted? (or set VPHONE_SSH=host:port)")
        })
}

struct AcceptHostKey;

impl client::Handler for AcceptHostKey {
    type Error = russh::Error;

    async fn check_server_key(&mut self, _: &PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

type Session = client::Handle<AcceptHostKey>;

const CONNECT_ATTEMPTS: usize = 10;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_DELAY: Duration = Duration::from_secs(2);

fn runtime() -> Result<Runtime, String> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .map_err(|error| error.to_string())
}

async fn connect_once(host: &str, port: u16) -> Result<Session, String> {
    let config = Arc::new(client::Config::default());
    let connecting = client::connect(config, (host, port), AcceptHostKey);
    let mut session = tokio::time::timeout(CONNECT_TIMEOUT, connecting)
        .await
        .map_err(|_| format!("{host}:{port}: timed out"))?
        .map_err(|error| format!("{host}:{port}: {error}"))?;
    let authenticated = session
        .authenticate_password(USER, PASSWORD)
        .await
        .map_err(|error| error.to_string())?;

    if authenticated.success() {
        Ok(session)
    } else {
        Err(format!("{USER}@{host}: password refused"))
    }
}

async fn connect(name: &str) -> Result<Session, String> {
    let (host, port) = address(name)?;
    let port: u16 = port.parse().map_err(|_| format!("bad SSH port {port}"))?;
    let mut last = String::new();

    for attempt in 0..CONNECT_ATTEMPTS {
        match connect_once(&host, port).await {
            Ok(session) => return Ok(session),
            Err(error) => last = error,
        }

        if attempt + 1 < CONNECT_ATTEMPTS {
            tokio::time::sleep(RETRY_DELAY).await;
        }
    }

    Err(format!(
        "ssh {USER}@{name}: {last} (is owngoal-bootstrap-vphone installed?)"
    ))
}

pub struct Output {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub status: Option<u32>,
}

async fn execute(session: &Session, command: &str, input: Option<&[u8]>) -> Result<Output, String> {
    let mut channel = session
        .channel_open_session()
        .await
        .map_err(|error| error.to_string())?;
    channel
        .exec(true, command)
        .await
        .map_err(|error| error.to_string())?;

    if let Some(bytes) = input {
        channel
            .data(bytes)
            .await
            .map_err(|error| error.to_string())?;
    }

    channel.eof().await.map_err(|error| error.to_string())?;

    let mut output = Output {
        stdout: Vec::new(),
        stderr: Vec::new(),
        status: None,
    };

    while let Some(message) = channel.wait().await {
        match message {
            ChannelMsg::Data { data } => output.stdout.extend_from_slice(&data),
            ChannelMsg::ExtendedData { data, .. } => output.stderr.extend_from_slice(&data),
            ChannelMsg::ExitStatus { exit_status } => output.status = Some(exit_status),
            _ => {}
        }
    }

    Ok(output)
}

fn exec(name: &str, command: &str, input: Option<&[u8]>) -> Result<Output, String> {
    runtime()?.block_on(async {
        let session = connect(name).await?;
        execute(&session, command, input).await
    })
}

pub fn run(name: &str, command: &str, root: bool) -> Result<String, String> {
    let command = if root {
        format!(
            "echo {PASSWORD} | sudo -S -p '' sh -c {}",
            shell_quote(command)
        )
    } else {
        command.to_owned()
    };

    let result = exec(name, &command, None)?;
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );

    match result.status {
        Some(0) => Ok(output),
        status => Err(format!("exit status {status:?}: {}", output.trim())),
    }
}

pub fn copy(name: &str, local: &std::path::Path, remote: &str) -> Result<(), String> {
    let bytes = std::fs::read(local).map_err(|error| format!("{}: {error}", local.display()))?;
    let result = exec(
        name,
        &format!("cat > {}", shell_quote(remote)),
        Some(&bytes),
    )?;

    match result.status {
        Some(0) => Ok(()),
        status => Err(format!(
            "copy {} to {remote}: exit status {status:?}: {}",
            local.display(),
            String::from_utf8_lossy(&result.stderr).trim()
        )),
    }
}

pub fn install_as_root(
    name: &str,
    local: &std::path::Path,
    staged: &str,
    target: &str,
) -> Result<(), String> {
    let bytes = std::fs::read(local).map_err(|error| format!("{}: {error}", local.display()))?;
    let (staged, target) = (shell_quote(staged), shell_quote(target));
    let install = shell_quote(&format!(
        "rm -f {target} && cp {staged} {target} && chmod 755 {target}; status=$?; rm -f {staged}; exit $status"
    ));
    let result = exec(
        name,
        &format!("cat > {staged} && echo {PASSWORD} | sudo -S -p '' sh -c {install}"),
        Some(&bytes),
    )?;

    match result.status {
        Some(0) => Ok(()),
        status => Err(format!(
            "install {} at {target}: exit status {status:?}: {}",
            local.display(),
            String::from_utf8_lossy(&result.stderr).trim()
        )),
    }
}

pub struct Forward {
    _runtime: Runtime,
}

async fn tunnel(session: Arc<Session>, mut client: TcpStream, port: u16) {
    let origin = client.peer_addr().map_or(0, |address| address.port());

    let Ok(channel) = session
        .channel_open_direct_tcpip("127.0.0.1", u32::from(port), "127.0.0.1", u32::from(origin))
        .await
    else {
        return;
    };

    let mut stream = channel.into_stream();
    let _ = tokio::io::copy_bidirectional(&mut client, &mut stream).await;
}

pub fn forward(name: &str, port: &str) -> Result<Forward, String> {
    let number: u16 = port.parse().map_err(|_| format!("bad port {port}"))?;
    let runtime = runtime()?;
    let (session, listener) = runtime.block_on(async {
        let session = connect(name).await?;
        let listener = TcpListener::bind(("127.0.0.1", number))
            .await
            .map_err(|error| format!("127.0.0.1:{number}: {error}"))?;
        Ok::<_, String>((Arc::new(session), listener))
    })?;
    runtime.spawn(async move {
        while let Ok((client, _)) = listener.accept().await {
            tokio::spawn(tunnel(Arc::clone(&session), client, number));
        }
    });
    Ok(Forward { _runtime: runtime })
}

pub fn command(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("vphone ssh")
        .string("name", "vphone")
        .boolean("root")
        .parse(arguments)?;

    if flags.rest.is_empty() {
        return Err("usage: astral vphone ssh [--root] [--name vphone] <command>".into());
    }

    let result = run(
        &flags.get("name"),
        &flags.rest.join(" "),
        flags.flag("root"),
    );

    match &result {
        Ok(output) => print!("{output}"),
        Err(error) => print!("{error}"),
    }

    result.map(|_| ())
}
