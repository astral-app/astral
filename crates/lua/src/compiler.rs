use crate::bytecode_check::is_bytecode;

const MAIN_FILE: &str = "=main.lua";

pub fn compile_text(source: &[u8], name: &str) -> Option<Vec<u8>> {
    if is_bytecode(source) {
        return None;
    }

    let desugared = crate::fn_keyword::desugar(source);

    astral_pluto::compile(&desugared, name).ok()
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
