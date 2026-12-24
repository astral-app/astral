const SIGNATURE: u8 = 0x1b;

pub(crate) fn is_bytecode(source: &[u8]) -> bool {
    source.first() == Some(&SIGNATURE)
}

pub fn check(source: &[u8]) -> Result<(), String> {
    if !is_bytecode(source) {
        return Ok(());
    }

    astral_pluto::verify(source).map_err(|error| format!("rejected bytecode: {error}"))
}
