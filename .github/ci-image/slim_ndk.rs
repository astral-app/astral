use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const NDK_DIRECTORIES: [&str; 6] = [
    "simpleperf",
    "shader-tools",
    "prebuilt",
    "python-packages",
    "sources/third_party",
    "ndk-gdb",
];

const NDK_FILES: [&str; 1] = ["ndk-lldb"];

const TOOLCHAIN_DIRECTORIES: [&str; 3] = ["musl", "python3", "lib/x86_64-w64-windows-gnu"];

const TOOLCHAIN_LIB_PREFIXES: [&str; 3] = ["liblldb.", "libclang.", "python3"];

const UNUSED_TOOLS: [&str; 9] = [
    "clang-check",
    "clang-tidy",
    "clangd",
    "clang-scan-deps",
    "clang-format",
    "dsymutil",
    "llvm-dwp",
    "llvm-cfi-verify",
    "sancov",
];

const UNUSED_ABIS: [&str; 3] = [
    "riscv64-linux-android",
    "i686-linux-android",
    "arm-linux-androideabi",
];

const UNUSED_RUNTIME_ARCHES: [&str; 3] = ["arm", "i386", "riscv64"];

const UNUSED_RUNTIME_MARKERS: [&str; 3] = ["-arm-", "-i686-", "-riscv64-"];

fn remove(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn entries(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();

    for entry in fs::read_dir(directory)? {
        paths.push(entry?.path());
    }

    Ok(paths)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn remove_matching(directory: &Path, matches: impl Fn(&str) -> bool) -> io::Result<()> {
    for path in entries(directory)? {
        if matches(&file_name(&path)) {
            remove(&path)?;
        }
    }

    Ok(())
}

fn slim_toolchain(toolchain: &Path) -> io::Result<()> {
    for directory in TOOLCHAIN_DIRECTORIES {
        remove(&toolchain.join(directory))?;
    }

    remove_matching(&toolchain.join("lib"), |name| {
        TOOLCHAIN_LIB_PREFIXES
            .iter()
            .any(|prefix| name.starts_with(prefix))
    })?;

    let bin = toolchain.join("bin");

    for tool in UNUSED_TOOLS {
        remove(&bin.join(tool))?;
    }

    remove_matching(&bin, |name| name.starts_with("lldb"))?;

    for abi in UNUSED_ABIS {
        remove(&toolchain.join("sysroot/usr/lib").join(abi))?;
        remove(&toolchain.join("sysroot/usr/include").join(abi))?;
    }

    for version in entries(&toolchain.join("lib/clang"))? {
        let runtime = version.join("lib/linux");

        if !runtime.is_dir() {
            continue;
        }

        for arch in UNUSED_RUNTIME_ARCHES {
            remove(&runtime.join(arch))?;
        }

        remove_matching(&runtime, |name| {
            UNUSED_RUNTIME_MARKERS
                .iter()
                .any(|marker| name.contains(marker))
        })?;
    }

    Ok(())
}

fn slim(ndk: &Path) -> io::Result<()> {
    for directory in NDK_DIRECTORIES.iter().chain(NDK_FILES.iter()) {
        remove(&ndk.join(directory))?;
    }

    for toolchain in entries(&ndk.join("toolchains/llvm/prebuilt"))? {
        slim_toolchain(&toolchain)?;
    }

    Ok(())
}

fn main() {
    let Some(ndk) = std::env::args_os().nth(1) else {
        eprintln!("usage: slim-ndk <ndk directory>");
        std::process::exit(2);
    };

    if let Err(error) = slim(Path::new(&ndk)) {
        eprintln!(
            "Failed to slim the NDK at {}: {error}",
            Path::new(&ndk).display()
        );
        std::process::exit(1);
    }
}
