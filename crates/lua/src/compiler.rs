use crate::bytecode_check::is_bytecode;

pub fn compile_text(source: &[u8], name: &str) -> Option<Vec<u8>> {
    if is_bytecode(source) {
        return None;
    }

    let desugared = crate::fn_keyword::desugar(source);

    astral_pluto::compile(&desugared, name).ok()
}
