use std::io::{Read, Seek, SeekFrom};

const END: u32 = 0x0605_4b50;
const ENTRY: u32 = 0x0201_4b50;
const LOCAL: u32 = 0x0403_4b50;
const END_SIZE: u64 = 22;
const LONGEST_COMMENT: u64 = 0xffff;
const ENTRY_SIZE: usize = 46;
const LOCAL_SIZE: usize = 30;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;
const LARGEST_FILE: u64 = 512 * 1024 * 1024;

struct Entry {
    name: String,
    method: u16,
    packed: u64,
    offset: u64,
}

/// Reads single files out of a zip without a dependency that needs the browser's help.
pub struct Archive<R> {
    file: R,
    entries: Vec<Entry>,
}

fn short(data: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        data.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn long(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        data.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn entry_at(data: &[u8]) -> Option<(Entry, usize)> {
    if long(data, 0)? != ENTRY {
        return None;
    }

    let lengths = [28, 30, 32].map(|offset| short(data, offset).map(usize::from));

    let [Some(name), Some(extra), Some(comment)] = lengths else {
        return None;
    };

    let entry = Entry {
        name: String::from_utf8_lossy(data.get(ENTRY_SIZE..ENTRY_SIZE + name)?).into_owned(),
        method: short(data, 10)?,
        packed: long(data, 20)?.into(),
        offset: long(data, 42)?.into(),
    };

    Some((entry, ENTRY_SIZE + name + extra + comment))
}

fn damaged(name: &str) -> String {
    format!("{name} is damaged or missing.")
}

impl<R: Read + Seek> Archive<R> {
    pub fn open(mut file: R) -> Result<Self, String> {
        let broken = || "This isn't an .ipa file.".to_owned();
        let length = file.seek(SeekFrom::End(0)).map_err(|_| broken())?;
        let tail_size = length.min(END_SIZE + LONGEST_COMMENT);
        let tail = part(&mut file, length - tail_size, tail_size)?;
        let end = tail
            .windows(4)
            .rposition(|window| window == END.to_le_bytes())
            .and_then(|start| tail.get(start..))
            .ok_or_else(broken)?;

        let (Some(size), Some(start)) = (long(end, 12), long(end, 16)) else {
            return Err(broken());
        };

        if u64::from(start) + u64::from(size) > length {
            return Err(broken());
        }

        let directory = part(&mut file, start.into(), size.into())?;
        let mut rest = directory.as_slice();
        let mut entries = Vec::new();

        while let Some((entry, used)) = entry_at(rest) {
            entries.push(entry);
            rest = rest.get(used..).unwrap_or_default();
        }

        Ok(Self { file, entries })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| entry.name.as_str())
    }

    pub fn has(&self, name: &str) -> bool {
        self.names().any(|known| known == name)
    }

    /// The folder of the app inside, such as `Payload/Discord.app/`.
    pub fn app_folder(&self) -> Result<String, String> {
        self.names()
            .find_map(|name| {
                let app = name.strip_prefix("Payload/")?.strip_suffix("/Info.plist")?;
                (app.ends_with(".app") && !app.contains('/')).then(|| format!("Payload/{app}/"))
            })
            .ok_or_else(|| "This file holds no iPhone app.".to_owned())
    }

    /// Every entry in the order its bytes come in the file: where it starts, its number and its name.
    pub fn in_file_order(&self) -> Vec<(u64, usize, String)> {
        let mut order: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.offset, index, entry.name.clone()))
            .collect();
        order.sort();

        order
    }

    pub fn read(&mut self, name: &str) -> Result<Vec<u8>, String> {
        let index = self
            .entries
            .iter()
            .position(|entry| entry.name == name)
            .ok_or_else(|| damaged(name))?;

        self.read_entry(index)
    }

    pub fn read_entry(&mut self, index: usize) -> Result<Vec<u8>, String> {
        let entry = &self.entries[index];
        let broken = || damaged(&entry.name);
        let header = part(&mut self.file, entry.offset, LOCAL_SIZE as u64)?;

        if long(&header, 0) != Some(LOCAL) {
            return Err(broken());
        }

        let (Some(names), Some(extra)) = (short(&header, 26), short(&header, 28)) else {
            return Err(broken());
        };

        let start = entry.offset + LOCAL_SIZE as u64 + u64::from(names) + u64::from(extra);
        let named = part(
            &mut self.file,
            entry.offset + LOCAL_SIZE as u64,
            names.into(),
        )?;

        if String::from_utf8_lossy(&named) != entry.name {
            return Err(broken());
        }

        let packed = part(&mut self.file, start, entry.packed)?;

        match entry.method {
            STORED => Ok(packed),
            DEFLATED => {
                let mut data = Vec::new();
                flate2::read::DeflateDecoder::new(packed.as_slice())
                    .take(LARGEST_FILE)
                    .read_to_end(&mut data)
                    .map_err(|_| broken())?;
                Ok(data)
            }
            _ => Err(broken()),
        }
    }
}

fn part(file: &mut (impl Read + Seek), offset: u64, length: u64) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    file.seek(SeekFrom::Start(offset))
        .and_then(|_| file.take(length).read_to_end(&mut data))
        .map_err(|error| error.to_string())?;

    Ok(data)
}
