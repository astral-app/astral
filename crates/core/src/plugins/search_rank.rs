use std::collections::HashMap;
use std::sync::Mutex;

use crate::app::host::{Request, request};

const STOP_WORDS: [&str; 34] = [
    "a", "an", "and", "are", "as", "at", "be", "by", "can", "do", "for", "from", "how", "i", "in",
    "into", "is", "it", "me", "my", "of", "on", "or", "out", "so", "that", "the", "their", "them",
    "this", "to", "want", "with", "you",
];
const SUFFIXES: [&str; 8] = ["ings", "ing", "ers", "er", "ed", "es", "ion", "s"];
const MINIMUM_STEM: usize = 3;
const FLOOR: f32 = 0.55;
const BEST_MARGIN: f32 = 0.2;
const POPULARITY_WEIGHT: f32 = 0.25;
const INSTALLS_FOR_FULL_SCORE: f32 = 100_000.0;
const PRIOR_RATING: f32 = 3.5;
const PRIOR_REVIEWS: f32 = 5.0;
const INSTALL_SHARE: f32 = 0.6;

pub struct Entry<'a> {
    pub name: &'a str,
    pub id: &'a str,
    pub description: &'a str,
    pub authors: &'a str,
    pub popularity: f32,
}

pub fn popularity(installs: u64, rating: Option<(f64, u64)>) -> f32 {
    let installs = ((1.0 + installs as f32).ln() / (1.0 + INSTALLS_FOR_FULL_SCORE).ln()).min(1.0);
    let (average, count) = rating.map_or((0.0, 0.0), |(average, count)| {
        (average as f32, count as f32)
    });
    let smoothed = (average * count + PRIOR_RATING * PRIOR_REVIEWS) / (count + PRIOR_REVIEWS);
    let rating = ((smoothed - 1.0) / 4.0).clamp(0.0, 1.0);

    INSTALL_SHARE * installs + (1.0 - INSTALL_SHARE) * rating
}

pub type Embed<'a> = dyn Fn(&[String]) -> Option<Vec<Vec<f32>>> + 'a;

static EMBEDDINGS: Mutex<Option<HashMap<String, Vec<f32>>>> = Mutex::new(None);

fn stem(word: &str) -> &str {
    SUFFIXES
        .iter()
        .find_map(|suffix| {
            word.strip_suffix(suffix)
                .filter(|stem| stem.len() >= MINIMUM_STEM)
        })
        .unwrap_or(word)
}

fn words(text: &str) -> Vec<String> {
    text.split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .filter(|word| !STOP_WORDS.contains(&word.as_str()))
        .collect()
}

fn word_matches(query: &str, document: &str) -> bool {
    let (query, document) = (stem(query), stem(document));

    document.starts_with(query) || (document.len() >= MINIMUM_STEM && query.starts_with(document))
}

fn document_words(entry: &Entry) -> Vec<String> {
    words(&format!(
        "{} {} {}",
        entry.name, entry.id, entry.description
    ))
}

fn mentions(document: &[String], word: &str) -> bool {
    document
        .iter()
        .any(|candidate| word_matches(word, candidate))
}

fn weighted_word_score(wanted: &[(String, f32)], document: &[String]) -> f32 {
    let total: f32 = wanted.iter().map(|(_, weight)| weight).sum();
    let matched: f32 = wanted
        .iter()
        .filter(|(word, _)| mentions(document, word))
        .map(|(_, weight)| weight)
        .sum();

    if total == 0.0 { 0.0 } else { matched / total }
}

pub fn word_score(query: &str, entry: &Entry) -> f32 {
    let wanted: Vec<(String, f32)> = words(query).into_iter().map(|word| (word, 1.0)).collect();

    weighted_word_score(&wanted, &document_words(entry))
}

fn rarity_weights(query: &str, documents: &[Vec<String>]) -> Vec<(String, f32)> {
    let count = documents.len() as f32;

    words(query)
        .into_iter()
        .map(|word| {
            let frequency = documents
                .iter()
                .filter(|document| mentions(document, &word))
                .count() as f32;
            let weight = (1.0 + count / (1.0 + frequency)).ln();

            (word, weight)
        })
        .collect()
}

pub fn contains_query(query: &str, entry: &Entry) -> bool {
    let needle = query.trim().to_lowercase();

    [entry.name, entry.description, entry.authors, entry.id]
        .iter()
        .any(|field| field.to_lowercase().contains(&needle))
}

fn cosine(left: &[f32], right: &[f32]) -> f32 {
    let dot: f32 = left
        .iter()
        .zip(right)
        .map(|(first, second)| first * second)
        .sum();
    let length = |vector: &[f32]| vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    let norms = length(left) * length(right);

    if norms == 0.0 { 0.0 } else { dot / norms }
}

fn decode_vectors(bytes: &[u8], count: usize) -> Option<Vec<Vec<f32>>> {
    let floats: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| f32::from_le_bytes(*chunk))
        .collect();
    let dimension = floats.len().checked_div(count)?;

    (dimension > 0 && dimension * count == floats.len())
        .then(|| floats.chunks(dimension).map(<[f32]>::to_vec).collect())
}

fn platform_embeddings(texts: &[String]) -> Option<Vec<Vec<f32>>> {
    let bytes = request(Request::TextEmbeddings { texts }).into_bytes()?;

    decode_vectors(&bytes, texts.len())
}

fn document_text(entry: &Entry) -> String {
    format!("{}. {}", entry.name, entry.description)
}

fn embeddings(texts: &[String], embed: &Embed) -> Option<Vec<Vec<f32>>> {
    let mut cache = EMBEDDINGS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let cache = cache.get_or_insert_with(HashMap::new);
    let missing: Vec<String> = texts
        .iter()
        .filter(|text| !cache.contains_key(*text))
        .cloned()
        .collect();

    if !missing.is_empty() {
        let vectors = embed(&missing)?;
        cache.extend(missing.into_iter().zip(vectors));
    }

    texts.iter().map(|text| cache.get(text).cloned()).collect()
}

pub fn rank_with(query: &str, entries: &[Entry], embed: &Embed) -> Vec<usize> {
    let query = query.trim();

    if query.is_empty() {
        return (0..entries.len()).collect();
    }

    let documents = entries.iter().map(document_text);
    let texts: Vec<String> = documents.chain([query.to_owned()]).collect();
    let vectors = embeddings(&texts, embed);
    let similarity = |index: usize| {
        vectors.as_ref().map_or(0.0, |vectors| {
            cosine(&vectors[index], &vectors[entries.len()]).max(0.0)
        })
    };
    let documents: Vec<Vec<String>> = entries.iter().map(document_words).collect();
    let wanted = rarity_weights(query, &documents);
    let mut scored: Vec<(usize, bool, f32)> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            (
                index,
                contains_query(query, entry),
                weighted_word_score(&wanted, &documents[index]) + similarity(index),
            )
        })
        .collect();
    let best = scored
        .iter()
        .map(|(_, _, score)| *score)
        .fold(0.0, f32::max);
    let threshold = FLOOR.max(best - BEST_MARGIN);

    scored.retain(|(_, contained, score)| *contained || *score >= threshold);

    for (index, _, score) in &mut scored {
        *score += POPULARITY_WEIGHT * entries[*index].popularity;
    }

    scored.sort_by(|left, right| {
        right
            .1
            .cmp(&left.1)
            .then(right.2.total_cmp(&left.2))
            .then(left.0.cmp(&right.0))
    });

    scored.into_iter().map(|(index, _, _)| index).collect()
}

pub fn rank(query: &str, entries: &[Entry]) -> Vec<usize> {
    rank_with(query, entries, &platform_embeddings)
}
