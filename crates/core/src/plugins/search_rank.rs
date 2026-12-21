use std::collections::HashMap;
use std::sync::Mutex;

use crate::app::host::{Request, request};

pub use astral_search_rank::{Entry, contains_query, popularity, word_score};
use astral_search_rank::{cosine, document_text, rank_scored};

pub type Embed<'a> = dyn Fn(&[String]) -> Option<Vec<Vec<f32>>> + 'a;

static EMBEDDINGS: Mutex<Option<HashMap<String, Vec<f32>>>> = Mutex::new(None);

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
    if query.trim().is_empty() {
        return (0..entries.len()).collect();
    }

    let documents = entries.iter().map(document_text);
    let texts: Vec<String> = documents.chain([query.trim().to_owned()]).collect();
    let vectors = embeddings(&texts, embed);
    let similarity = |index: usize| {
        vectors.as_ref().map_or(0.0, |vectors| {
            cosine(&vectors[index], &vectors[entries.len()]).max(0.0)
        })
    };

    rank_scored(query, entries, &similarity)
}

pub fn rank(query: &str, entries: &[Entry]) -> Vec<usize> {
    rank_with(query, entries, &platform_embeddings)
}
