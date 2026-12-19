use core::ffi::CStr;

const SIGNATURE: u8 = 0x1b;
const TEXT_MODE: u8 = b't';

pub fn compile_text(source: &[u8], name: &CStr, mode: &CStr) -> Option<Vec<u8>> {
    if source.first() == Some(&SIGNATURE) || !mode.to_bytes().contains(&TEXT_MODE) {
        return None;
    }
    let chunk = name.to_str().ok()?;
    let desugared = crate::fn_keyword::desugar(source);
    astral_pluto::compile(&desugared, chunk).ok()
}
