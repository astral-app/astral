use std::collections::HashMap;

const SECTION_OFFSET: usize = 40;
const SECTION_LAYOUT: usize = 58;
const SECTION_HEADER: usize = 64;
const SYMBOL: usize = 24;
const DEBUG_SECTION: &[u8] = b".gnu_debugdata";

const SYMBOL_TABLE: u32 = 2;
const DYNAMIC_SYMBOLS: u32 = 11;

fn u16_at(data: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        data.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        data.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn u64_at(data: &[u8], offset: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        data.get(offset..offset + 8)?.try_into().ok()?,
    ))
}

#[derive(Clone, Copy)]
struct Section {
    name: usize,
    kind: u32,
    offset: usize,
    size: usize,
    link: usize,
}

impl Section {
    fn read(data: &[u8], at: usize) -> Option<Self> {
        Some(Self {
            name: u32_at(data, at)? as usize,
            kind: u32_at(data, at + 4)?,
            offset: u64_at(data, at + 24)? as usize,
            size: u64_at(data, at + 32)? as usize,
            link: u32_at(data, at + 40)? as usize,
        })
    }

    fn bytes<'data>(&self, data: &'data [u8]) -> Option<&'data [u8]> {
        data.get(self.offset..self.offset.checked_add(self.size)?)
    }
}

fn text(strings: &[u8], offset: usize) -> Option<&[u8]> {
    let rest = strings.get(offset..)?;
    let end = rest.iter().position(|byte| *byte == 0)?;
    Some(&rest[..end])
}

pub struct Elf<'data> {
    data: &'data [u8],
    sections: Vec<Section>,
    names: usize,
}

impl<'data> Elf<'data> {
    pub fn parse(data: &'data [u8]) -> Option<Self> {
        if !data.starts_with(b"\x7fELF\x02\x01") {
            return None;
        }

        let start = u64_at(data, SECTION_OFFSET)? as usize;
        let count = u16_at(data, SECTION_LAYOUT + 2)? as usize;
        let names = u16_at(data, SECTION_LAYOUT + 4)? as usize;
        let sections = (0..count)
            .map(|index| Section::read(data, start + index * SECTION_HEADER))
            .collect::<Option<_>>()?;
        Some(Self {
            data,
            sections,
            names,
        })
    }

    fn section(&self, name: &[u8]) -> Option<&'data [u8]> {
        let names = self.sections.get(self.names)?.bytes(self.data)?;
        self.sections
            .iter()
            .find(|section| text(names, section.name) == Some(name))?
            .bytes(self.data)
    }

    fn table(&self, kind: u32, wanted: &[&'static str], found: &mut HashMap<&'static str, u64>) {
        let Some(table) = self.sections.iter().find(|section| section.kind == kind) else {
            return;
        };
        let Some(strings) = self
            .sections
            .get(table.link)
            .and_then(|section| section.bytes(self.data))
        else {
            return;
        };
        let wanted: HashMap<&[u8], &'static str> =
            wanted.iter().map(|name| (name.as_bytes(), *name)).collect();

        for symbol in table
            .bytes(self.data)
            .unwrap_or_default()
            .as_chunks::<SYMBOL>()
            .0
        {
            let name = u32_at(symbol, 0).and_then(|name| text(strings, name as usize));
            let defined = u16_at(symbol, 6) != Some(0);

            if let Some(name) = name.and_then(|name| wanted.get(name))
                && defined
                && let Some(value) = u64_at(symbol, 8)
            {
                found.entry(name).or_insert(value);
            }
        }
    }

    pub fn exported(&self, wanted: &[&'static str]) -> HashMap<&'static str, u64> {
        let mut found = HashMap::new();
        self.table(DYNAMIC_SYMBOLS, wanted, &mut found);
        self.table(SYMBOL_TABLE, wanted, &mut found);
        found
    }

    pub fn hidden(&self, wanted: &[&'static str]) -> HashMap<&'static str, u64> {
        self.section(DEBUG_SECTION)
            .and_then(decompress)
            .and_then(|debug| Some(Elf::parse(&debug)?.exported(wanted)))
            .unwrap_or_default()
    }
}

fn decompress(mut packed: &[u8]) -> Option<Vec<u8>> {
    let mut unpacked = Vec::new();
    lzma_rs::xz_decompress(&mut packed, &mut unpacked).ok()?;
    Some(unpacked)
}
