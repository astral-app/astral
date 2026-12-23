use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    export_pluto_version();

    if env::var_os("CARGO_FEATURE_RUST_VM").is_none() {
        link_lua_for_host();
    }
}

fn export_pluto_version() {
    let header = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pluto/src/lua.h");
    println!("cargo:rerun-if-changed={}", header.display());
    let text = fs::read_to_string(&header).expect("pluto lua.h");
    let version = text
        .lines()
        .find_map(|line| line.strip_prefix("#define PLUTO_VERSION "))
        .map(|value| value.trim().trim_matches('"'))
        .expect("PLUTO_VERSION in lua.h");
    println!("cargo:rustc-env=ASTRAL_PLUTO_VERSION={version}");
}

const PLUTO_FLAGS: [&str; 6] = [
    "-std=c++20",
    "-w",
    "-DPLUTO_SAFE_DEBUG_LIB",
    "-DLUA_USE_POSIX",
    "-DLUA_USE_LONGJMP",
    "-fPIC",
];

fn pluto_sources(root: &Path) -> Vec<PathBuf> {
    let list = root.join("crates/lua/src/pluto/sources.txt");
    println!("cargo:rerun-if-changed={}", list.display());

    fs::read_to_string(&list)
        .expect("pluto sources.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| root.join(line))
        .collect()
}

fn start_pluto(
    compiler: &str,
    source: &Path,
    object: &Path,
    include: &Path,
) -> std::process::Child {
    Command::new(compiler)
        .args(PLUTO_FLAGS)
        .arg(astral_native_cache::opt_flag())
        .arg("-I")
        .arg(include)
        .arg("-c")
        .arg(source)
        .arg("-o")
        .arg(object)
        .spawn()
        .expect("c++ for Pluto")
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
                fs::read(object).unwrap_or_else(|error| panic!("{}: {error}", object.display())),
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
    fs::write(archive, output.into_inner())
        .unwrap_or_else(|error| panic!("{}: {error}", archive.display()));
}

fn compile_pluto(
    compiler: &str,
    sources: &[PathBuf],
    include: &Path,
    directory: &Path,
    archive: &Path,
) {
    let objects: Vec<PathBuf> = (0..sources.len())
        .map(|index| directory.join(format!("pluto-{index}.o")))
        .collect();
    let compiles: Vec<_> = sources
        .iter()
        .zip(&objects)
        .map(|(source, object)| (source, start_pluto(compiler, source, object, include)))
        .collect();

    for (source, mut compile) in compiles {
        let status = compile.wait().expect("c++ for Pluto");
        assert!(status.success(), "could not compile {}", source.display());
    }

    archive_objects(archive, &objects);
}

fn cross_compiler() -> Option<String> {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return None;
    }

    let target = env::var("TARGET").ok()?.replace('-', "_");
    println!("cargo:rerun-if-env-changed=CXX_{target}");

    env::var(format!("CXX_{target}"))
        .ok()
        .filter(|compiler| !compiler.is_empty())
}

fn pluto_compiler() -> Option<String> {
    if env::var("TARGET").ok() == env::var("HOST").ok() {
        return Some("c++".to_owned());
    }

    cross_compiler()
}

fn link_lua_for_host() {
    let Some(compiler) = pluto_compiler() else {
        return;
    };

    let root = PathBuf::from("../..");
    let include = root.join("vendor/pluto/src");
    let directory = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let sources = pluto_sources(&root);
    let archive = directory.join("liblua_host.a");
    let mut flags: Vec<String> = PLUTO_FLAGS.iter().map(|flag| (*flag).to_owned()).collect();
    flags.push(astral_native_cache::opt_flag().to_owned());
    let headers = astral_native_cache::headers_under(&include);

    for source in &sources {
        println!("cargo:rerun-if-changed={}", source.display());
    }

    let inputs = astral_native_cache::Inputs {
        name: "pluto-host",
        compiler: &compiler,
        flags: &flags,
        sources: &sources,
        headers: &headers,
    };
    astral_native_cache::archive(&inputs, &archive, |archive| {
        compile_pluto(&compiler, &sources, &include, &directory, archive);
    });
    println!("cargo:rustc-link-search=native={}", directory.display());
    println!("cargo:rustc-link-lib=static=lua_host");

    let runtime = if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        "c++"
    } else {
        "stdc++"
    };

    println!("cargo:rustc-link-lib={runtime}");
}
