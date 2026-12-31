use crate::executable::{DYLIB_LOADS, HEADER_64, library_name, little};

const CODE_SIGNATURE: u32 = 0x1d;
const SEGMENT_64: u32 = 0x19;
const LINKEDIT: &[u8; 16] = b"__LINKEDIT\0\0\0\0\0\0";
const LOAD_HEADER: usize = 8;
const COMMAND_COUNT: usize = 16;
const COMMAND_SIZES: usize = 20;
const FLAGS: usize = 24;
const SEGMENT_NAME_END: usize = 24;
const MEMORY_SIZE: usize = 32;
const FILE_SIZE: usize = 48;
const SIZE_FIELD: usize = 8;
const SIGNATURE_SIZE: usize = 12;
const LINKEDIT_SMALLEST: usize = 72;
const SIGNATURE_LOAD: usize = 16;

struct Header<'a> {
    fixed: Vec<&'a [u8]>,
    loads: Vec<&'a [u8]>,
    rest: &'a [u8],
}

fn header(data: &[u8]) -> Option<Header<'_>> {
    let mut offset = HEADER_64;
    let mut loads = Vec::new();

    for _ in 0..little(data, COMMAND_COUNT)? {
        let size = little(data, offset + 4)? as usize;
        let load = data.get(offset..offset.checked_add(size)?)?;

        if size < LOAD_HEADER {
            return None;
        }

        loads.push(load);
        offset += size;
    }

    let declared = HEADER_64 + little(data, COMMAND_SIZES)? as usize;

    (declared == offset).then_some(Header {
        fixed: vec![data.get(..COMMAND_COUNT)?, data.get(FLAGS..HEADER_64)?],
        loads,
        rest: data.get(offset..)?,
    })
}

fn is_signature(load: &[u8]) -> bool {
    little(load, 0) == Some(CODE_SIGNATURE) && load.len() == SIGNATURE_LOAD
}

/// A load command without the sizes that every new signature changes.
fn lasting(load: &[u8]) -> Vec<u8> {
    let mut lasting = load.to_vec();

    if is_signature(load) {
        lasting[SIGNATURE_SIZE..].fill(0);
    } else if little(load, 0) == Some(SEGMENT_64)
        && load.len() >= LINKEDIT_SMALLEST
        && load[LOAD_HEADER..SEGMENT_NAME_END] == LINKEDIT[..]
    {
        lasting[MEMORY_SIZE..MEMORY_SIZE + SIZE_FIELD].fill(0);
        lasting[FILE_SIZE..FILE_SIZE + SIZE_FIELD].fill(0);
    }

    lasting
}

/// The order without the signature, because signers put theirs last.
fn order(loads: &[Vec<u8>]) -> Vec<&Vec<u8>> {
    loads.iter().filter(|load| !is_signature(load)).collect()
}

fn segment_name(load: &[u8]) -> Option<String> {
    let name = load.get(LOAD_HEADER..SEGMENT_NAME_END)?;

    Some(
        String::from_utf8_lossy(name)
            .trim_end_matches('\0')
            .to_owned(),
    )
}

fn describe(load: &[u8]) -> String {
    let command = little(load, 0).unwrap_or_default();

    if DYLIB_LOADS.contains(&command)
        && let Some(name) = library_name(load)
    {
        return format!("the library {name}");
    }

    if command == SEGMENT_64
        && let Some(name) = segment_name(load)
    {
        return format!("the segment {name}");
    }

    format!("load command {command:#x}")
}

/// What a signed program's header says differently from the released one, apart from what signing itself changes.
pub fn changes(released: &[u8], signed: &[u8]) -> Vec<String> {
    let (Some(released), Some(signed)) = (header(released), header(signed)) else {
        return vec!["its header can't be read".into()];
    };

    let [before, after] = [&released, &signed].map(|header| {
        header
            .loads
            .iter()
            .map(|load| lasting(load))
            .collect::<Vec<_>>()
    });
    let mut changes: Vec<String> = after
        .iter()
        .filter(|load| !before.contains(load))
        .map(|load| format!("it loads {}, which astral doesn't", describe(load)))
        .collect();
    changes.extend(
        before
            .iter()
            .filter(|load| !after.contains(load))
            .map(|load| format!("it lacks {}", describe(load))),
    );

    if changes.is_empty() && (before.len() != after.len() || order(&before) != order(&after)) {
        changes.push("its load commands come in another order".into());
    }

    if released.fixed != signed.fixed {
        changes.push("its header says another kind of program".into());
    }

    if signed.rest.iter().any(|byte| *byte != 0) {
        changes.push("there is hidden data after its load commands".into());
    }

    changes
}
