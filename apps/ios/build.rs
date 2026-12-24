use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const MINIMUM_IOS: &str = "16.0";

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

fn swift_compiler() -> Option<(String, Vec<String>, String)> {
    println!("cargo:rerun-if-env-changed=IOS_SWIFTC");

    if let Ok(program) = env::var("IOS_SWIFTC")
        && !program.is_empty()
    {
        let sdk = env::var("SDKROOT").ok()?;

        return Some((program, vec!["-sdk".into(), sdk.clone()], sdk));
    }

    let developer = developer_directory();
    let sdk = iphone_sdk(&developer);
    let swiftc = toolchain_tool(&developer, "swiftc");

    (sdk.exists() && swiftc.exists()).then(|| {
        let sdk = text(&sdk);

        (text(&swiftc), vec!["-sdk".into(), sdk.clone()], sdk)
    })
}

const BRIDGE: &str = "src/host/requests/ai/linked.rs";
const BRIDGE_CRATE: &str = "astral_ios";

fn swift_bridge_sources(output: &Path) -> std::io::Result<(PathBuf, [PathBuf; 2])> {
    println!("cargo:rerun-if-changed={BRIDGE}");
    let generated = output.join("swift-bridge");
    swift_bridge_build::parse_bridges([BRIDGE]).write_all_concatenated(&generated, BRIDGE_CRATE);
    let header = output.join("swift-bridge.h");
    fs::write(
        &header,
        format!("#include \"SwiftBridgeCore.h\"\n#include \"{BRIDGE_CRATE}/{BRIDGE_CRATE}.h\"\n"),
    )?;
    let crate_swift = generated
        .join(BRIDGE_CRATE)
        .join(format!("{BRIDGE_CRATE}.swift"));

    Ok((
        header,
        [generated.join("SwiftBridgeCore.swift"), crate_swift],
    ))
}

fn compile_swift(output: &Path) -> bool {
    let source = PathBuf::from("swift/ai.swift");
    println!("cargo:rerun-if-changed={}", source.display());

    let Some((program, arguments, sdk)) = swift_compiler() else {
        return false;
    };

    let Ok((header, bridge_sources)) = swift_bridge_sources(output) else {
        println!(
            "cargo:warning=swift-bridge bindings could not be written; astral.ai reports unsupported"
        );
        return false;
    };

    let archive = output.join("libastral_swift.a");
    let built = Command::new(program)
        .args(arguments)
        .args([
            "-parse-as-library",
            "-emit-library",
            "-static",
            "-module-name",
            "AstralSwift",
            "-O",
            "-runtime-compatibility-version",
            "none",
            "-target",
        ])
        .arg(format!("arm64-apple-ios{MINIMUM_IOS}"))
        .args([
            "-Xfrontend",
            "-disable-autolink-framework",
            "-Xfrontend",
            "FoundationModels",
        ])
        .arg("-import-objc-header")
        .arg(&header)
        .arg("-I")
        .arg(output.join("swift-bridge"))
        .arg("-o")
        .arg(&archive)
        .args(&bridge_sources)
        .arg(&source)
        .status()
        .is_ok_and(|status| status.success());

    if !built {
        println!("cargo:warning=no Swift compiler for iOS; astral.ai reports unsupported");
        return false;
    }

    println!("cargo:rustc-link-search=native={}", text(output));
    println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
    println!("cargo:rustc-cdylib-link-arg=-Wl,-rpath,/usr/lib/swift");
    println!("cargo:rustc-link-lib=static=astral_swift");
    println!("cargo:rustc-cdylib-link-arg=-Wl,-weak_framework,FoundationModels");
    println!("cargo:rustc-cfg=astral_swift");

    true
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
    compile_swift(&output);
}
