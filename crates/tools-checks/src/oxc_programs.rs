use std::path::PathBuf;

use astral_devices::android_module::tools_cache;

const RELEASES: &str = "https://github.com/oxc-project/oxc/releases/download";

/// A finished program from an oxc release. Both programs must come from the same oxc commit.
pub struct Program {
    pub name: &'static str,
    pub version: &'static str,
    digests: [(&'static str, &'static str); 4],
}

pub const OXLINT: Program = Program {
    name: "oxlint",
    version: "1.99.0",
    digests: [
        (
            "aarch64-apple-darwin",
            "5ea3bf0f98759de4304e4e2b755a8a9dc841124e96464681c21782625ddb3435",
        ),
        (
            "x86_64-apple-darwin",
            "302b0444e95fd0b615d0fb5281dc5558e0e6afc6d193602cf7423d24d560e002",
        ),
        (
            "aarch64-unknown-linux-musl",
            "4e7c9fbd66b627adab7bcf86919e09806b47edc269d6328d2cd79405689803bf",
        ),
        (
            "x86_64-unknown-linux-musl",
            "420cbad7bd54dd4842565ea9987ca87a8c990f5215d91cf69678d54aaafa730c",
        ),
    ],
};

pub const OXFMT: Program = Program {
    name: "oxfmt",
    version: "0.84.0",
    digests: [
        (
            "aarch64-apple-darwin",
            "d3d58f282033233f1cba71b52839098ce4ae27699fa62ab93e71c3f61538d01e",
        ),
        (
            "x86_64-apple-darwin",
            "fd97bbcffd70ed8da3d676f63949362d06889ea4f8d517b6c5f79680d8c462c2",
        ),
        (
            "aarch64-unknown-linux-musl",
            "c5c93ba3cd666f0aa9e24abba35a68bff5e6cfaf01d9860240349bc7e023fc49",
        ),
        (
            "x86_64-unknown-linux-musl",
            "e7a462798ec28311d65ee26774452d448da22b530d356532c68642314005689f",
        ),
    ],
};

fn host() -> String {
    let system = if cfg!(target_os = "macos") {
        "apple-darwin"
    } else {
        "unknown-linux-musl"
    };

    format!("{}-{system}", std::env::consts::ARCH)
}

impl Program {
    pub fn url(&self, host: &str) -> String {
        let Program { name, version, .. } = self;

        format!("{RELEASES}/{name}_v{version}/{name}-{host}.tar.gz")
    }

    pub fn digest(&self, host: &str) -> Option<&'static str> {
        self.digests
            .iter()
            .find(|(name, _)| *name == host)
            .map(|(_, digest)| *digest)
    }

    /// The program on this computer, downloaded the first time.
    pub fn path(&self) -> Result<PathBuf, String> {
        let host = host();
        let folder = tools_cache().join(format!("{}-{}", self.name, self.version));
        let program = folder.join(format!("{}-{host}", self.name));

        if program.is_file() {
            return Ok(program);
        }

        let digest = self
            .digest(&host)
            .ok_or_else(|| format!("{} has no finished program for {host}", self.name))?;
        let unpacked = tools_cache().join(format!("{}-{}", self.name, std::process::id()));
        crate::pinned_download::unpack(&self.url(&host), digest, &unpacked)?;

        if std::fs::rename(&unpacked, &folder).is_err() {
            let _ = std::fs::remove_dir_all(&unpacked);
        }

        if !program.is_file() {
            return Err(format!(
                "{} did not unpack to {}",
                self.name,
                program.display()
            ));
        }

        Ok(program)
    }
}
