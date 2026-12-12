const HEADER: usize = 64;
const PROGRAM_HEADER: usize = 56;
const PROGRAM_HEADERS: usize = 2;
const DYNAMIC: usize = HEADER + PROGRAM_HEADER * PROGRAM_HEADERS;
const DYNAMIC_SIZE: usize = 32;
const STRINGS: usize = DYNAMIC + DYNAMIC_SIZE;
const SIZE: usize = STRINGS + 1;
const PAGE: u64 = 0x4000;

const SHARED_OBJECT: u16 = 3;
const AARCH64: u16 = 183;
const LOAD: u32 = 1;
const DYNAMIC_SEGMENT: u32 = 2;
const READABLE: u32 = 4;
const STRING_TABLE: u64 = 5;

fn program_header(kind: u32, offset: usize, size: usize, alignment: u64) -> Vec<u8> {
    let mut header = Vec::with_capacity(PROGRAM_HEADER);
    header.extend(kind.to_le_bytes());
    header.extend(READABLE.to_le_bytes());

    for value in [offset, offset, offset, size, size] {
        header.extend((value as u64).to_le_bytes());
    }

    header.extend(alignment.to_le_bytes());
    header
}

pub fn empty_library() -> Vec<u8> {
    let mut library = Vec::with_capacity(SIZE);
    library.extend(b"\x7fELF\x02\x01\x01");
    library.resize(16, 0);
    library.extend(SHARED_OBJECT.to_le_bytes());
    library.extend(AARCH64.to_le_bytes());
    library.extend(1u32.to_le_bytes());
    library.extend(0u64.to_le_bytes());
    library.extend((HEADER as u64).to_le_bytes());
    library.extend(0u64.to_le_bytes());
    library.extend(0u32.to_le_bytes());

    for value in [HEADER, PROGRAM_HEADER, PROGRAM_HEADERS, HEADER, 0, 0] {
        library.extend((value as u16).to_le_bytes());
    }

    library.extend(program_header(LOAD, 0, SIZE, PAGE));
    library.extend(program_header(DYNAMIC_SEGMENT, DYNAMIC, DYNAMIC_SIZE, 8));
    library.extend(STRING_TABLE.to_le_bytes());
    library.extend((STRINGS as u64).to_le_bytes());
    library.resize(SIZE, 0);
    library
}
