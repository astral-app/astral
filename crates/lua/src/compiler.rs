use std::collections::BTreeSet;
use std::path::Path;
use std::sync::OnceLock;

use astral_pluto::Warning;

use crate::bytecode_check::is_bytecode;
use crate::platform_constants::{PLATFORMS, source_for, uses_constants, with_defines};

const MAIN_FILE: &str = "=main.lua";

const ADDON_GLOBALS: &str = r#"local removed = { dofile = true, loadfile = true, load = true, collectgarbage = true }
local names = { "_G", "_VERSION", "astral", "regex", "require", "table", "string", "math", "utf8", "coroutine",
    "base64", "base32", "base58", "crypto", "url", "xml", "bigint", "buffer", "canvas", "debug" }
for name, value in pairs(_G) do
    if type(value) == "function" and not removed[name] then
        names[#names + 1] = name
    end
end
return table.concat(names, " ")
"#;

pub fn compile_text(source: &[u8], name: &str) -> Option<Vec<u8>> {
    if is_bytecode(source) {
        return None;
    }

    let desugared = crate::fn_keyword::desugar(source);

    astral_pluto::compile(&desugared, name).ok()
}

/// Compiles in `work` with the files of an addon's folder open to `$include`.
pub fn from_folder<T>(folder: &Path, work: impl FnOnce() -> T) -> T {
    astral_pluto::includes::from_folder(folder, crate::fn_keyword::desugar, work)
}

/// What the compiler says about a plugin's main file, or nothing when it compiles.
pub fn syntax_error(source: &str) -> Option<String> {
    let desugared = crate::fn_keyword::desugar(source.as_bytes());
    let error = astral_pluto::compile(&desugared, MAIN_FILE).err()?;

    Some(crate::fn_keyword::restore_message(
        &error.to_string(),
        source.as_bytes(),
    ))
}

/// The lines of a plugin's file that have code, where a breakpoint can stop.
pub fn lines_with_code(source: &str) -> Result<BTreeSet<i32>, String> {
    let desugared = crate::fn_keyword::desugar(source.as_bytes());

    variants(&desugared)
        .into_iter()
        .map(|(_, variant)| {
            let bytecode = astral_pluto::compile(&variant, MAIN_FILE).map_err(|error| {
                crate::fn_keyword::restore_message(&error.to_string(), source.as_bytes())
            })?;
            let main = astral_pluto_vm::load(&bytecode, &mut astral_pluto_vm::Interner::default())?;

            Ok(main.lines_with_code())
        })
        .try_fold(BTreeSet::new(), |mut found, lines: Result<_, String>| {
            found.extend(lines?);
            Ok(found)
        })
}

/// The globals that an addon's code may use.
pub fn addon_globals() -> &'static [String] {
    static GLOBALS: OnceLock<Vec<String>> = OnceLock::new();

    GLOBALS.get_or_init(|| {
        let values = astral_pluto_vm::Vm::new()
            .run(ADDON_GLOBALS.as_bytes(), "=globals")
            .unwrap_or_default();

        values
            .first()
            .and_then(|names| names.as_bytes())
            .map(|names| {
                String::from_utf8_lossy(&names)
                    .split(' ')
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    })
}

fn variants(source: &[u8]) -> Vec<(usize, Vec<u8>)> {
    if !uses_constants(source) {
        return vec![(0, source.to_vec())];
    }

    PLATFORMS
        .iter()
        .map(|platform| {
            (
                with_defines(b"", platform).len(),
                source_for(source, platform),
            )
        })
        .collect()
}

/// What looks wrong in a file that compiles, with each use of a global that is not in `globals`
/// when they are given. Names are where they stand in `source`.
pub fn warnings(
    source: &[u8],
    name: &str,
    globals: Option<&[String]>,
) -> astral_pluto::Result<Vec<Warning>> {
    let desugared = crate::fn_keyword::desugar(source);
    let mut found: Vec<Warning> = Vec::new();

    for (added, variant) in variants(&desugared) {
        let warnings = match globals {
            Some(globals) => astral_pluto::warnings_among(&variant, name, globals),
            None => astral_pluto::warnings(&variant, name),
        }?;

        for warning in warnings {
            let warning = Warning {
                name: warning
                    .name
                    .map(|span| span.map(|offset| offset.saturating_sub(added))),
                ..warning
            };

            if !found.contains(&warning) {
                found.push(warning);
            }
        }
    }

    if let Ok(text) = std::str::from_utf8(source) {
        let original = crate::fn_keyword::Offsets::of(text);

        for warning in &mut found {
            warning.name = warning
                .name
                .map(|span| span.map(|offset| original.before_desugaring(offset)));
        }
    }

    found.sort_by_key(|warning| warning.line);
    Ok(found)
}

/// What looks wrong in a file of an addon that an editor shows, or nothing when it does not
/// compile. A test may use the globals of its harness.
pub fn editor_warnings(source: &str, is_test: bool) -> Vec<Warning> {
    let globals = (!is_test).then(addon_globals);

    warnings(source.as_bytes(), MAIN_FILE, globals).unwrap_or_default()
}
