use std::io::Read;

use flate2::read::GzDecoder;
use lzma_rust2::XzReader;

const AR_MAGIC: &[u8] = b"!<arch>\n";
const AR_HEADER: usize = 60;
const TAR_BLOCK: usize = 512;
const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];
const XZ_MAGIC: [u8; 6] = [0xfd, b'7', b'z', b'X', b'Z', 0];
const REGULAR: [u8; 2] = [b'0', 0];
const LONG_NAME: u8 = b'L';

pub struct File {
    pub path: String,
    pub mode: u32,
    pub data: Vec<u8>,
}

fn field(header: &[u8], start: usize, end: usize) -> String {
    String::from_utf8_lossy(&header[start..end])
        .trim_end_matches(['\0', ' '])
        .trim()
        .to_owned()
}

fn octal(header: &[u8], start: usize, end: usize) -> Result<u64, String> {
    let text = field(header, start, end);

    if text.is_empty() {
        return Ok(0);
    }

    u64::from_str_radix(&text, 8)
        .map_err(|error| format!("Failed to read tar number {text:?}: {error}"))
}

fn ar_members(deb: &[u8]) -> Result<Vec<(String, &[u8])>, String> {
    if !deb.starts_with(AR_MAGIC) {
        return Err("not a Debian package (no ar header)".into());
    }

    let mut members = Vec::new();
    let mut offset = AR_MAGIC.len();

    while offset + AR_HEADER <= deb.len() {
        let header = &deb[offset..offset + AR_HEADER];
        let name = field(header, 0, 16).trim_end_matches('/').to_owned();
        let size: usize = field(header, 48, 58)
            .parse()
            .map_err(|error| format!("Failed to read the size of ar member {name}: {error}"))?;
        let start = offset + AR_HEADER;
        let contents = deb
            .get(start..start + size)
            .ok_or_else(|| format!("ar member {name} runs past the package"))?;
        members.push((name, contents));
        offset = start + size + size % 2;
    }

    Ok(members)
}

fn decompress(name: &str, contents: &[u8]) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();

    let read = if contents.starts_with(&GZIP_MAGIC) {
        GzDecoder::new(contents).read_to_end(&mut data)
    } else if contents.starts_with(&XZ_MAGIC) {
        XzReader::new(contents, true).read_to_end(&mut data)
    } else if name.ends_with(".tar") {
        return Ok(contents.to_vec());
    } else {
        return Err(format!("{name} is not gzip, xz or a plain tar"));
    };

    read.map_err(|error| format!("Failed to decompress {name}: {error}"))?;

    Ok(data)
}

fn entry_name(header: &[u8]) -> String {
    let name = field(header, 0, 100);
    let prefix = field(header, 345, 500);

    if prefix.is_empty() {
        name
    } else {
        format!("{prefix}/{name}")
    }
}

fn tar_files(tar: &[u8]) -> Result<Vec<File>, String> {
    let mut files = Vec::new();
    let mut offset = 0;
    let mut long_name: Option<String> = None;

    while offset + TAR_BLOCK <= tar.len() {
        let header = &tar[offset..offset + TAR_BLOCK];

        if header.iter().all(|byte| *byte == 0) {
            break;
        }

        let size = usize::try_from(octal(header, 124, 136)?).map_err(|error| error.to_string())?;
        let start = offset + TAR_BLOCK;
        let contents = tar
            .get(start..start + size)
            .ok_or("a tar entry runs past the archive")?;
        offset = start + size.next_multiple_of(TAR_BLOCK);
        let kind = header[156];

        if kind == LONG_NAME {
            long_name = Some(field(contents, 0, contents.len()));
            continue;
        }

        let path = long_name.take().unwrap_or_else(|| entry_name(header));

        if REGULAR.contains(&kind) {
            files.push(File {
                path: path.trim_start_matches("./").to_owned(),
                mode: u32::try_from(octal(header, 100, 108)?).unwrap_or(0o644),
                data: contents.to_vec(),
            });
        }
    }

    Ok(files)
}

pub fn data_files(deb: &[u8]) -> Result<Vec<File>, String> {
    let (name, contents) = ar_members(deb)?
        .into_iter()
        .find(|(name, _)| name.starts_with("data.tar"))
        .ok_or("the package has no data.tar member")?;

    tar_files(&decompress(&name, contents)?)
}

pub fn control(deb: &[u8]) -> Result<String, String> {
    let (name, contents) = ar_members(deb)?
        .into_iter()
        .find(|(name, _)| name.starts_with("control.tar"))
        .ok_or("the package has no control.tar member")?;
    let control = tar_files(&decompress(&name, contents)?)?
        .into_iter()
        .find(|file| file.path == "control")
        .ok_or("the package has no control file")?;

    Ok(String::from_utf8_lossy(&control.data).trim_end().to_owned())
}

pub fn control_field(deb: &[u8], key: &str) -> Result<Option<String>, String> {
    let prefix = format!("{key}:");

    Ok(control(deb)?
        .lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .map(|value| value.trim().to_owned()))
}
