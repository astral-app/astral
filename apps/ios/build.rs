use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use astral_ios_swift::Compiler;

const MINIMUM_IOS: &str = "16.0";
const SWIFT_LIBRARY_VARIABLE: &str = "ASTRAL_SWIFT_LIBRARY";

const FRAMEWORKS: [&str; 22] = [
    "Foundation",
    "UIKit",
    "CoreGraphics",
    "CoreText",
    "CoreMedia",
    "PhotosUI",
    "Photos",
    "UserNotifications",
    "AVFoundation",
    "AVKit",
    "Security",
    "MetricKit",
    "UniformTypeIdentifiers",
    "ImageIO",
    "AuthenticationServices",
    "WebKit",
    "Network",
    "QuartzCore",
    "QuickLook",
    "AVFAudio",
    "Vision",
    "Speech",
];

const WEAK_FRAMEWORKS: [&str; 1] = ["SafariServices"];

struct Clang {
    program: String,
    arguments: Vec<String>,
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

fn root() -> PathBuf {
    PathBuf::from("../..")
}

fn clang() -> Clang {
    println!("cargo:rerun-if-env-changed=IOS_CLANG");
    println!("cargo:rerun-if-env-changed=SDKROOT");

    match env::var("IOS_CLANG") {
        Ok(program) if !program.is_empty() => {
            let sdk = PathBuf::from(
                env::var("SDKROOT").expect("SDKROOT names the iPhoneOS SDK when IOS_CLANG is set"),
            );

            Clang {
                program,
                arguments: vec![
                    "-target".into(),
                    format!("arm64-apple-ios{MINIMUM_IOS}"),
                    "-isysroot".into(),
                    text(&sdk),
                    "-iframework".into(),
                    text(&sdk.join("System/Library/SubFrameworks")),
                    "-DINFINITY=__builtin_inff()".into(),
                    "-DNAN=__builtin_nanf(\"0x7fc00000\")".into(),
                ],
            }
        }
        _ => {
            let developer = developer_directory();

            Clang {
                program: text(&toolchain_tool(&developer, "clang")),
                arguments: vec![
                    "-isysroot".into(),
                    text(&iphone_sdk(&developer)),
                    "-arch".into(),
                    "arm64".into(),
                    format!("-miphoneos-version-min={MINIMUM_IOS}"),
                ],
            }
        }
    }
}

const XCODE_SELECT_LINK: &str = "/var/db/xcode_select_link";
const DEFAULT_DEVELOPER: &str = "/Applications/Xcode.app/Contents/Developer";
const IPHONE_SDK: &str = "Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk";
const TOOLCHAIN_BIN: &str = "Toolchains/XcodeDefault.xctoolchain/usr/bin";

fn developer_directory() -> PathBuf {
    println!("cargo:rerun-if-env-changed=DEVELOPER_DIR");

    env::var_os("DEVELOPER_DIR")
        .map(PathBuf::from)
        .into_iter()
        .chain(fs::read_link(XCODE_SELECT_LINK).ok())
        .chain(std::iter::once(PathBuf::from(DEFAULT_DEVELOPER)))
        .find(|directory| directory.join(IPHONE_SDK).exists())
        .unwrap_or_else(|| PathBuf::from(DEFAULT_DEVELOPER))
}

fn iphone_sdk(developer: &Path) -> PathBuf {
    developer.join(IPHONE_SDK)
}

fn toolchain_tool(developer: &Path, name: &str) -> PathBuf {
    developer.join(TOOLCHAIN_BIN).join(name)
}

fn export_versions() {
    let version = fs::read_to_string(root().join("version.txt"))
        .expect("version.txt")
        .trim()
        .to_owned();
    println!(
        "cargo:rerun-if-changed={}",
        root().join("version.txt").display()
    );
    println!("cargo:rerun-if-env-changed=ASTRAL_COMMIT");
    println!("cargo:rerun-if-env-changed=ASTRAL_PACKAGE_VERSION");
    let commit = env::var("ASTRAL_COMMIT").unwrap_or_else(|_| "unknown".into());
    let package = env::var("ASTRAL_PACKAGE_VERSION").unwrap_or_else(|_| version.clone());
    println!("cargo:rustc-env=ASTRAL_VERSION={version}");
    println!("cargo:rustc-env=ASTRAL_COMMIT={commit}");
    println!("cargo:rustc-env=ASTRAL_PACKAGE_VERSION={package}");
}

fn compiler_runtime(clang: &Clang) -> Option<PathBuf> {
    let output = Command::new(&clang.program)
        .args(&clang.arguments)
        .arg("-print-libgcc-file-name")
        .output()
        .ok()?;
    let path = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());

    path.is_file().then_some(path)
}

fn link(runtime: Option<PathBuf>) {
    println!("cargo:rustc-cdylib-link-arg=-Wl,-install_name,@rpath/astral.dylib");

    for framework in FRAMEWORKS {
        println!("cargo:rustc-link-lib=framework={framework}");
    }

    for framework in WEAK_FRAMEWORKS {
        println!("cargo:rustc-cdylib-link-arg=-Wl,-weak_framework,{framework}");
    }

    println!("cargo:rustc-link-lib=objc");

    if let Some(runtime) = runtime {
        println!("cargo:rustc-cdylib-link-arg={}", text(&runtime));
    }
}

fn swift_compiler() -> Option<Compiler> {
    println!("cargo:rerun-if-env-changed=IOS_SWIFTC");

    if let Ok(program) = env::var("IOS_SWIFTC")
        && !program.is_empty()
    {
        return Some(Compiler {
            program: program.into(),
            sdk: env::var_os("SDKROOT")?.into(),
        });
    }

    let developer = developer_directory();

    let compiler = Compiler {
        program: toolchain_tool(&developer, "swiftc"),
        sdk: iphone_sdk(&developer),
    };

    (compiler.sdk.exists() && compiler.program.exists()).then_some(compiler)
}

fn compile_swift(output: &Path) -> Option<PathBuf> {
    for input in [astral_ios_swift::SOURCE, astral_ios_swift::BRIDGE] {
        println!("cargo:rerun-if-changed={}", text(&root().join(input)));
    }

    let built = swift_compiler()
        .ok_or_else(|| "no Swift compiler for iOS".to_owned())
        .and_then(|compiler| astral_ios_swift::build(&root(), output, &compiler));

    match built {
        Ok(archive) => Some(archive),
        Err(error) => {
            println!("cargo:warning={error}; astral.ai reports unsupported");
            None
        }
    }
}

fn prebuilt_swift() -> Option<PathBuf> {
    println!("cargo:rerun-if-env-changed={SWIFT_LIBRARY_VARIABLE}");
    let archive =
        PathBuf::from(env::var_os(SWIFT_LIBRARY_VARIABLE).filter(|path| !path.is_empty())?);
    println!("cargo:rerun-if-changed={}", text(&archive));
    assert!(
        archive.is_file(),
        "{SWIFT_LIBRARY_VARIABLE} names {}, which is missing",
        archive.display()
    );

    Some(archive)
}

fn swift_sdk() -> PathBuf {
    env::var_os("SDKROOT")
        .filter(|sdk| !sdk.is_empty())
        .map_or_else(|| iphone_sdk(&developer_directory()), PathBuf::from)
}

fn link_swift(archive: &Path) {
    let folder = archive.parent().expect("the library is in a folder");
    println!("cargo:rustc-link-search=native={}", text(folder));
    println!(
        "cargo:rustc-link-search=native={}/usr/lib/swift",
        text(&swift_sdk())
    );
    println!("cargo:rustc-cdylib-link-arg=-Wl,-rpath,/usr/lib/swift");
    println!("cargo:rustc-link-lib=static={}", astral_ios_swift::LIBRARY);
    println!("cargo:rustc-cdylib-link-arg=-Wl,-weak_framework,FoundationModels");
    println!("cargo:rustc-cfg=astral_swift");
}

fn embed_dependencies() {
    println!("cargo:rerun-if-env-changed=ASTRAL_DEPENDENCIES");
    println!("cargo::rustc-check-cfg=cfg(astral_dependencies)");

    if let Ok(list) = env::var("ASTRAL_DEPENDENCIES") {
        println!("cargo:rerun-if-changed={list}");
        println!("cargo:rustc-env=ASTRAL_DEPENDENCIES={list}");
        println!("cargo:rustc-cfg=astral_dependencies");
    }
}

fn main() {
    embed_dependencies();
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(linux_host)");
    println!("cargo::rustc-check-cfg=cfg(astral_swift)");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("ios") {
        return;
    }

    if env::var("HOST").is_ok_and(|host| host.contains("linux")) {
        println!("cargo:rustc-cfg=linux_host");
    }

    let output = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    export_versions();
    link(compiler_runtime(&clang()));

    if let Some(archive) = prebuilt_swift().or_else(|| compile_swift(&output)) {
        link_swift(&archive);
    }
}
