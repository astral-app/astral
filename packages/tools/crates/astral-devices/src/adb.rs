use std::fs::File;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::{Path, PathBuf};

use adb_client::ADBDeviceExt;
use adb_client::server::ADBServer;
use adb_client::server_device::ADBServerDevice;

use astral_tools_support::flags::environment;
use astral_tools_support::repo;

const SERVER_PORT: u16 = 5037;
const STAGING: &str = "/data/local/tmp";

pub struct Device {
    inner: ADBServerDevice,
    serial: String,
}

pub fn binary() -> String {
    let candidate = crate::avd::sdk().join("platform-tools/adb");

    if candidate.exists() {
        repo::text(&candidate)
    } else {
        "adb".into()
    }
}

fn server() -> ADBServer {
    ADBServer::new_from_path(
        SocketAddrV4::new(Ipv4Addr::LOCALHOST, SERVER_PORT),
        Some(binary()),
    )
}

pub fn quote(argument: &str) -> String {
    format!("'{}'", argument.replace('\'', r"'\''"))
}

pub fn open(serial: &str) -> Result<Device, String> {
    let serial = if serial.is_empty() {
        environment("ANDROID_SERIAL")
    } else {
        serial.to_owned()
    };

    let mut server = server();

    let found = if serial.is_empty() {
        server.get_device()
    } else {
        server.get_device_by_name(&serial)
    };

    let inner =
        found.map_err(|error| format!("Failed to reach the Android device {serial}: {error}"))?;

    Ok(Device { inner, serial })
}

impl Device {
    pub fn shell_bytes(&self, command: &str) -> Result<Vec<u8>, String> {
        let mut output = Vec::new();
        let mut errors = Vec::new();
        let status = self
            .inner
            .shell_command(command, Some(&mut output), Some(&mut errors))
            .map_err(|error| format!("Failed to run {command}: {error}"))?;

        match status {
            Some(code) if code != 0 => Err(format!(
                "{command} exited with {code}: {}",
                String::from_utf8_lossy(&errors).trim()
            )),
            _ => Ok(output),
        }
    }

    pub fn shell(&self, command: &str) -> Result<String, String> {
        self.shell_bytes(command)
            .map(|output| String::from_utf8_lossy(&output).into_owned())
    }

    pub fn root_shell(&self, command: &str) -> Result<String, String> {
        self.shell(&format!("su 0 sh -c {}", quote(command)))
    }

    pub fn property(&self, name: &str) -> String {
        self.shell(&format!("getprop {name}"))
            .map(|value| value.trim().to_owned())
            .unwrap_or_default()
    }

    pub fn restart_as_root(&self) -> Result<(), String> {
        self.inner
            .root()
            .map_err(|error| format!("Failed to restart adbd as root on {}: {error}", self.serial))
    }

    pub fn install(&self, apk: &Path) -> Result<(), String> {
        self.inner
            .install(apk, None)
            .map_err(|error| format!("Failed to install {}: {error}", apk.display()))
    }

    pub fn uninstall(&self, package: &str) -> Result<(), String> {
        self.inner
            .uninstall(package, None)
            .map_err(|error| format!("Failed to uninstall {package}: {error}"))
    }

    pub fn push(&self, local: &Path, remote: &str) -> Result<(), String> {
        let mut file = File::open(local)
            .map_err(|error| format!("Failed to open {}: {error}", local.display()))?;

        self.inner
            .push(&mut file, remote)
            .map_err(|error| format!("Failed to push {}: {error}", local.display()))
    }

    pub fn install_multiple(&self, apks: &[PathBuf], options: &str) -> Result<(), String> {
        let staged: Vec<String> = (0..apks.len())
            .map(|index| format!("{STAGING}/astral-split-{index}.apk"))
            .collect();

        for (apk, remote) in apks.iter().zip(&staged) {
            self.push(apk, remote)?;
        }

        let installed = self.commit_session(apks, &staged, options);
        let _ = self.shell(&format!("rm -f {}", staged.join(" ")));

        installed
    }

    fn commit_session(
        &self,
        apks: &[PathBuf],
        staged: &[String],
        options: &str,
    ) -> Result<(), String> {
        let created = self.shell(&format!("pm install-create {options}"))?;
        let session = created
            .split(['[', ']'])
            .nth(1)
            .filter(|id| id.bytes().all(|byte| byte.is_ascii_digit()))
            .ok_or_else(|| format!("Failed to create an install session: {}", created.trim()))?
            .to_owned();

        for (index, (apk, remote)) in apks.iter().zip(staged).enumerate() {
            let size = std::fs::metadata(apk)
                .map_err(|error| format!("Failed to read {}: {error}", apk.display()))?
                .len();
            self.shell(&format!(
                "pm install-write -S {size} {session} {index} {remote}"
            ))?;
        }

        let committed = self.shell(&format!("pm install-commit {session}"))?;

        if committed.contains("Success") {
            Ok(())
        } else {
            Err(format!(
                "Failed to commit install session {session}: {}",
                committed.trim()
            ))
        }
    }

    pub fn forward(&self, port: &str) -> Result<(), String> {
        let address = format!("tcp:{port}");

        self.inner
            .forward(address.clone(), address)
            .map(|_| ())
            .map_err(|error| format!("Failed to forward port {port}: {error}"))
    }

    pub fn kill_emulator(&self) -> Result<(), String> {
        server()
            .get_emulator_device_by_name(&self.serial_name()?)
            .and_then(|mut emulator| emulator.send_raw_command("kill"))
            .map(|_| ())
            .map_err(|error| format!("Failed to stop the emulator {}: {error}", self.serial))
    }

    fn serial_name(&self) -> Result<String, String> {
        if !self.serial.is_empty() {
            return Ok(self.serial.clone());
        }

        server()
            .devices()
            .map_err(|error| format!("Failed to list Android devices: {error}"))?
            .into_iter()
            .map(|device| device.identifier)
            .find(|identifier| identifier.starts_with("emulator-"))
            .ok_or_else(|| "no emulator is connected".to_owned())
    }
}
