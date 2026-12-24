use std::path::{Path, PathBuf};

use astral_tools_build::repo;

const ICONS: [&str; 4] = ["apps", "web", "public", "discord-icons"];
const OUTPUT: [&str; 3] = ["target", "studio", "discord-icons.pack"];
const MAGIC: &[u8; 4] = b"AIP1";
const LARGEST_PACKED: usize = 2048;

pub struct Icon {
    pub name: String,
    pub png: Vec<u8>,
}

pub fn pack(icons: &[Icon]) -> Vec<u8> {
    let mut header = Vec::new();
    header.extend_from_slice(MAGIC);
    header.extend_from_slice(&(icons.len() as u32).to_le_bytes());

    for icon in icons {
        header.extend_from_slice(&(icon.name.len() as u16).to_le_bytes());
        header.extend_from_slice(icon.name.as_bytes());
        header.extend_from_slice(&(icon.png.len() as u32).to_le_bytes());
    }

    icons.iter().fold(header, |mut packed, icon| {
        packed.extend_from_slice(&icon.png);
        packed
    })
}

fn icon_files(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .map_err(|error| format!("Failed to read {}: {error}", folder.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "png"))
        .collect();
    files.sort();
    Ok(files)
}

fn read_icon(path: &Path) -> Result<Icon, String> {
    let name = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| format!("{} has no UTF-8 name", path.display()))?
        .to_owned();
    let png = std::fs::read(path)
        .map_err(|error| format!("Failed to read {}: {error}", path.display()))?;
    Ok(Icon { name, png })
}

fn everyday(icons: Vec<Icon>) -> Vec<Icon> {
    icons
        .into_iter()
        .filter(|icon| icon.png.len() < LARGEST_PACKED)
        .collect()
}

pub fn run() -> Result<(), String> {
    let every = icon_files(&repo::path(&ICONS))?
        .iter()
        .map(|path| read_icon(path))
        .collect::<Result<Vec<_>, _>>()?;
    let total = every.len();
    let icons = everyday(every);

    let output = repo::path(&OUTPUT);

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Failed to create {}: {error}", parent.display()))?;
    }

    std::fs::write(&output, pack(&icons))
        .map_err(|error| format!("Failed to write {}: {error}", output.display()))?;
    println!(
        "packed {} of {total} icons into {}; the studio fetches the larger ones when a screen uses them",
        icons.len(),
        output.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_pictures_stay_out_of_the_pack() {
        let icon = |name: &str, length: usize| Icon {
            name: name.into(),
            png: vec![0; length],
        };
        let packed = everyday(vec![
            icon("small", LARGEST_PACKED - 1),
            icon("large", LARGEST_PACKED),
        ]);

        assert_eq!(packed.len(), 1);
        assert_eq!(packed[0].name, "small");
    }

    #[test]
    fn the_header_names_each_icon_before_the_bytes() {
        let packed = pack(&[
            Icon {
                name: "a".into(),
                png: vec![1, 2],
            },
            Icon {
                name: "bc".into(),
                png: vec![3],
            },
        ]);

        assert_eq!(
            packed,
            [
                b"AIP1".as_slice(),
                &2u32.to_le_bytes(),
                &1u16.to_le_bytes(),
                b"a",
                &2u32.to_le_bytes(),
                &2u16.to_le_bytes(),
                b"bc",
                &1u32.to_le_bytes(),
                &[1, 2, 3],
            ]
            .concat()
        );
    }
}
