#![no_main]

use astral_addon_rules::AddonKind;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    for kind in [AddonKind::Plugin, AddonKind::Internal, AddonKind::Pack, AddonKind::Theme, AddonKind::Bundle] {
        let _ = astral_addon_rules::manifest_problems(kind, "fuzz", text);
    }
});
