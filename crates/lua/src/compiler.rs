use std::path::Path;

use crate::bytecode_check::is_bytecode;

const MAIN_FILE: &str = "=main.lua";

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
