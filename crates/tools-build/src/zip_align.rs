const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_DIRECTORY: u32 = 0x0605_4b50;
const DATA_DESCRIPTOR: u32 = 0x0807_4b50;
const LOCAL_FIXED: usize = 30;
const CENTRAL_FIXED: usize = 46;
const END_FIXED: usize = 22;
const ALIGNMENT_FIELD: u16 = 0xd935;
const ALIGNMENT_FIELD_HEADER: usize = 6;
const STORED: u16 = 0;
const DESCRIPTOR_FLAG: u16 = 0x0008;
const DEFAULT_ALIGNMENT: usize = 4;
const LIBRARY_ALIGNMENT: usize = 16384;
const ZIP64_MARKER: u32 = u32::MAX;

fn u16_at(bytes: &[u8], at: usize) -> Result<u16, String> {
    bytes
        .get(at..at + 2)
        .map(|slice| u16::from_le_bytes([slice[0], slice[1]]))
        .ok_or_else(|| format!("the archive ends before byte {at}"))
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, String> {
    bytes
        .get(at..at + 4)
        .map(|slice| u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
        .ok_or_else(|| format!("the archive ends before byte {at}"))
}

fn end_of_directory(archive: &[u8]) -> Result<usize, String> {
    let last = archive
        .len()
        .checked_sub(END_FIXED)
        .ok_or("the archive is too short")?;

    (last.saturating_sub(usize::from(u16::MAX))..=last)
        .rev()
        .find(|&at| u32_at(archive, at).is_ok_and(|signature| signature == END_OF_DIRECTORY))
        .ok_or_else(|| "the archive has no end of central directory record".into())
}

pub fn alignment_for(name: &str) -> usize {
    if name.ends_with(".so") {
        LIBRARY_ALIGNMENT
    } else {
        DEFAULT_ALIGNMENT
    }
}

fn without_alignment_field(extra: &[u8]) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut at = 0;

    while at + 4 <= extra.len() {
        let id = u16::from_le_bytes([extra[at], extra[at + 1]]);
        let size = usize::from(u16::from_le_bytes([extra[at + 2], extra[at + 3]]));
        let end = (at + 4 + size).min(extra.len());

        if id != ALIGNMENT_FIELD {
            kept.extend_from_slice(&extra[at..end]);
        }

        at = end;
    }

    kept
}

fn alignment_field(offset: usize, alignment: usize) -> Vec<u8> {
    let padding = (alignment - (offset + ALIGNMENT_FIELD_HEADER) % alignment) % alignment;
    let mut field = Vec::with_capacity(ALIGNMENT_FIELD_HEADER + padding);
    field.extend_from_slice(&ALIGNMENT_FIELD.to_le_bytes());
    field.extend_from_slice(&u16::try_from(2 + padding).unwrap_or(u16::MAX).to_le_bytes());
    field.extend_from_slice(&u16::try_from(alignment).unwrap_or(u16::MAX).to_le_bytes());
    field.resize(ALIGNMENT_FIELD_HEADER + padding, 0);

    field
}

fn descriptor_length(archive: &[u8], at: usize) -> usize {
    if u32_at(archive, at).is_ok_and(|signature| signature == DATA_DESCRIPTOR) {
        16
    } else {
        12
    }
}

fn copy_entry(
    archive: &[u8],
    central: &[u8],
    alignment: Option<usize>,
    output: &mut Vec<u8>,
) -> Result<(usize, usize), String> {
    let local = u32_at(central, 42)? as usize;
    let compressed = u32_at(central, 20)?;

    if compressed == ZIP64_MARKER || local == ZIP64_MARKER as usize {
        return Err("zip64 archives are not supported".into());
    }

    if u32_at(archive, local)? != LOCAL_HEADER {
        return Err(format!("no local header at byte {local}"));
    }

    let flags = u16_at(archive, local + 6)?;
    let method = u16_at(archive, local + 8)?;
    let name_length = usize::from(u16_at(archive, local + 26)?);
    let extra_length = usize::from(u16_at(archive, local + 28)?);
    let name_end = local + LOCAL_FIXED + name_length;
    let data_start = name_end + extra_length;
    let mut data_end = data_start + compressed as usize;

    if flags & DESCRIPTOR_FLAG != 0 {
        data_end += descriptor_length(archive, data_end);
    }

    let name = String::from_utf8_lossy(
        archive
            .get(local + LOCAL_FIXED..name_end)
            .ok_or("truncated name")?,
    )
    .into_owned();
    let mut extra = without_alignment_field(
        archive
            .get(name_end..data_start)
            .ok_or("truncated extra field")?,
    );
    let new_offset = output.len();

    if method == STORED {
        let base = new_offset + LOCAL_FIXED + name_length + extra.len();
        extra.extend(alignment_field(
            base,
            alignment.unwrap_or_else(|| alignment_for(&name)),
        ));
    }

    output.extend_from_slice(&archive[local..local + 28]);
    output.extend_from_slice(
        &u16::try_from(extra.len())
            .map_err(|_| "extra field too long")?
            .to_le_bytes(),
    );
    output.extend_from_slice(&archive[local + LOCAL_FIXED..name_end]);
    output.extend_from_slice(&extra);
    let new_data = output.len();
    output.extend_from_slice(
        archive
            .get(data_start..data_end)
            .ok_or_else(|| format!("{name} runs past the archive"))?,
    );

    Ok((new_offset, new_data))
}

fn central_records(archive: &[u8]) -> Result<(Vec<&[u8]>, usize), String> {
    let end = end_of_directory(archive)?;
    let count = usize::from(u16_at(archive, end + 10)?);
    let mut at = u32_at(archive, end + 16)? as usize;
    let mut records = Vec::with_capacity(count);

    for _ in 0..count {
        if u32_at(archive, at)? != CENTRAL_HEADER {
            return Err(format!("no central directory header at byte {at}"));
        }

        let size = CENTRAL_FIXED
            + usize::from(u16_at(archive, at + 28)?)
            + usize::from(u16_at(archive, at + 30)?)
            + usize::from(u16_at(archive, at + 32)?);
        records.push(
            archive
                .get(at..at + size)
                .ok_or("truncated central directory")?,
        );
        at += size;
    }

    Ok((records, end))
}

fn record_name(record: &[u8]) -> String {
    let length = usize::from(u16::from_le_bytes([record[28], record[29]]));

    String::from_utf8_lossy(&record[CENTRAL_FIXED..CENTRAL_FIXED + length]).into_owned()
}

fn record_identity(record: &[u8]) -> &[u8] {
    &record[10..28]
}

fn record_offset(record: &[u8]) -> usize {
    u32::from_le_bytes([record[42], record[43], record[44], record[45]]) as usize
}

fn stored_data(archive: &[u8], record: &[u8]) -> Result<std::ops::Range<usize>, String> {
    let local = record_offset(record);
    let start = local
        + LOCAL_FIXED
        + usize::from(u16_at(archive, local + 26)?)
        + usize::from(u16_at(archive, local + 28)?);
    let size = u32_at(record, 20)? as usize;

    Ok(start..start + size)
}

fn nested_links(
    archive: &[u8],
    records: &[&[u8]],
    nested: &str,
) -> Result<std::collections::HashMap<String, Vec<u8>>, String> {
    let record = records
        .iter()
        .find(|record| record_name(record) == nested)
        .ok_or_else(|| format!("the archive has no {nested}"))?;

    if u16_at(record, 10)? != STORED {
        return Err(format!("{nested} must be stored to link into it"));
    }

    let inner = archive
        .get(stored_data(archive, record)?)
        .ok_or("the nested archive runs past the file")?;
    let (inner_records, _) = central_records(inner)?;

    Ok(inner_records
        .into_iter()
        .map(|inner_record| (record_name(inner_record), inner_record.to_vec()))
        .collect())
}

fn set_offset(record: &mut [u8], offset: usize) -> Result<(), String> {
    record[42..46].copy_from_slice(
        &u32::try_from(offset)
            .map_err(|_| "archive too large")?
            .to_le_bytes(),
    );

    Ok(())
}

pub fn align(archive: &[u8]) -> Result<Vec<u8>, String> {
    align_linked(archive, None)
}

pub fn align_linked(archive: &[u8], nested: Option<&str>) -> Result<Vec<u8>, String> {
    let (records, end) = central_records(archive)?;

    let links = match nested {
        Some(nested) => nested_links(archive, &records, nested)?,
        None => std::collections::HashMap::new(),
    };

    let mut output = Vec::with_capacity(archive.len());
    let mut directory: Vec<Vec<u8>> = Vec::with_capacity(records.len());
    let mut linked: Vec<(usize, usize)> = Vec::new();
    let mut nested_start = None;

    for record in &records {
        let name = record_name(record);
        let link = links.get(&name).filter(|inner| {
            record_identity(inner) == record_identity(record) && Some(name.as_str()) != nested
        });

        if let Some(inner) = link {
            linked.push((directory.len(), record_offset(inner)));
            directory.push(inner.clone());
        } else {
            let mut entry = record.to_vec();
            let is_nested = Some(name.as_str()) == nested;
            let (offset, data) = copy_entry(
                archive,
                record,
                is_nested.then_some(LIBRARY_ALIGNMENT),
                &mut output,
            )?;

            if is_nested {
                nested_start = Some(data);
            }

            set_offset(&mut entry, offset)?;
            directory.push(entry);
        }
    }

    for (index, inner_offset) in linked {
        let start = nested_start.ok_or("the nested archive was not written")?;
        set_offset(&mut directory[index], start + inner_offset)?;
    }

    let directory = directory.concat();
    let new_directory = output.len();
    output.extend_from_slice(&directory);
    let mut end_record = archive[end..].to_vec();
    end_record[12..16].copy_from_slice(
        &u32::try_from(directory.len())
            .map_err(|_| "directory too large")?
            .to_le_bytes(),
    );
    end_record[16..20].copy_from_slice(
        &u32::try_from(new_directory)
            .map_err(|_| "archive too large")?
            .to_le_bytes(),
    );
    output.extend(end_record);

    Ok(output)
}
