use crate::support::machine_header;

use astral_tools::macho;

const HERMES: &str = "@rpath/hermesvm.framework/hermesvm";
const CHAINED_FIXUPS: u32 = 0x8000_0034;
const FIXUPS_AT: usize = 0x200;
const IMPORTS_AT: usize = 0x20;

fn put(data: &mut [u8], offset: usize, value: u32) {
    data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn word(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(data[offset..offset + 4].try_into().expect("word"))
}

fn dylib_command(data: &mut [u8], offset: usize, name: &str) -> usize {
    let size = (24 + name.len() + 1).next_multiple_of(8);
    put(data, offset, macho::LOAD_DYLIB);
    put(data, offset + 4, size as u32);
    put(data, offset + 8, 24);
    data[offset + 24..offset + 24 + name.len()].copy_from_slice(name.as_bytes());

    size
}

fn binary(imports: &[u32]) -> Vec<u8> {
    let mut data = machine_header(2, 0x400);
    let mut offset = 32;
    offset += dylib_command(&mut data, offset, "/usr/lib/libSystem.B.dylib");
    offset += dylib_command(&mut data, offset, HERMES);
    put(&mut data, offset, CHAINED_FIXUPS);
    put(&mut data, offset + 4, 16);
    put(&mut data, offset + 8, FIXUPS_AT as u32);
    put(&mut data, offset + 12, 0x100);
    put(&mut data, 16, 3);
    put(&mut data, 20, (offset + 16 - 32) as u32);
    put(&mut data, FIXUPS_AT + 8, IMPORTS_AT as u32);
    put(&mut data, FIXUPS_AT + 16, imports.len() as u32);
    put(&mut data, FIXUPS_AT + 20, 1);

    for (index, import) in imports.iter().enumerate() {
        put(&mut data, FIXUPS_AT + IMPORTS_AT + index * 4, *import);
    }

    data
}

#[test]
fn weakening_a_dylib_marks_only_its_imports_weak() {
    let imports = [1 | 5 << 9, 2 | 9 << 9, 2 | 14 << 9];

    let patched = macho::weaken_dylib(&binary(&imports), HERMES).expect("weaken");

    let hermes_load = patched
        .windows(HERMES.len())
        .position(|window| window == HERMES.as_bytes())
        .expect("load command")
        - 24;
    assert_eq!(word(&patched, hermes_load), macho::LOAD_WEAK_DYLIB);
    let weak = |index: usize| word(&patched, FIXUPS_AT + IMPORTS_AT + index * 4) & 1 << 8 != 0;
    assert!(!weak(0));
    assert!(weak(1));
    assert!(weak(2));
}
