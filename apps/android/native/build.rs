use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

const VENDOR: &str = "../../../vendor";
const VERSION_FILE: &str = "../../../version.txt";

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
        .args(["-c", "-fPIC", "-w", "-fvisibility=hidden"])
        .args(["-ffunction-sections", "-fdata-sections"])
        .arg(astral_native_cache::opt_flag())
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

const PLUTO_FLAGS: [&str; 3] = ["-std=c++20", "-DLUA_USE_POSIX", "-DLUA_USE_LONGJMP"];

fn pluto_sources() -> Vec<PathBuf> {
    let root = Path::new(VENDOR).join("..");
    let list = root.join("crates/lua/src/pluto/sources.txt");
    println!("cargo:rerun-if-changed={}", list.display());

    std::fs::read_to_string(&list)
        .expect("pluto sources.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| root.join(line))
        .collect()
}

fn cached_pluto(compiler: &str, output: &Path, archive: &Path) {
    let sources = pluto_sources();
    let headers = astral_native_cache::headers_under(&Path::new(VENDOR).join("pluto/src"));
    let mut flags: Vec<String> = PLUTO_FLAGS.iter().map(|flag| (*flag).to_owned()).collect();
    flags.push(astral_native_cache::opt_flag().to_owned());

    for source in &sources {
        println!("cargo:rerun-if-changed={}", source.display());
    }

    let inputs = astral_native_cache::Inputs {
        name: "pluto",
        compiler,
        flags: &flags,
        sources: &sources,
        headers: &headers,
    };
    astral_native_cache::archive(&inputs, archive, |archive| {
        archive_objects(archive, &compile_pluto(compiler, output));
    });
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

fn archive_objects(archive: &Path, objects: &[PathBuf]) {
    let kind = match env::var("CARGO_CFG_TARGET_VENDOR").as_deref() {
        Ok("apple") => ar_archive_writer::ArchiveKind::Darwin,
        _ => ar_archive_writer::ArchiveKind::Gnu,
    };
    let members: Vec<ar_archive_writer::NewArchiveMember<'_>> = objects
        .iter()
        .map(|object| {
            ar_archive_writer::NewArchiveMember::new(
                std::fs::read(object)
                    .unwrap_or_else(|error| panic!("{}: {error}", object.display())),
                &ar_archive_writer::DEFAULT_OBJECT_READER,
                object
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            )
        })
        .collect();
    let mut output = std::io::Cursor::new(Vec::new());
    ar_archive_writer::write_archive_to_stream(&mut output, &members, kind, false, None)
        .unwrap_or_else(|error| panic!("could not archive {}: {error}", archive.display()));
    std::fs::write(archive, output.into_inner())
        .unwrap_or_else(|error| panic!("{}: {error}", archive.display()));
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
    let cxx = tool_variable("CXX").unwrap_or_else(|| {
        tool_variable("CC").map_or_else(|| "c++".to_owned(), |compiler| format!("{compiler}++"))
    });
    let links_pluto = env::var_os("CARGO_FEATURE_RUST_VM").is_none();

    if links_pluto {
        cached_pluto(&cxx, &output, &output.join("libastral_vendor.a"));
        println!("cargo:rustc-link-search=native={}", output.display());
        println!("cargo:rustc-link-lib=static=astral_vendor");
    }

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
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

        if links_pluto {
            println!("cargo:rustc-link-lib=static=c++_static");
            println!("cargo:rustc-link-lib=static=c++abi");
        }

        println!("cargo:rustc-link-arg=-Wl,-z,max-page-size=16384");
        link_compactly();
    }

    println!("cargo:rerun-if-changed={VERSION_FILE}");
    let version = std::fs::read_to_string(VERSION_FILE).expect("version.txt");
    println!(
        "cargo:rustc-env=ASTRAL_VERSION={}",
        tool("ASTRAL_VERSION", version.trim())
    );
    println!(
        "cargo:rustc-env=ASTRAL_COMMIT={}",
        tool("ASTRAL_COMMIT", "unknown")
    );
}

fn link_compactly() {
    println!("cargo:rustc-link-arg=-Wl,--pack-dyn-relocs=android+relr");
    println!("cargo:rustc-link-arg=-Wl,--use-android-relr-tags");
    println!("cargo:rustc-link-arg=-Wl,--icf=safe");
}
