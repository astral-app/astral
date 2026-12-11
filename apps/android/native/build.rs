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

const LSPLANT_JNI: &str = "lsplant/lsplant/src/main/jni";
const LSPLANT_TEST: &str = "lsplant/test/src/main/jni";
const XDL: &str = "lsplant/test/src/main/jni/external/xDL/xdl/src/main/cpp";
const DEX_BUILDER: &str = "lsplant/lsplant/src/main/jni/external/dex_builder";
const DOBBY: &str = "dobby";
const SHADOWHOOK: &str = "shadowhook/shadowhook/src/main/cpp";
const SHADOWHOOK_DIRECTORIES: [&str; 3] = [".", "arch/arm64", "common"];
const SHADOWHOOK_EXCLUDED: [&str; 1] = ["sh_jni.c"];

const SHADOWHOOK_INCLUDES: [&str; 6] = [
    ".",
    "include",
    "arch/arm64",
    "common",
    "third_party/bsd",
    "third_party/lss",
];

const DOBBY_SOURCES: [&str; 54] = [
    "source/core/arch/CpuFeature.cc",
    "source/core/arch/CpuRegister.cc",
    "source/core/assembler/assembler.cc",
    "source/core/assembler/assembler-arm.cc",
    "source/core/assembler/assembler-arm64.cc",
    "source/core/assembler/assembler-ia32.cc",
    "source/core/assembler/assembler-x64.cc",
    "source/core/codegen/codegen-arm.cc",
    "source/core/codegen/codegen-arm64.cc",
    "source/core/codegen/codegen-ia32.cc",
    "source/core/codegen/codegen-x64.cc",
    "source/MemoryAllocator/CodeBuffer/CodeBufferBase.cc",
    "source/MemoryAllocator/AssemblyCodeBuilder.cc",
    "source/MemoryAllocator/MemoryAllocator.cc",
    "source/InstructionRelocation/arm/InstructionRelocationARM.cc",
    "source/InstructionRelocation/arm64/InstructionRelocationARM64.cc",
    "source/InstructionRelocation/x86/InstructionRelocationX86.cc",
    "source/InstructionRelocation/x86/InstructionRelocationX86Shared.cc",
    "source/InstructionRelocation/x64/InstructionRelocationX64.cc",
    "source/InstructionRelocation/x86/x86_insn_decode/x86_insn_decode.c",
    "source/InterceptRouting/InterceptRouting.cpp",
    "source/TrampolineBridge/Trampoline/arm/trampoline_arm.cc",
    "source/TrampolineBridge/Trampoline/arm64/trampoline_arm64.cc",
    "source/TrampolineBridge/Trampoline/x86/trampoline_x86.cc",
    "source/TrampolineBridge/Trampoline/x64/trampoline_x64.cc",
    "source/TrampolineBridge/ClosureTrampolineBridge/common_bridge_handler.cc",
    "source/TrampolineBridge/ClosureTrampolineBridge/arm/helper_arm.cc",
    "source/TrampolineBridge/ClosureTrampolineBridge/arm/closure_bridge_arm.cc",
    "source/TrampolineBridge/ClosureTrampolineBridge/arm/ClosureTrampolineARM.cc",
    "source/TrampolineBridge/ClosureTrampolineBridge/arm64/helper_arm64.cc",
    "source/TrampolineBridge/ClosureTrampolineBridge/arm64/closure_bridge_arm64.cc",
    "source/TrampolineBridge/ClosureTrampolineBridge/arm64/ClosureTrampolineARM64.cc",
    "source/TrampolineBridge/ClosureTrampolineBridge/x86/helper_x86.cc",
    "source/TrampolineBridge/ClosureTrampolineBridge/x86/closure_bridge_x86.cc",
    "source/TrampolineBridge/ClosureTrampolineBridge/x86/ClosureTrampolineX86.cc",
    "source/TrampolineBridge/ClosureTrampolineBridge/x64/helper_x64.cc",
    "source/TrampolineBridge/ClosureTrampolineBridge/x64/closure_bridge_x64.cc",
    "source/TrampolineBridge/ClosureTrampolineBridge/x64/ClosureTrampolineX64.cc",
    "source/InterceptRouting/Routing/InstructionInstrument/InstructionInstrument.cc",
    "source/InterceptRouting/Routing/InstructionInstrument/RoutingImpl.cc",
    "source/InterceptRouting/Routing/InstructionInstrument/instrument_routing_handler.cc",
    "source/InterceptRouting/Routing/FunctionInlineHook/FunctionInlineHook.cc",
    "source/InterceptRouting/Routing/FunctionInlineHook/RoutingImpl.cc",
    "source/InterceptRouting/RoutingPlugin/RoutingPlugin.cc",
    "source/dobby.cpp",
    "source/Interceptor.cpp",
    "source/InterceptEntry.cpp",
    "source/Backend/UserMode/PlatformUtil/Linux/ProcessRuntimeUtility.cc",
    "source/Backend/UserMode/UnifiedInterface/platform-posix.cc",
    "source/Backend/UserMode/ExecMemory/code-patch-tool-posix.cc",
    "source/Backend/UserMode/ExecMemory/clear-cache-tool-all.c",
    "source/InterceptRouting/RoutingPlugin/NearBranchTrampoline/near_trampoline_arm64.cc",
    "source/InterceptRouting/RoutingPlugin/NearBranchTrampoline/NearBranchTrampoline.cc",
    "source/MemoryAllocator/NearMemoryAllocator.cc",
];

const DOBBY_PLUGIN_SOURCES: [&str; 2] = [
    "external/logging/logging.cc",
    "builtin-plugin/SymbolResolver/elf/dobby_symbol_resolver.cc",
];

const DOBBY_INCLUDES: [&str; 8] = [
    ".",
    "include",
    "source",
    "source/dobby",
    "external",
    "external/logging",
    "builtin-plugin",
    "builtin-plugin/SymbolResolver",
];

const DOBBY_FLAGS: [&str; 8] = [
    "-fno-rtti",
    "-fno-exceptions",
    "-fno-stack-protector",
    "-fomit-frame-pointer",
    "-fvisibility=hidden",
    "-fvisibility-inlines-hidden",
    "-DDOBBY_LOGGING_DISABLE",
    "-D__DOBBY_BUILD_VERSION__=\"Dobby\"",
];

const DEX_BUILDER_SOURCES: [&str; 10] = [
    "dex_builder.cc",
    "dex_helper.cc",
    "slicer/reader.cc",
    "slicer/writer.cc",
    "slicer/dex_ir.cc",
    "slicer/common.cc",
    "slicer/dex_format.cc",
    "slicer/dex_utf8.cc",
    "slicer/dex_bytecode.cc",
    "slicer/sha1.cpp",
];

const XDL_SOURCES: [&str; 4] = ["xdl_iterate.c", "xdl_linker.c", "xdl_lzma.c", "xdl_util.c"];

struct HookToolchain {
    llvm: PathBuf,
    triple: String,
    sysroot: PathBuf,
}

impl HookToolchain {
    fn build(&self, cpp: bool) -> cc::Build {
        let mut build = cc::Build::new();
        let compiler = if cpp { "clang++" } else { "clang" };
        build
            .compiler(self.llvm.join(compiler))
            .archiver(self.llvm.join("llvm-ar"))
            .ranlib(self.llvm.join("llvm-ranlib"))
            .cpp(cpp)
            .cpp_link_stdlib(None)
            .opt_level(3)
            .pic(true)
            .warnings(false)
            .define("NDEBUG", None)
            .flag(format!("--target={}", self.triple))
            .flag(format!("--sysroot={}", self.sysroot.display()));
        build
    }
}

type NamedFiles = Vec<(String, PathBuf)>;

struct ModuleUnit {
    source: PathBuf,
    name: String,
    imports: Vec<String>,
}

fn module_line<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let line = line.trim();
    let line = line.strip_prefix("export ").unwrap_or(line).trim_start();
    line.strip_prefix(keyword)?
        .strip_prefix(' ')?
        .strip_suffix(';')
        .map(str::trim)
}

fn module_unit(source: &Path) -> Option<ModuleUnit> {
    let text = std::fs::read_to_string(source).ok()?;
    let name = text
        .lines()
        .find_map(|line| module_line(line, "module"))?
        .to_owned();
    let primary = name.split(':').next().unwrap_or(&name).to_owned();
    let imports = text
        .lines()
        .filter_map(|line| module_line(line, "import"))
        .map(|import| {
            if import.starts_with(':') {
                format!("{primary}{import}")
            } else {
                import.to_owned()
            }
        })
        .collect();
    Some(ModuleUnit {
        source: source.to_path_buf(),
        name,
        imports,
    })
}

fn ordered(mut pending: Vec<ModuleUnit>) -> Vec<ModuleUnit> {
    let mut done: Vec<ModuleUnit> = Vec::new();

    while !pending.is_empty() {
        let ready = pending
            .iter()
            .position(|unit| {
                unit.imports
                    .iter()
                    .all(|import| done.iter().any(|built| &built.name == import))
            })
            .unwrap_or_else(|| {
                panic!("C++ modules import each other in a cycle or import an unknown module")
            });
        done.push(pending.remove(ready));
    }

    done
}

fn module_files(prebuilt: &[(String, PathBuf)]) -> Vec<String> {
    prebuilt
        .iter()
        .map(|(name, pcm)| format!("-fmodule-file={name}={}", pcm.display()))
        .collect()
}

fn run_compiler(build: &cc::Build, arguments: &[String], what: &Path) {
    let mut command = build.get_compiler().to_command();
    let status = command
        .args(arguments)
        .status()
        .unwrap_or_else(|error| panic!("{}: {error}", what.display()));
    assert!(status.success(), "could not compile {}", what.display());
}

fn compile_modules(
    build: &cc::Build,
    units: Vec<ModuleUnit>,
    output: &Path,
) -> (NamedFiles, NamedFiles) {
    let mut prebuilt: NamedFiles = Vec::new();
    let mut objects = Vec::new();

    for unit in ordered(units) {
        println!("cargo:rerun-if-changed={}", unit.source.display());
        let file = unit.name.replace(':', "-");
        let pcm = output.join(format!("{file}.pcm"));
        let object = output.join(format!("{file}.o"));
        let mut precompile = module_files(&prebuilt);
        precompile.extend([
            "-x".into(),
            "c++-module".into(),
            "--precompile".into(),
            unit.source.display().to_string(),
            "-o".into(),
            pcm.display().to_string(),
        ]);
        run_compiler(build, &precompile, &unit.source);
        let mut lower = module_files(&prebuilt);
        lower.extend([
            "-c".into(),
            pcm.display().to_string(),
            "-o".into(),
            object.display().to_string(),
        ]);
        run_compiler(build, &lower, &unit.source);
        prebuilt.push((unit.name.clone(), pcm));
        objects.push((unit.name, object));
    }

    (prebuilt, objects)
}

fn module_sources(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];

    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory)
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();

            if path.is_dir() && !path.ends_with("external") {
                pending.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "ixx" || extension == "cxx")
            {
                found.push(path);
            }
        }
    }

    found.sort();
    found
}

fn build_hook(compiler: &str, output: &Path) {
    let vendor = Path::new(VENDOR);
    let NdkLibc { sysroot, api } = ndk_libc(compiler);
    let llvm = hook_llvm(&sysroot.with_file_name("bin"));
    let arch = env::var("CARGO_CFG_TARGET_ARCH").expect("CARGO_CFG_TARGET_ARCH");

    let toolchain = HookToolchain {
        llvm,
        triple: format!("{arch}-linux-android{api}"),
        sysroot,
    };

    let lsplant = vendor.join(LSPLANT_JNI);
    let dex_builder = vendor.join(DEX_BUILDER);
    let phmap = dex_builder.join("external/parallel_hashmap");
    let modules_output = output.join("modules");
    std::fs::create_dir_all(&modules_output).expect("module output directory");

    let mut modern = toolchain.build(true);
    modern
        .std("c++23")
        .include(lsplant.join("include"))
        .include(&lsplant)
        .include(dex_builder.join("include"))
        .include(&dex_builder)
        .include(&phmap);
    let mut units: Vec<ModuleUnit> = module_sources(&lsplant)
        .iter()
        .filter_map(|source| module_unit(source))
        .collect();
    units.extend(
        ["include/dex_builder.ixx", "include/dex_helper.ixx"]
            .iter()
            .filter_map(|source| module_unit(&dex_builder.join(source))),
    );
    let (prebuilt, objects) = compile_modules(&modern, units, &modules_output);

    for flag in module_files(&prebuilt) {
        modern.flag(flag);
    }

    let dex_modules = ["dex_builder", "dex_helper"];

    let mut hook = modern.clone();
    hook.flag("-fvisibility=hidden")
        .file("hook/lsplant-adapter.cpp");
    println!("cargo:rerun-if-changed=hook/lsplant-adapter.cpp");
    hook.compile("astral_hook");

    let mut xdl = toolchain.build(false);
    xdl.flag("-fvisibility=hidden")
        .include(vendor.join(LSPLANT_TEST))
        .include(vendor.join(XDL).join("include"))
        .file(vendor.join(LSPLANT_TEST).join("xdl.c"))
        .files(
            XDL_SOURCES
                .iter()
                .map(|source| vendor.join(XDL).join(source)),
        );
    xdl.compile("astral_xdl");

    let mut lsplant_library = modern.clone();
    lsplant_library.file(lsplant.join("lsplant.cc"));

    for (_, object) in objects
        .iter()
        .filter(|(name, _)| !dex_modules.contains(&name.as_str()))
    {
        lsplant_library.object(object);
    }

    lsplant_library.compile("lsplant_static");

    let mut dex = modern;
    dex.files(
        DEX_BUILDER_SOURCES
            .iter()
            .map(|source| dex_builder.join(source)),
    );

    for (_, object) in objects
        .iter()
        .filter(|(name, _)| dex_modules.contains(&name.as_str()))
    {
        dex.object(object);
    }

    dex.compile("dex_builder_static");

    if arch == "aarch64" {
        build_shadowhook(&toolchain, vendor);
    } else {
        build_dobby(&toolchain, vendor);
    }

    println!("cargo:rustc-link-lib=z");
    println!("cargo:rustc-link-lib=dl");
}

fn shadowhook_sources(root: &Path) -> Vec<PathBuf> {
    let mut sources: Vec<PathBuf> = SHADOWHOOK_DIRECTORIES
        .iter()
        .flat_map(|directory| {
            std::fs::read_dir(root.join(directory))
                .into_iter()
                .flatten()
                .flatten()
        })
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "c" || extension == "S")
        })
        .filter(|path| {
            !path
                .file_name()
                .is_some_and(|name| SHADOWHOOK_EXCLUDED.iter().any(|excluded| name == *excluded))
        })
        .collect();
    sources.sort();
    sources
}

fn build_shadowhook(toolchain: &HookToolchain, vendor: &Path) {
    let root = vendor.join(SHADOWHOOK);
    let mut shadowhook = toolchain.build(false);
    shadowhook
        .std("c11")
        .flag("-fvisibility=hidden")
        .flag("-Os")
        .include(vendor.join(XDL).join("include"))
        .includes(SHADOWHOOK_INCLUDES.iter().map(|include| root.join(include)))
        .files(shadowhook_sources(&root));
    shadowhook.compile("shadowhook");
}

fn build_dobby(toolchain: &HookToolchain, vendor: &Path) {
    let dobby = vendor.join(DOBBY);
    let dobby_sources: Vec<PathBuf> = DOBBY_SOURCES
        .iter()
        .chain(DOBBY_PLUGIN_SOURCES.iter())
        .map(|source| dobby.join(source))
        .collect();
    let (c_sources, cpp_sources): (Vec<PathBuf>, Vec<PathBuf>) = dobby_sources
        .into_iter()
        .partition(|source| source.extension().is_some_and(|extension| extension == "c"));
    let mut dobby_cpp = toolchain.build(true);
    dobby_cpp.std("c++11").files(cpp_sources);
    let mut dobby_c = toolchain.build(false);
    dobby_c.std("c11").files(c_sources);

    for build in [&mut dobby_cpp, &mut dobby_c] {
        build.includes(DOBBY_INCLUDES.iter().map(|include| dobby.join(include)));

        for flag in DOBBY_FLAGS {
            build.flag(flag);
        }
    }

    dobby_cpp.compile("dobby");
    dobby_c.compile("dobby_c");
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
                std::fs::read(object).unwrap_or_else(|error| panic!("{}: {error}", object.display())),
                &ar_archive_writer::DEFAULT_OBJECT_READER,
                object.file_name().unwrap_or_default().to_string_lossy().into_owned(),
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
    let objects = compile_pluto(&cxx, &output);
    let archive = output.join("libastral_vendor.a");
    archive_objects(&archive, &objects);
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
