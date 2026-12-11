use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    link_lua_for_host();
}

const PLUTO_FLAGS: [&str; 6] = [
    "-std=c++20",
    "-O1",
    "-w",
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

fn start_pluto(source: &Path, object: &Path, include: &Path) -> std::process::Child {
    println!("cargo:rerun-if-changed={}", source.display());

    Command::new("c++")
        .args(PLUTO_FLAGS)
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
                object.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            )
        })
        .collect();
    let mut output = std::io::Cursor::new(Vec::new());
    ar_archive_writer::write_archive_to_stream(&mut output, &members, kind, false, None)
        .unwrap_or_else(|error| panic!("could not archive {}: {error}", archive.display()));
    fs::write(archive, output.into_inner())
        .unwrap_or_else(|error| panic!("{}: {error}", archive.display()));
}

fn link_lua_for_host() {
    if env::var("TARGET").ok() != env::var("HOST").ok() {
        return;
    }

    let root = PathBuf::from("../..");
    let include = root.join("vendor/pluto/src");
    let directory = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let sources = pluto_sources(&root);
    let objects: Vec<PathBuf> = sources
        .iter()
        .enumerate()
        .map(|(index, _)| directory.join(format!("pluto-{index}.o")))
        .collect();
    let compiles: Vec<_> = sources
        .iter()
        .zip(&objects)
        .map(|(source, object)| (source, start_pluto(source, object, &include)))
        .collect();

    for (source, mut compile) in compiles {
        let status = compile.wait().expect("c++ for Pluto");
        assert!(status.success(), "could not compile {}", source.display());
    }

    let archive = directory.join("liblua_host.a");
    archive_objects(&archive, &objects);
    println!("cargo:rustc-link-search=native={}", directory.display());
    println!("cargo:rustc-link-lib=static=lua_host");

    let runtime = if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        "c++"
    } else {
        "stdc++"
    };

    println!("cargo:rustc-link-lib={runtime}");
}
