#![no_main]

use astral_diagnostics::macho;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = macho::parse_anatomy(data);
    let _ = macho::entitlements_from_blob(data);
    let _ = macho::cms_certificates(data);
    let _ = macho::signer(data);
});
