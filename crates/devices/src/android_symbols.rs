use std::path::PathBuf;

use object::Object;
use regex::{Captures, Regex};

use crate::android::NATIVE_LIBRARY;
use crate::symbols;
use astral_tools_build::flags::Flags;
use astral_tools_build::{hex, repo};

const DEVICE_TRIPLE: &str = "aarch64-linux-android";
const CRASHED_FRAME: &str = "#00 ";
const HEXADECIMAL: u32 = 16;

fn recorded_frame() -> Result<Regex, String> {
    Regex::new(
        r"(?m)^.*?(?:libastral\.so\+0x(?<offset>[0-9a-f]+)|\bpc (?<program>[0-9a-f]+)  \S*libastral\.so.*)$",
    )
    .map_err(|error| error.to_string())
}

fn reported_build(report: &str) -> Option<&str> {
    report
        .lines()
        .find_map(|line| line.trim().strip_prefix("astral build id: "))
}

fn code_address(frame: &Captures) -> Option<u64> {
    let parsed = |name| u64::from_str_radix(frame.name(name)?.as_str(), HEXADECIMAL).ok();

    parsed("program").or_else(|| {
        let address = parsed("offset")?;
        let crashed_here = frame[0].trim_start().starts_with(CRASHED_FRAME);

        Some(address.saturating_sub(u64::from(!crashed_here)))
    })
}

pub fn symbolicate(library: &[u8], report: &str) -> Result<String, String> {
    let file = object::File::parse(library).map_err(|error| error.to_string())?;
    let built = file
        .build_id()
        .ok()
        .flatten()
        .map(hex::lower)
        .unwrap_or_default();

    if let Some(reported) = reported_build(report).filter(|reported| *reported != built) {
        return Err(format!(
            "the report is from build {reported}, but the library is build {built}"
        ));
    }

    let frames = recorded_frame()?;
    let functions = symbols::Functions::of(&file);
    symbols::with_context(&file, |context| {
        frames
            .replace_all(report, |frame: &Captures| {
                let line = &frame[0];

                code_address(frame)
                    .and_then(|address| {
                        symbols::describe(context, &functions, NATIVE_LIBRARY, address)
                    })
                    .map_or_else(|| line.to_owned(), |symbol| format!("{line}  {symbol}"))
            })
            .into_owned()
    })
    .ok_or_else(|| "the library has no debug data; pass the unstripped one".to_owned())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let built = repo::path(&[
        "target",
        DEVICE_TRIPLE,
        &repo::rust_profile(),
        NATIVE_LIBRARY,
    ]);
    let flags = Flags::new("android symbolicate")
        .string("library", &repo::text(&built))
        .parse(arguments)?;

    let [report] = &flags.rest[..] else {
        return Err("name one crash report".into());
    };

    let library = PathBuf::from(flags.get("library"));
    let bytes =
        std::fs::read(&library).map_err(|error| format!("{}: {error}", library.display()))?;
    let report = std::fs::read_to_string(report).map_err(|error| format!("{report}: {error}"))?;
    print!("{}", symbolicate(&bytes, &report)?);

    Ok(())
}
