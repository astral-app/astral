use std::collections::BTreeMap;

pub const NAME: &str = "addon.files";

const LENGTH_BYTES: usize = 4;

fn add(out: &mut Vec<u8>, part: &[u8]) -> Option<()> {
    out.extend(u32::try_from(part.len()).ok()?.to_le_bytes());
    out.extend_from_slice(part);

    Some(())
}

pub fn pack<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Option<Vec<u8>> {
    let mut out = Vec::new();

    for (path, contents) in files {
        add(&mut out, path.as_bytes())?;
        add(&mut out, contents)?;
    }

    Some(out)
}

fn take<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (length, after) = rest.split_first_chunk::<LENGTH_BYTES>()?;
    let length = usize::try_from(u32::from_le_bytes(*length)).ok()?;
    let (part, after) = after.split_at_checked(length)?;
    *rest = after;

    Some(part)
}

pub fn unpack(mut packed: &[u8]) -> Option<BTreeMap<String, Vec<u8>>> {
    let mut files = BTreeMap::new();

    while !packed.is_empty() {
        let path = str::from_utf8(take(&mut packed)?).ok()?.to_owned();
        files.insert(path, take(&mut packed)?.to_vec());
    }

    Some(files)
}
