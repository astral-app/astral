use std::path::{Path, PathBuf};

use astral_core::lua::{fn_keyword, platform_constants};
use astral_tools_build::{platform_folding, signing};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn lua_files(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            lua_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "lua") {
            found.push(path);
        }
    }
}

fn variants(source: &[u8]) -> Vec<Vec<u8>> {
    if !platform_constants::uses_constants(source) {
        return vec![source.to_vec()];
    }
    platform_constants::PLATFORMS
        .iter()
        .map(|platform| {
            let folded = platform_folding::fold(source, platform);
            platform_constants::with_defines(&folded, platform)
        })
        .collect()
}

fn first_difference(left: &[u8], right: &[u8]) -> usize {
    left.iter()
        .zip(right)
        .position(|(left, right)| left != right)
        .unwrap_or(left.len().min(right.len()))
}

#[test]
fn rust_compiler_matches_c_pluto() {
    let root = workspace_root();
    let mut files = Vec::new();
    lua_files(&root.join("packages/addons"), &mut files);
    lua_files(&root.join("vendor/pluto/testes"), &mut files);
    files.sort();

    let only = std::env::var("PLUTO_ONLY").ok();
    let mut matched = 0;
    let mut unsupported = Vec::new();
    let mut mismatched = Vec::new();

    for path in &files {
        let name = path
            .strip_prefix(&root)
            .unwrap_or(path)
            .display()
            .to_string();
        if only
            .as_ref()
            .is_some_and(|filter| !name.contains(filter.as_str()))
        {
            continue;
        }
        let Ok(source) = std::fs::read(path) else {
            continue;
        };
        for variant in variants(&source) {
            let Ok(expected) = signing::compile_lua_with_c("=corpus", &variant) else {
                continue;
            };
            let desugared = fn_keyword::desugar(&variant);
            let compiled =
                std::panic::catch_unwind(|| astral_pluto::compile(&desugared, "=corpus"));
            let Ok(compiled) = compiled else {
                mismatched.push(format!("{name}: panicked"));
                continue;
            };
            match compiled {
                Ok(actual) if actual == expected => matched += 1,
                Ok(actual) => mismatched.push(format!(
                    "{name}: differs at byte {} (rust {} bytes, c {} bytes)",
                    first_difference(&actual, &expected),
                    actual.len(),
                    expected.len()
                )),
                Err(astral_pluto::Error::Unsupported(feature)) => {
                    unsupported.push(format!("{name}: {feature}"))
                }
                Err(error) => mismatched.push(format!("{name}: {error}")),
            }
        }
    }

    eprintln!("matched {matched}, unsupported {}", unsupported.len());
    for line in &unsupported {
        eprintln!("unsupported {line}");
    }
    assert!(
        mismatched.is_empty(),
        "{} mismatches:\n{}",
        mismatched.len(),
        mismatched.join("\n")
    );
}

#[test]
fn snippet_matches_c_pluto() {
    let Ok(snippet) = std::env::var("PLUTO_SNIPPET") else {
        return;
    };
    let source = snippet.replace("\\n", "\n");
    let expected = signing::compile_lua_with_c("=corpus", source.as_bytes()).unwrap();
    let desugared = fn_keyword::desugar(source.as_bytes());
    let actual = astral_pluto::compile(&desugared, "=corpus").unwrap();
    let hex = |bytes: &[u8]| {
        bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    eprintln!("c    {}", hex(&expected));
    eprintln!("rust {}", hex(&actual));
    assert_eq!(
        actual,
        expected,
        "first difference at {}",
        first_difference(&actual, &expected)
    );
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> u8 {
        self.at += 1;
        self.bytes[self.at - 1]
    }

    fn varint(&mut self) -> u64 {
        let mut value = 0u64;
        loop {
            let byte = self.byte();
            value = (value << 7) | u64::from(byte & 0x7f);
            if byte & 0x80 == 0 {
                return value;
            }
        }
    }

    fn take(&mut self, n: usize) -> Vec<u8> {
        self.at += n;
        self.bytes[self.at - n..self.at].to_vec()
    }

    fn align(&mut self) {
        while !self.at.is_multiple_of(4) {
            self.at += 1;
        }
    }

    fn string(&mut self) -> String {
        let size = self.varint();
        if size == 0 {
            return format!("#{}", self.varint());
        }
        String::from_utf8_lossy(&self.take(size as usize)).into_owned()
    }
}

fn describe(path: &str, reader: &mut Reader, out: &mut Vec<String>) {
    let header = (
        reader.varint(),
        reader.varint(),
        reader.byte(),
        reader.byte(),
        reader.byte(),
    );
    out.push(format!("{path} header {header:?}"));
    let ncode = reader.varint() as usize;
    reader.align();
    for index in 0..ncode {
        let word = u32::from_le_bytes(reader.take(4).try_into().unwrap());
        out.push(format!(
            "{path} code[{index}] op={} a={} k={} b={} c={} raw={word:08x}",
            word & 0x7f,
            (word >> 7) & 0xff,
            (word >> 15) & 1,
            (word >> 16) & 0xff,
            word >> 24
        ));
    }
    let nk = reader.varint();
    for index in 0..nk {
        let tag = reader.byte();
        let value = match tag {
            3 => format!("{}", reader.varint()),
            19 => format!("{:?}", reader.take(8)),
            4 | 20 => reader.string(),
            _ => String::new(),
        };
        out.push(format!("{path} k[{index}] tag={tag} {value}"));
    }
    let nup = reader.varint();
    for index in 0..nup {
        out.push(format!(
            "{path} upvalue[{index}] {:?}",
            (reader.byte(), reader.byte(), reader.byte())
        ));
    }
    let np = reader.varint();
    for index in 0..np {
        describe(&format!("{path}/{index}"), reader, out);
    }
    out.push(format!("{path} source {}", reader.string()));
    let nline = reader.varint() as usize;
    for (index, line) in reader.take(nline).into_iter().enumerate() {
        out.push(format!("{path} lineinfo[{index}] {}", line as i8));
    }
    let nabs = reader.varint() as usize;
    if nabs > 0 {
        reader.align();
        for index in 0..nabs {
            out.push(format!("{path} abslineinfo[{index}] {:?}", reader.take(8)));
        }
    }
    let nloc = reader.varint();
    for index in 0..nloc {
        out.push(format!(
            "{path} locvar[{index}] {} {} {}",
            reader.string(),
            reader.varint(),
            reader.varint()
        ));
    }
    let nupn = reader.varint();
    for index in 0..nupn {
        out.push(format!("{path} upname[{index}] {}", reader.string()));
    }
}

fn listing(bytes: &[u8]) -> Vec<String> {
    let mut reader = Reader { bytes, at: 41 };
    let mut out = Vec::new();
    describe("main", &mut reader, &mut out);
    out
}

#[test]
fn file_listing_matches_c_pluto() {
    let Ok(file) = std::env::var("PLUTO_FILE") else {
        return;
    };
    let source = std::fs::read(workspace_root().join(file)).unwrap();
    for variant in variants(&source) {
        let expected = signing::compile_lua_with_c("=corpus", &variant).unwrap();
        let actual = astral_pluto::compile(&fn_keyword::desugar(&variant), "=corpus").unwrap();
        let (expected, actual) = (listing(&expected), listing(&actual));
        if let Some(index) = expected
            .iter()
            .zip(&actual)
            .position(|(left, right)| left != right)
        {
            for line in &expected[index.saturating_sub(6)..index] {
                eprintln!("     {line}");
            }
            eprintln!("c    {}", expected[index]);
            eprintln!("rust {}", actual[index]);
            panic!("listing differs");
        }
    }
}
