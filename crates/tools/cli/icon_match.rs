use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use resvg::tiny_skia::Pixmap;

use crate::flags::Flags;
use crate::repo;

const GRID: usize = 24;
const VISIBLE_ALPHA: u8 = 16;
const SOLID_ALPHA: u8 = 64;
const DISCORD_PREFIX: &str = "ic_";

#[derive(Clone, PartialEq)]
pub struct ShapeHash {
    cells: Vec<f64>,
}

fn bounds(pixmap: &Pixmap) -> Option<(u32, u32, u32, u32)> {
    let (width, height) = (pixmap.width(), pixmap.height());
    let mut found: Option<(u32, u32, u32, u32)> = None;

    for y in 0..height {
        for x in 0..width {
            if pixmap
                .pixel(x, y)
                .is_some_and(|pixel| pixel.alpha() > VISIBLE_ALPHA)
            {
                found = Some(found.map_or((x, y, x, y), |(left, top, right, bottom)| {
                    (left.min(x), top.min(y), right.max(x), bottom.max(y))
                }));
            }
        }
    }

    found
}

fn normalized(cells: Vec<f64>) -> Vec<f64> {
    let peak = cells.iter().copied().fold(0.0, f64::max);

    if peak <= 0.0 {
        return cells;
    }

    cells.into_iter().map(|cell| cell / peak).collect()
}

fn alpha_at(pixmap: &Pixmap, x: u32, y: u32) -> f64 {
    f64::from(pixmap.pixel(x, y).map_or(0, |pixel| pixel.alpha()))
}

pub fn shape_hash(pixmap: &Pixmap) -> Option<ShapeHash> {
    let (left, top, right, bottom) = bounds(pixmap)?;
    let (width, height) = (right - left + 1, bottom - top + 1);
    let side = f64::from(width.max(height));
    let origin_x = f64::from(left) - (side - f64::from(width)) / 2.0;
    let origin_y = f64::from(top) - (side - f64::from(height)) / 2.0;
    let mut solid = vec![0.0; GRID * GRID];
    let mut tone = vec![0.0; GRID * GRID];
    let mut edges = vec![0.0; GRID * GRID];
    let mut total = vec![0.0; GRID * GRID];

    for y in top..=bottom {
        for x in left..=right {
            let alpha = alpha_at(pixmap, x, y);
            let column = ((f64::from(x) - origin_x) / side * GRID as f64) as usize;
            let row = ((f64::from(y) - origin_y) / side * GRID as f64) as usize;
            let cell = row.min(GRID - 1) * GRID + column.min(GRID - 1);
            let gradient = (alpha - alpha_at(pixmap, x + 1, y)).abs()
                + (alpha - alpha_at(pixmap, x, y + 1)).abs();
            total[cell] += 1.0;
            tone[cell] += alpha;
            edges[cell] += gradient;

            if alpha > f64::from(SOLID_ALPHA) {
                solid[cell] += 1.0;
            }
        }
    }

    let average = |cells: Vec<f64>| -> Vec<f64> {
        cells
            .iter()
            .zip(&total)
            .map(|(sum, count)| if *count > 0.0 { sum / count } else { 0.0 })
            .collect()
    };
    let mut cells = average(solid);
    cells.extend(normalized(average(tone)));
    cells.extend(normalized(average(edges)));

    Some(ShapeHash { cells })
}

pub fn distance(first: &ShapeHash, second: &ShapeHash) -> u32 {
    let difference: f64 = first
        .cells
        .iter()
        .zip(&second.cells)
        .map(|(left, right)| (left - right).abs())
        .sum();

    (difference * 1000.0 / first.cells.len().max(1) as f64).round() as u32
}

fn hash_file(path: &Path) -> Option<ShapeHash> {
    shape_hash(&Pixmap::decode_png(&std::fs::read(path).ok()?).ok()?)
}

fn pngs(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .map_err(|error| format!("Failed to read {}: {error}", folder.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "png"))
        .collect();
    found.sort();

    Ok(found)
}

fn discord_icons() -> Result<Vec<(String, ShapeHash)>, String> {
    let folder = repo::path(&["apps", "web", "public", "discord-icons"]);

    Ok(pngs(&folder)?
        .into_iter()
        .filter_map(|path| {
            let name = path.file_stem()?.to_str()?.to_owned();
            name.starts_with(DISCORD_PREFIX)
                .then(|| hash_file(&path).map(|hash| (name, hash)))
                .flatten()
        })
        .collect())
}

pub fn ranked<'a>(hash: &ShapeHash, candidates: &'a [(String, ShapeHash)]) -> Vec<(&'a str, u32)> {
    let mut scored: Vec<(&str, u32)> = candidates
        .iter()
        .map(|(name, candidate)| (name.as_str(), distance(hash, candidate)))
        .collect();
    scored.sort_by_key(|(name, score)| (*score, *name));

    scored
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("icon-match")
        .string("into", "")
        .string("max-distance", "250")
        .string("top", "3")
        .parse(arguments)?;
    let folder = flags
        .rest
        .first()
        .ok_or("usage: icon-match [--into <icon pack icons folder>] [--max-distance <score>] [--top <n>] <folder of PNGs>")?;
    let max_distance: u32 = flags
        .get("max-distance")
        .parse()
        .map_err(|_| "--max-distance takes a number of bits".to_owned())?;
    let top: usize = flags
        .get("top")
        .parse()
        .map_err(|_| "--top takes a number of candidates".to_owned())?;
    let candidates = discord_icons()?;
    let mut claimed: BTreeMap<String, (u32, PathBuf)> = BTreeMap::new();

    for path in pngs(Path::new(folder))? {
        let Some(hash) = hash_file(&path) else {
            println!("{}: no visible pixels", path.display());
            continue;
        };

        let ranking = ranked(&hash, &candidates);
        let Some(&(name, score)) = ranking.first() else {
            continue;
        };

        if score > max_distance {
            println!("{}: no match (closest {name} at {score})", path.display());
            continue;
        }

        let alternatives: Vec<String> = ranking
            .iter()
            .skip(1)
            .take(top.saturating_sub(1))
            .map(|(name, score)| format!("{name} ({score})"))
            .collect();
        println!(
            "{} -> {name} ({score}){}",
            path.display(),
            if alternatives.is_empty() {
                String::new()
            } else {
                format!(", or {}", alternatives.join(", "))
            }
        );

        if claimed.get(name).is_none_or(|(best, _)| score < *best) {
            claimed.insert(name.to_owned(), (score, path));
        }
    }

    let into = flags.get("into");

    if into.is_empty() {
        return Ok(());
    }

    std::fs::create_dir_all(&into).map_err(|error| format!("Failed to create {into}: {error}"))?;

    for (name, (_, source)) in &claimed {
        let target = Path::new(&into).join(format!("{name}@3x.png"));
        std::fs::copy(source, &target).map_err(|error| {
            format!(
                "Failed to copy {} to {}: {error}",
                source.display(),
                target.display()
            )
        })?;
    }

    println!("copied {} icons into {into}", claimed.len());

    Ok(())
}
