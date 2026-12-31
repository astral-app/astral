use crate::support::machine_header;

use astral_devices::ios_package::check_swift_part;
use astral_tools::macho;

const MODELS: &str = "/System/Library/Frameworks/FoundationModels.framework/FoundationModels";
const ROOM_FOR_COMMANDS: usize = 0x400;

#[test]
fn a_release_without_the_swift_part_fails() {
    let without = machine_header(0, ROOM_FOR_COMMANDS);
    let with = macho::add_weak_dylib(&without, MODELS).expect("weak load");

    assert!(check_swift_part(&with, "release").is_ok());
    assert!(check_swift_part(&without, "ci").is_ok());
    let error = check_swift_part(&without, "release").expect_err("no Swift part");
    assert!(error.contains("ASTRAL_SWIFT_LIBRARY"), "{error}");
}
