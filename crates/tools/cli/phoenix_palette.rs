use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use crate::flags::Flags;
use crate::repo;

pub type Rgba = [u8; 4];
pub type Themes = BTreeMap<String, Vec<Rgba>>;

const MIN_TABLE: usize = 200;
const MAX_SHRINK: usize = 32;
const MAX_GROWTH: usize = 256;
const MIN_COPIES: usize = 3;
const MAX_EMPTY_SHARE: usize = 4;
const QUAD: usize = 16;
const ALPHA: usize = 3;
const OUTPUT: [&str; 4] = ["docs", "themes", "palettes", "phoenix-tokens.toml"];
const IPA_BINARY: &str = "PhoenixFatClient.framework/PhoenixFatClient";
const APK_BINARY: &str = "lib/arm64-v8a/libapp.so";
const UNNAMED: &str = "UNNAMED_";

pub struct Reference {
    pub names: Vec<String>,
    pub themes: Themes,
}

pub struct Extracted {
    pub names: Vec<String>,
    pub themes: Themes,
    pub unnamed: usize,
}

fn channel(value: f32, exact: bool) -> Option<u8> {
    let scaled = value * 255.0;
    let rounded = scaled.round();

    ((0.0..=255.0).contains(&rounded) && (!exact || (scaled - rounded).abs() < 0.01))
        .then_some(rounded as u8)
}

pub fn quad(data: &[u8], offset: usize) -> Option<Rgba> {
    let bytes = data.get(offset..offset + QUAD)?;
    let mut color = [0u8; 4];

    for (index, chunk) in bytes.as_chunks::<4>().0.iter().enumerate() {
        let value = f32::from_le_bytes(*chunk);
        color[index] = channel(value, index < ALPHA).filter(|_| value.is_finite())?;
    }

    Some(color)
}

pub fn runs(data: &[u8]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();

    for phase in (0..QUAD).step_by(4) {
        let mut start = None;
        let mut offset = phase;

        while offset + QUAD <= data.len() {
            match (quad(data, offset).is_some(), start) {
                (true, None) => start = Some(offset),
                (false, Some(first)) => {
                    found.push((first, (offset - first) / QUAD));
                    start = None;
                }
                _ => {}
            }

            offset += QUAD;
        }

        if let Some(first) = start {
            found.push((first, (offset - first) / QUAD));
        }
    }

    found.retain(|(start, count)| {
        let empty = (0..*count)
            .filter(|index| quad(data, start + index * QUAD) == Some([0; 4]))
            .count();
        *count >= MIN_TABLE && empty * MAX_EMPTY_SHARE < *count
    });
    found.sort_unstable();

    found
}

pub fn table_size(found: &[(usize, usize)], known: usize) -> Option<usize> {
    let smallest = known.saturating_sub(MAX_SHRINK).max(MIN_TABLE);

    (smallest..=known + MAX_GROWTH)
        .map(|size| {
            let tables: usize = found
                .iter()
                .filter(|(_, count)| count % size == 0)
                .map(|(_, count)| count / size)
                .sum();
            (tables, std::cmp::Reverse(size))
        })
        .filter(|(tables, _)| *tables >= MIN_COPIES)
        .max()
        .map(|(_, std::cmp::Reverse(size))| size)
}

pub fn tables(data: &[u8], known: usize) -> Result<Vec<Vec<Rgba>>, String> {
    let found = runs(data);
    let size = table_size(&found, known).ok_or("no colour tables in the binary")?;
    let mut blocks: Vec<Vec<Rgba>> = Vec::new();

    for (start, count) in found.into_iter().filter(|(_, count)| count % size == 0) {
        for block in 0..count / size {
            let colors: Vec<Rgba> = (0..size)
                .filter_map(|index| quad(data, start + (block * size + index) * QUAD))
                .collect();

            if !blocks.contains(&colors) {
                blocks.push(colors);
            }
        }
    }

    Ok(blocks)
}

fn splits(count: usize, smallest: usize, largest: usize) -> Vec<(usize, usize)> {
    (MIN_COPIES..=count / smallest)
        .flat_map(|copies| {
            (0..=count - copies * smallest)
                .filter(move |lead| (count - lead).is_multiple_of(copies))
                .map(move |lead| (lead, (count - lead) / copies))
                .filter(move |(_, size)| *size <= largest)
        })
        .collect()
}

fn block_at(data: &[u8], start: usize, size: usize) -> Vec<Rgba> {
    (0..size)
        .filter_map(|index| quad(data, start + index * QUAD))
        .collect()
}

fn in_place(block: &[Rgba], reference: &Reference) -> usize {
    reference
        .themes
        .values()
        .map(|colors| {
            colors
                .iter()
                .zip(block)
                .filter(|(wanted, found)| wanted == found)
                .count()
        })
        .max()
        .unwrap_or(0)
}

pub fn aligned_tables(data: &[u8], reference: &Reference) -> Result<Vec<Vec<Rgba>>, String> {
    let known = reference.names.len();
    let smallest = known.saturating_sub(MAX_SHRINK).max(MIN_TABLE);
    let mut blocks: Vec<Vec<Rgba>> = Vec::new();

    for (start, count) in runs(data) {
        let best = splits(count, smallest, known + MAX_GROWTH)
            .into_iter()
            .map(|(lead, size)| {
                let split: Vec<Vec<Rgba>> = (0..(count - lead) / size)
                    .map(|copy| block_at(data, start + (lead + copy * size) * QUAD, size))
                    .collect();
                let score: usize = split.iter().map(|block| in_place(block, reference)).sum();
                (score, std::cmp::Reverse(lead), split)
            })
            .max_by_key(|(score, lead, _)| (*score, *lead));

        for block in best.map(|(_, _, split)| split).unwrap_or_default() {
            if !blocks.contains(&block) {
                blocks.push(block);
            }
        }
    }

    if blocks.is_empty() {
        return Err("no colour tables in the binary".into());
    }

    Ok(blocks)
}

pub fn matches<T: PartialEq>(reference: &[T], block: &[T]) -> Vec<(usize, usize)> {
    let (rows, columns) = (reference.len(), block.len());
    let mut lengths = vec![vec![0u16; columns + 1]; rows + 1];

    for row in (0..rows).rev() {
        for column in (0..columns).rev() {
            lengths[row][column] = if reference[row] == block[column] {
                lengths[row + 1][column + 1] + 1
            } else {
                lengths[row + 1][column].max(lengths[row][column + 1])
            };
        }
    }

    let (mut row, mut column, mut pairs) = (0, 0, Vec::new());

    while row < rows && column < columns {
        if reference[row] == block[column] {
            pairs.push((row, column));
            row += 1;
            column += 1;
        } else if lengths[row + 1][column] >= lengths[row][column + 1] {
            row += 1;
        } else {
            column += 1;
        }
    }

    pairs
}

fn carry(names: &mut [String], index: usize, name: &str) {
    if !name.starts_with(UNNAMED) {
        names[index] = name.to_owned();
    }
}

pub fn carried_names(reference: &[String], pairs: &[(usize, usize)], size: usize) -> Vec<String> {
    let mut names: Vec<String> = (0..size).map(|index| format!("{UNNAMED}{index}")).collect();
    let mut previous = (0, 0);

    for &(row, column) in pairs
        .iter()
        .chain(std::iter::once(&(reference.len(), size)))
    {
        let gap = (row - previous.0).min(column - previous.1);

        for offset in 0..gap {
            carry(
                &mut names,
                previous.1 + offset,
                &reference[previous.0 + offset],
            );
        }

        if column < size {
            carry(&mut names, column, &reference[row]);
        }

        previous = (row + 1, column + 1);
    }

    names
}

pub fn extract(blocks: &[Vec<Rgba>], reference: &Reference) -> Result<Extracted, String> {
    let mut themes = Themes::new();
    let mut taken: BTreeMap<String, usize> = BTreeMap::new();

    for (index, block) in blocks.iter().enumerate() {
        let (score, theme) = reference
            .themes
            .iter()
            .map(|(theme, colors)| (matches(colors, block).len(), theme.clone()))
            .max()
            .ok_or("the reference has no themes")?;

        if score * 2 < reference.names.len() {
            continue;
        }

        let name = match taken.get(&theme) {
            Some(&best) if best >= score => format!("theme_{index}"),
            _ => theme,
        };
        taken.insert(name.clone(), score);
        themes.insert(name, block.clone());
    }

    let dark = themes
        .get("dark")
        .ok_or("no table matched the dark theme")?;
    let shared: Vec<&String> = reference
        .themes
        .keys()
        .filter(|theme| themes.contains_key(*theme))
        .collect();
    let rows = |source: &Themes, size: usize| -> Vec<Vec<Rgba>> {
        (0..size)
            .map(|index| shared.iter().map(|theme| source[*theme][index]).collect())
            .collect()
    };
    let pairs = matches(
        &rows(&reference.themes, reference.names.len()),
        &rows(&themes, dark.len()),
    );
    let names = carried_names(&reference.names, &pairs, dark.len());
    let unnamed = names
        .iter()
        .filter(|name| name.starts_with(UNNAMED))
        .count();

    Ok(Extracted {
        names,
        themes,
        unnamed,
    })
}

pub fn hex(color: Rgba) -> String {
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        color[0], color[1], color[2], color[3]
    )
}

fn parse_hex(text: &str) -> Option<Rgba> {
    let digits = text.trim_start_matches('#');
    let byte = |index: usize| u8::from_str_radix(digits.get(index..index + 2)?, 16).ok();

    match digits.len() {
        6 => Some([byte(0)?, byte(2)?, byte(4)?, 255]),
        8 => Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => None,
    }
}

pub fn render(extracted: &Extracted, origin: &str) -> String {
    let themes: Vec<&String> = extracted.themes.keys().collect();
    let mut output =
        format!("name = \"Phoenix semantic colours\"\nsource = {origin:?}\nthemes = {themes:?}\n");
    let mut order: Vec<usize> = (0..extracted.names.len()).collect();
    order.sort_by_key(|index| &extracted.names[*index]);

    for index in order {
        output.push_str(&format!("\n[colors.{}]\n", extracted.names[index]));
        output.push_str(&format!("index = {index}\n"));

        for (theme, colors) in &extracted.themes {
            output.push_str(&format!("{theme} = \"{}\"\n", hex(colors[index])));
        }
    }

    output
}

pub fn read_previous(text: &str) -> Option<Reference> {
    let document: toml::Value = toml::from_str(text).ok()?;
    let colors = document.get("colors")?.as_table()?;
    let mut entries: Vec<(usize, &String, &toml::Value)> = colors
        .iter()
        .filter_map(|(name, entry)| {
            Some((
                usize::try_from(entry.get("index")?.as_integer()?).ok()?,
                name,
                entry,
            ))
        })
        .collect();
    entries.sort_by_key(|(index, _, _)| *index);
    let mut themes = Themes::new();

    for theme in document
        .get("themes")?
        .as_array()?
        .iter()
        .filter_map(toml::Value::as_str)
    {
        let colors = entries
            .iter()
            .map(|(_, _, entry)| parse_hex(entry.get(theme)?.as_str()?))
            .collect::<Option<Vec<Rgba>>>()?;
        themes.insert(theme.to_owned(), colors);
    }

    Some(Reference {
        names: entries
            .into_iter()
            .map(|(_, name, _)| name.clone())
            .collect(),
        themes,
    })
}

pub fn from_javascript_tables(semantic: &str, raw: &str) -> Option<Reference> {
    let semantic: toml::Value = toml::from_str(semantic).ok()?;
    let raw: toml::Value = toml::from_str(raw).ok()?;
    let raw = raw.get("colors")?.as_table()?;
    let colors = semantic.get("colors")?.as_table()?;
    let names: Vec<String> = colors.keys().cloned().collect();
    let mut themes = Themes::new();

    for theme in ["ash", "dark", "light", "onyx"] {
        let values = names
            .iter()
            .map(|name| {
                let pair = colors.get(name)?.get(theme)?.as_array()?;
                let base = parse_hex(raw.get(pair.first()?.as_str()?)?.as_str()?)?;
                let opacity = pair
                    .get(1)?
                    .as_float()
                    .or_else(|| pair.get(1)?.as_integer().map(|value| value as f64))?;
                let own_alpha = raw
                    .get(pair.first()?.as_str()?)?
                    .as_str()?
                    .trim_start_matches('#')
                    .len()
                    == 8;
                let alpha = if own_alpha {
                    base[3]
                } else {
                    (opacity * 255.0).round() as u8
                };
                Some([base[0], base[1], base[2], alpha])
            })
            .collect::<Option<Vec<Rgba>>>()?;
        themes.insert(theme.to_owned(), values);
    }

    Some(Reference { names, themes })
}

pub fn binary(path: &Path) -> Result<Vec<u8>, String> {
    let name = path.to_string_lossy();
    let wanted = if name.ends_with(".ipa") {
        IPA_BINARY
    } else if name.ends_with(".apk") {
        APK_BINARY
    } else {
        return std::fs::read(path).map_err(|error| format!("{name}: {error}"));
    };
    let file = std::fs::File::open(path).map_err(|error| format!("{name}: {error}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| format!("{name}: {error}"))?;
    let entry = archive
        .file_names()
        .filter_map(Result::ok)
        .find(|entry| entry.ends_with(wanted))
        .map(std::borrow::Cow::into_owned)
        .ok_or_else(|| format!("{name} has no {wanted}"))?;
    let mut contents = Vec::new();
    archive
        .by_name(&entry)
        .map_err(|error| error.to_string())?
        .read_to_end(&mut contents)
        .map_err(|error| error.to_string())?;

    Ok(contents)
}

fn reference(output: &Path) -> Result<Reference, String> {
    if let Some(previous) = std::fs::read_to_string(output)
        .ok()
        .as_deref()
        .and_then(read_previous)
    {
        return Ok(previous);
    }

    let palettes = |file: &str| repo::text(&repo::path(&["docs", "themes", "palettes", file]));
    let read =
        |file: &str| std::fs::read_to_string(palettes(file)).map_err(|error| error.to_string());

    from_javascript_tables(&read("discord-semantic.toml")?, &read("discord-raw.toml")?)
        .ok_or_else(|| "could not read the bundled palettes to name the first extraction".into())
}

fn compare(first: &Extracted, second: &Extracted) -> Vec<String> {
    let mut differences = Vec::new();

    if first.names.len() != second.names.len() {
        differences.push(format!(
            "{} tokens against {}",
            first.names.len(),
            second.names.len()
        ));
    }

    for (theme, colors) in &first.themes {
        match second.themes.get(theme) {
            Some(other) if other == colors => {}
            Some(_) => differences.push(format!("{theme} differs")),
            None => differences.push(format!("{theme} is missing")),
        }
    }

    differences
}

pub fn recorded() -> Result<Reference, String> {
    reference(&repo::path(&OUTPUT))
}

pub fn extract_like_recorded(binary: &[u8]) -> Result<Extracted, String> {
    let reference = recorded()?;

    extract(&aligned_tables(binary, &reference)?, &reference)
}

pub fn android_output(output: &Path) -> std::path::PathBuf {
    let stem = output
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("phoenix-tokens");

    output.with_file_name(format!("{stem}-android.toml"))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let default = repo::text(&repo::path(&OUTPUT));
    let flags = Flags::new("palette phoenix")
        .string("apk", "")
        .string("ipa", "")
        .string("origin", "")
        .string("output", &default)
        .parse(arguments)?;
    let output = std::path::PathBuf::from(flags.get("output"));
    let reference = reference(&output)?;
    let mut extracted = Vec::new();

    for flag in ["ipa", "apk"] {
        let path = flags.get(flag);

        if !path.is_empty() {
            let blocks = aligned_tables(&binary(Path::new(&path))?, &reference)?;
            extracted.push((flag, extract(&blocks, &reference)?));
        }
    }

    let Some((_, first)) = extracted.first() else {
        return Err("usage: astral palette phoenix --ipa <Discord.ipa> [--apk <split with libapp.so>] [--origin <description>] [--output <toml>]".into());
    };

    if let Some((_, second)) = extracted.get(1) {
        for difference in compare(first, second) {
            println!("note: Android differs from iOS: {difference}");
        }
    }

    for (flag, tokens) in &extracted {
        let path = if *flag == "apk" {
            android_output(&output)
        } else {
            output.clone()
        };

        std::fs::write(&path, render(tokens, &flags.get("origin")))
            .map_err(|error| format!("Failed to write {}: {error}", path.display()))?;
        println!(
            "wrote {} tokens in {} themes ({}) to {}; {} unnamed",
            tokens.names.len(),
            tokens.themes.len(),
            tokens.themes.keys().cloned().collect::<Vec<_>>().join(", "),
            path.display(),
            tokens.unnamed
        );
    }

    Ok(())
}
