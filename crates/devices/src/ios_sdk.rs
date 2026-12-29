use std::path::Path;

use sha2::{Digest, Sha256};

use astral_tools_build::files;
use astral_tools_build::flags::{Flags, environment};
use astral_tools_build::repo::{self, strings};

const TOOLCHAIN_RELEASE: &str = "main-update_3-eabca92";

const TOOLCHAIN_DIGESTS: [(&str, &str); 2] = [
    (
        "x86_64",
        "cc9fbc7f8a3f9336f926cd4fb7cc2233a17b2ba40504cc8c0ff3211bd9df27e3",
    ),
    (
        "aarch64",
        "bf81b94ba8d1f37673ad0a8630fbbd6be3816ef5fbd52cf33360995855aef063",
    ),
];

fn machine() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x86_64"
    }
}

fn digest_for(digests: &[(&str, &'static str)]) -> Result<&'static str, String> {
    digests
        .iter()
        .find(|(arch, _)| *arch == machine())
        .map(|(_, digest)| *digest)
        .ok_or_else(|| format!("no pinned download for {}", machine()))
}

fn download_verified(url: &str, digest: &str, destination: &Path) -> Result<(), String> {
    let reply = ureq::get(url)
        .call()
        .map_err(|error| format!("Failed to download {url}: {error}"))?;
    let mut file = std::fs::File::create(destination)
        .map_err(|error| format!("Failed to create {}: {error}", destination.display()))?;
    let mut hashing = HashingReader {
        inner: reply.into_body().into_reader(),
        hasher: Sha256::new(),
    };
    std::io::copy(&mut hashing, &mut file)
        .map_err(|error| format!("Failed to download {url}: {error}"))?;
    let sum: String = hashing
        .hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();

    if sum != digest {
        return Err(format!("{url} does not match its pinned SHA-256"));
    }

    Ok(())
}

struct HashingReader<R> {
    inner: R,
    hasher: Sha256,
}

impl<R: std::io::Read> std::io::Read for HashingReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let count = self.inner.read(buffer)?;
        self.hasher.update(&buffer[..count]);
        Ok(count)
    }
}

fn install_linux_toolchain(directory: &Path) -> Result<(), String> {
    let toolchain = directory.join("toolchain");
    let stamp = toolchain.join(".astral-release");
    let clang = toolchain.join("linux/iphone/bin/clang");

    if clang.exists()
        && std::fs::read_to_string(&stamp).is_ok_and(|text| text.trim() == TOOLCHAIN_RELEASE)
    {
        return Ok(());
    }

    let work = repo::scratch()?;
    let archive = work.0.join("iOSToolchain.tar.xz");
    let url = format!(
        "https://github.com/L1ghtmann/llvm-project/releases/download/{TOOLCHAIN_RELEASE}/iOSToolchain-{}.tar.xz",
        machine()
    );
    download_verified(&url, digest_for(&TOOLCHAIN_DIGESTS)?, &archive)?;
    let _ = std::fs::remove_dir_all(toolchain.join("linux"));
    std::fs::create_dir_all(&toolchain).map_err(|error| error.to_string())?;
    astral_tools_build::archives::unpack_tar_xz(&archive, &toolchain)?;

    if !clang.exists() {
        return Err(format!(
            "the iOS toolchain did not unpack to {}",
            clang.display()
        ));
    }

    std::fs::write(stamp, format!("{TOOLCHAIN_RELEASE}\n")).map_err(|error| error.to_string())
}

const IOS_SDK_REPOSITORY: &str = "https://github.com/xybp888/iOS-SDKs";
const IOS_SDK_COMMIT: &str = "4a48e5409f8ea6ac422c44d91b86fa0f8ae010ff";
const IOS_SDK: &str = "iPhoneOS27.1.sdk";

const STUB_ARCHITECTURE_REVISION: &str = "arm64-stubs";
const UNREADABLE_STUB_ARCHITECTURE: &str = "arm64e.x1-ios";
const LINKED_STUB_ARCHITECTURE: &str = "arm64-ios";

fn declare_arm64_stubs(directory: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?;

    for entry in entries.flatten() {
        let path = entry.path();
        let kind = entry.file_type().map_err(|error| error.to_string())?;

        if kind.is_dir() {
            declare_arm64_stubs(&path)?;
            continue;
        }

        if !kind.is_file() || path.extension().is_none_or(|extension| extension != "tbd") {
            continue;
        }

        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;

        if text.contains(UNREADABLE_STUB_ARCHITECTURE) {
            std::fs::write(
                &path,
                text.replace(UNREADABLE_STUB_ARCHITECTURE, LINKED_STUB_ARCHITECTURE),
            )
            .map_err(|error| format!("{}: {error}", path.display()))?;
        }
    }

    Ok(())
}

/// Beside the SDKs, so the fetched one moves into place on the same disk.
const CLONE: &str = ".fetched";

fn install_ios_sdk(directory: &Path) -> Result<(), String> {
    let sdks = directory.join("sdks");
    let revision = sdks.join(".revision");
    let pinned = format!("{IOS_SDK_COMMIT} {IOS_SDK} {STUB_ARCHITECTURE_REVISION}");

    if std::fs::read_to_string(&revision).is_ok_and(|text| text.trim() == pinned) {
        return Ok(());
    }

    let clone = sdks.join(CLONE);
    let _ = std::fs::remove_dir_all(&clone);
    std::fs::create_dir_all(&clone).map_err(|error| error.to_string())?;

    for step in [
        vec!["init", "--quiet"],
        vec!["remote", "add", "origin", IOS_SDK_REPOSITORY],
        vec![
            "sparse-checkout",
            "set",
            "--no-cone",
            &format!("/{IOS_SDK}/"),
        ],
        vec![
            "fetch",
            "--quiet",
            "--depth",
            "1",
            "--filter=blob:none",
            "origin",
            IOS_SDK_COMMIT,
        ],
        vec!["checkout", "--quiet", "FETCH_HEAD"],
    ] {
        repo::run(&clone, "git", &strings(&step))?;
    }

    for sdk in files::glob(&sdks.join("*.sdk")) {
        std::fs::remove_dir_all(&sdk).map_err(|error| error.to_string())?;
    }

    std::fs::rename(clone.join(IOS_SDK), sdks.join(IOS_SDK)).map_err(|error| error.to_string())?;
    std::fs::remove_dir_all(&clone).map_err(|error| error.to_string())?;
    declare_arm64_stubs(&sdks.join(IOS_SDK))?;

    std::fs::write(revision, format!("{pinned}\n")).map_err(|error| error.to_string())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("prepare-ios")
        .string("directory", &environment("IOS_TOOLCHAIN"))
        .parse(arguments)?;

    if cfg!(target_os = "macos") {
        println!("Xcode provides the iOS SDK and toolchain on macOS");
        return Ok(());
    }

    let directory = flags.get("directory");

    if directory.is_empty() {
        return Err(
            "set --directory or IOS_TOOLCHAIN to where the iOS SDK and toolchain go".into(),
        );
    }

    let directory = Path::new(&directory);
    std::fs::create_dir_all(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    install_linux_toolchain(directory)?;

    install_ios_sdk(directory)
}
