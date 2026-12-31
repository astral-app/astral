use std::borrow::Cow;
use std::ops::Range;

use addr2line::gimli;

use object::macho::{
    CPU_SUBTYPE_ARM64E, CPU_TYPE_ARM64, CPU_TYPE_X86_64, CpuSubtype, CpuSubtypeId, CpuType,
};

use object::read::macho::{FatArch, MachOFatFile32, MachOFatFile64};

use object::{
    BinaryFormat, Object, ObjectSection, ObjectSegment, SectionKind, SymbolMap, SymbolMapName,
};

const CPU_TYPE_OFFSET: usize = 4;
const UUID_HEX_DIGITS: usize = 32;
const CPU_SUBTYPE_OFFSET: usize = 8;

pub struct Slice<'data> {
    pub arch: String,
    pub uuid: String,
    pub data: &'data [u8],
}

pub fn arch_name(cputype: CpuType, cpusubtype: CpuSubtype) -> String {
    match (cputype, cpusubtype.id()) {
        (CPU_TYPE_ARM64, CPU_SUBTYPE_ARM64E) => "arm64e".to_owned(),
        (CPU_TYPE_ARM64, _) => "arm64".to_owned(),
        (CPU_TYPE_X86_64, _) => "x86_64".to_owned(),
        (CpuType(other), CpuSubtypeId(subtype)) => format!("cpu{other}.{subtype}"),
    }
}

pub fn normalized_uuid(value: &str) -> Option<String> {
    let hex: String = value
        .chars()
        .filter(|character| *character != '-')
        .collect();
    (hex.len() == UUID_HEX_DIGITS && hex.chars().all(|character| character.is_ascii_hexdigit()))
        .then(|| hex.to_ascii_lowercase())
}

fn header_word(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

fn thin(data: &[u8]) -> Option<Slice<'_>> {
    let uuid = object::File::parse(data).ok()?.mach_uuid().ok()??;
    let hex: String = uuid.iter().map(|byte| format!("{byte:02x}")).collect();
    Some(Slice {
        arch: arch_name(
            CpuType(header_word(data, CPU_TYPE_OFFSET)?),
            CpuSubtype(header_word(data, CPU_SUBTYPE_OFFSET)?),
        ),
        uuid: hex,
        data,
    })
}

fn fat_slices<'data, Arch: FatArch>(data: &'data [u8], arches: &[Arch]) -> Vec<Slice<'data>> {
    arches
        .iter()
        .filter_map(|arch| thin(arch.data(data).ok()?))
        .collect()
}

pub fn slices(data: &[u8]) -> Vec<Slice<'_>> {
    if let Ok(fat) = MachOFatFile32::parse(data) {
        return fat_slices(data, fat.arches());
    }

    if let Ok(fat) = MachOFatFile64::parse(data) {
        return fat_slices(data, fat.arches());
    }

    thin(data).into_iter().collect()
}

pub fn uuid_for_arch(data: &[u8], arch: &str) -> Option<String> {
    slices(data)
        .into_iter()
        .find(|slice| slice.arch == arch)
        .map(|slice| slice.uuid)
}

pub fn symbolicate(
    data: &[u8],
    image: &str,
    arch: &str,
    uuid: &str,
    offset: u64,
) -> Option<String> {
    let expected = normalized_uuid(uuid)?;
    let slice = slices(data)
        .into_iter()
        .find(|slice| slice.arch == arch && slice.uuid == expected)?;
    let file = object::File::parse(slice.data).ok()?;
    let text = file
        .segments()
        .find(|segment| segment.name().ok().flatten() == Some("__TEXT"))
        .map_or(0, |segment| segment.address());

    let functions = Functions::of(&file);

    with_context(&file, |context| {
        describe(context, &functions, image, text + offset)
    })?
}

pub type Context<'data> = addr2line::Context<gimli::EndianSlice<'data, gimli::RunTimeEndian>>;

pub fn with_context<T>(file: &object::File, work: impl FnOnce(&Context) -> T) -> Option<T> {
    let endian = if file.is_little_endian() {
        gimli::RunTimeEndian::Little
    } else {
        gimli::RunTimeEndian::Big
    };

    let sections = gimli::DwarfSections::load(|id| -> Result<Cow<[u8]>, gimli::Error> {
        Ok(file
            .section_by_name(id.name())
            .and_then(|section| section.uncompressed_data().ok())
            .unwrap_or(Cow::Borrowed(&[])))
    })
    .ok()?;
    let dwarf = sections.borrow(|section| gimli::EndianSlice::new(section, endian));
    let context = addr2line::Context::from_dwarf(dwarf).ok()?;

    Some(work(&context))
}

/// The functions in a library's symbol table, which name an address the debug data says nothing
/// about: Whizzler writes no line tables for optimised code.
pub struct Functions<'data> {
    names: SymbolMap<SymbolMapName<'data>>,
    code: Vec<Range<u64>>,
    prefix: &'static str,
}

impl<'data> Functions<'data> {
    pub fn of(file: &object::File<'data>) -> Self {
        Self {
            names: file.symbol_map(),
            code: file
                .sections()
                .filter(|section| section.kind() == SectionKind::Text)
                .map(|section| section.address()..section.address() + section.size())
                .collect(),
            prefix: if file.format() == BinaryFormat::MachO {
                "_"
            } else {
                ""
            },
        }
    }

    fn name(&self, address: u64) -> Option<String> {
        let section = self.code.iter().find(|range| range.contains(&address))?;
        let symbol = self.names.before(address)?;
        let name = symbol.name();
        let name = name.strip_prefix(self.prefix).unwrap_or(name);

        section
            .contains(&symbol.address())
            .then(|| addr2line::demangle_auto(name.into(), None).into_owned())
    }
}

pub fn describe(
    context: &Context,
    functions: &Functions,
    image: &str,
    address: u64,
) -> Option<String> {
    locate(context, image, address).or_else(|| {
        functions
            .name(address)
            .map(|name| format!("{name} (in {image})"))
    })
}

fn locate(context: &Context, image: &str, address: u64) -> Option<String> {
    let mut frames = context.find_frames(address).skip_all_loads().ok()?;
    let frame = frames.next().ok()??;
    let name = frame.function.as_ref()?.demangle().ok()?.into_owned();
    let location = frame
        .location
        .and_then(|location| {
            let file = location.file?.rsplit('/').next()?.to_owned();
            Some(format!(" ({file}:{})", location.line.unwrap_or(0)))
        })
        .unwrap_or_default();
    Some(format!("{name} (in {image}){location}"))
}
