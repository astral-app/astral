use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

const VENDOR: &str = "../../../vendor";

fn target_variable(name: &str) -> Option<String> {
    let target = env::var("TARGET").ok()?;
    env::var(format!("{name}_{}", target.replace('-', "_"))).ok()
}

fn tool_variable(name: &str) -> Option<String> {
    target_variable(name).or_else(|| env::var(name).ok())
}

fn tool(name: &str, fallback: &str) -> String {
    tool_variable(name).unwrap_or_else(|| fallback.to_owned())
}

fn start_compile(
    compiler: &str,
    source: &Path,
    object: &Path,
    flags: &[&str],
) -> std::process::Child {
    println!("cargo:rerun-if-changed={}", source.display());
    Command::new(compiler)
        .args(["-c", "-O2", "-fPIC", "-w", "-fvisibility=hidden"])
        .args(flags)
        .arg(source)
        .arg("-o")
        .arg(object)
        .spawn()
        .unwrap_or_else(|error| panic!("{compiler} for {}: {error}", source.display()))
}

fn finish_compile(source: &Path, mut compile: std::process::Child) {
    let status = compile
        .wait()
        .unwrap_or_else(|error| panic!("compiling {}: {error}", source.display()));
    assert!(status.success(), "could not compile {}", source.display());
}

const PLUTO_FLAGS: [&str; 3] = ["-std=c++17", "-DLUA_USE_POSIX", "-DLUA_USE_LONGJMP"];

fn pluto_sources() -> Vec<PathBuf> {
    let root = Path::new(VENDOR).join("..");
    let list = root.join("packages/core/lua/pluto/sources.txt");
    println!("cargo:rerun-if-changed={}", list.display());
    std::fs::read_to_string(&list)
        .expect("pluto sources.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| root.join(line))
        .collect()
}

fn compile_pluto(compiler: &str, output: &Path) -> Vec<PathBuf> {
    let include = Path::new(VENDOR).join("pluto/src");
    let include_flag = format!("-I{}", include.display());
    let sources = pluto_sources();
    let objects: Vec<PathBuf> = (0..sources.len())
        .map(|index| output.join(format!("pluto-{index}.o")))
        .collect();
    let mut flags = PLUTO_FLAGS.to_vec();
    flags.push(&include_flag);
    let compiles: Vec<_> = sources
        .iter()
        .zip(&objects)
        .map(|(source, object)| (source, start_compile(compiler, source, object, &flags)))
        .collect();
    for (source, compile) in compiles {
        finish_compile(source, compile);
    }
    objects
}

const HOOK_LLVM_CANDIDATES: [&str; 6] = [
    "/usr/lib/llvm-22/bin",
    "/usr/lib/llvm-21/bin",
    "/opt/homebrew/opt/llvm@22/bin",
    "/opt/homebrew/opt/llvm@21/bin",
    "/opt/homebrew/opt/llvm/bin",
    "/usr/local/opt/llvm/bin",
];
const HOOK_MIN_CLANG: u32 = 21;
const HOOK_LIBRARIES: [(&str, &str); 4] = [
    ("", "astral_hook"),
    ("lsplant", "lsplant_static"),
    ("lsplant/external/dex_builder", "dex_builder_static"),
    ("dobby", "dobby"),
];

fn clang_major(directory: &Path) -> Option<u32> {
    let output = Command::new(directory.join("clang"))
        .arg("--version")
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let version = text.split("clang version ").nth(1)?;
    version.split('.').next()?.trim().parse().ok()
}

fn hook_llvm(ndk_toolchain: &Path) -> PathBuf {
    println!("cargo:rerun-if-env-changed=ASTRAL_HOOK_LLVM");
    env::var("ASTRAL_HOOK_LLVM")
        .ok()
        .map(PathBuf::from)
        .into_iter()
        .chain(std::iter::once(ndk_toolchain.to_path_buf()))
        .chain(HOOK_LLVM_CANDIDATES.iter().map(PathBuf::from))
        .find(|directory| clang_major(directory).is_some_and(|major| major >= HOOK_MIN_CLANG))
        .unwrap_or_else(|| {
            panic!("astral's hook library needs clang {HOOK_MIN_CLANG} or newer; set ASTRAL_HOOK_LLVM to its bin directory")
        })
}

struct NdkLibc {
    sysroot: PathBuf,
    api: String,
}

fn ndk_libc(compiler: &str) -> NdkLibc {
    let output = Command::new(compiler)
        .arg("-print-file-name=libc.so")
        .output()
        .unwrap_or_else(|error| panic!("{compiler}: {error}"));
    let libc = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    let api_directory = libc.parent().expect("libc's API directory");
    let api = api_directory
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("28")
        .to_owned();
    let sysroot = api_directory
        .ancestors()
        .find(|ancestor| ancestor.file_name().is_some_and(|name| name == "sysroot"))
        .unwrap_or_else(|| panic!("{} is not inside an NDK sysroot", libc.display()))
        .to_path_buf();
    NdkLibc { sysroot, api }
}

fn run(command: &mut Command, what: &str) {
    let status = command
        .status()
        .unwrap_or_else(|error| panic!("{what}: {error}"));
    assert!(status.success(), "{what} failed");
}

fn build_hook(compiler: &str, output: &Path) {
    let source = Path::new("hook");
    for file in ["CMakeLists.txt", "hook.cpp"] {
        println!("cargo:rerun-if-changed={}", source.join(file).display());
    }
    let NdkLibc { sysroot, api } = ndk_libc(compiler);
    let llvm = hook_llvm(&sysroot.with_file_name("bin"));
    let arch = env::var("CARGO_CFG_TARGET_ARCH").expect("CARGO_CFG_TARGET_ARCH");
    let triple = format!("{arch}-linux-android{api}");
    let build = output.join("hook");
    let path = |name: &str| llvm.join(name).display().to_string();
    run(
        Command::new("cmake")
            .arg("-S")
            .arg(source)
            .arg("-B")
            .arg(&build)
            .args(["-G", "Ninja", "-Wno-dev", "-DCMAKE_BUILD_TYPE=Release"])
            .arg("-DCMAKE_TRY_COMPILE_TARGET_TYPE=STATIC_LIBRARY")
            .arg("-DCMAKE_SYSTEM_NAME=Linux")
            .arg("-DANDROID=ON")
            .arg(format!("-DCMAKE_SYSTEM_PROCESSOR={arch}"))
            .arg(format!("-DCMAKE_C_COMPILER={}", path("clang")))
            .arg(format!("-DCMAKE_CXX_COMPILER={}", path("clang++")))
            .arg(format!("-DCMAKE_AR={}", path("llvm-ar")))
            .arg(format!("-DCMAKE_RANLIB={}", path("llvm-ranlib")))
            .arg(format!("-DCMAKE_C_COMPILER_TARGET={triple}"))
            .arg(format!("-DCMAKE_CXX_COMPILER_TARGET={triple}"))
            .arg(format!("-DCMAKE_ASM_COMPILER_TARGET={triple}"))
            .arg(format!("-DCMAKE_SYSROOT={}", sysroot.display())),
        "configure astral's hook library",
    );
    run(
        Command::new("cmake")
            .arg("--build")
            .arg(&build)
            .args(["--target", "astral_hook"]),
        "build astral's hook library",
    );
    for (directory, library) in HOOK_LIBRARIES {
        println!(
            "cargo:rustc-link-search=native={}",
            build.join(directory).display()
        );
        println!("cargo:rustc-link-lib=static={library}");
    }
    println!("cargo:rustc-link-lib=z");
    println!("cargo:rustc-link-lib=dl");
}

fn main() {
    println!("cargo:rerun-if-env-changed=CC");
    println!("cargo:rerun-if-env-changed=CXX");
    println!("cargo:rerun-if-env-changed=AR");
    if let Ok(target) = env::var("TARGET") {
        let suffix = target.replace('-', "_");
        for name in ["CC", "CXX", "AR"] {
            println!("cargo:rerun-if-env-changed={name}_{suffix}");
        }
    }
    println!("cargo:rerun-if-env-changed=ASTRAL_VERSION");
    println!("cargo:rerun-if-env-changed=ASTRAL_COMMIT");
    let output = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let compiler = tool("CC", "cc");
    let archiver = tool("AR", "ar");
    let cxx = tool_variable("CXX").unwrap_or_else(|| {
        tool_variable("CC").map_or_else(|| "c++".to_owned(), |compiler| format!("{compiler}++"))
    });
    let objects = compile_pluto(&cxx, &output);
    let archive = output.join("libastral_vendor.a");
    let _ = std::fs::remove_file(&archive);
    let status = Command::new(&archiver)
        .arg("rcs")
        .arg(&archive)
        .args(&objects)
        .status()
        .unwrap_or_else(|error| panic!("{archiver}: {error}"));
    assert!(status.success(), "could not archive Pluto");
    println!("cargo:rustc-link-search=native={}", output.display());
    println!("cargo:rustc-link-lib=static=astral_vendor");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        build_hook(&compiler, &output);
        let builtins = Command::new(&compiler)
            .arg("--print-libgcc-file-name")
            .output()
            .expect("locate compiler runtime");
        assert!(
            builtins.status.success(),
            "could not locate compiler runtime"
        );
        let builtins = String::from_utf8(builtins.stdout).expect("compiler runtime path");
        println!("cargo:rustc-link-arg={}", builtins.trim());
        println!("cargo:rustc-link-lib=log");
        println!("cargo:rustc-link-lib=static=c++_static");
        println!("cargo:rustc-link-lib=static=c++abi");
        println!("cargo:rustc-link-arg=-Wl,-z,max-page-size=16384");
    }
    println!(
        "cargo:rustc-env=ASTRAL_VERSION={}",
        tool("ASTRAL_VERSION", env!("CARGO_PKG_VERSION"))
    );
    println!(
        "cargo:rustc-env=ASTRAL_COMMIT={}",
        tool("ASTRAL_COMMIT", "unknown")
    );
}
