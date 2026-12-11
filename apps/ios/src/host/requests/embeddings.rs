use std::sync::OnceLock;

use astral_core::app::host::Reply;
use objc2::msg_send;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject};
use objc2_foundation::{NSArray, NSNumber, NSString};

const ENGLISH: &str = "en";

struct Embedding(Option<Retained<AnyObject>>);

unsafe impl Send for Embedding {}
unsafe impl Sync for Embedding {}

static SENTENCE_EMBEDDING: OnceLock<Embedding> = OnceLock::new();

fn load_sentence_embedding() -> Embedding {
    unsafe {
        libc::dlopen(
            c"/System/Library/Frameworks/NaturalLanguage.framework/NaturalLanguage".as_ptr(),
            libc::RTLD_LAZY,
        )
    };

    let Some(class) = AnyClass::get(c"NLEmbedding") else {
        return Embedding(None);
    };

    let language = NSString::from_str(ENGLISH);

    Embedding(unsafe { msg_send![class, sentenceEmbeddingForLanguage: &*language] })
}

fn vector(embedding: &AnyObject, text: &str, dimension: usize) -> Vec<f32> {
    let text = NSString::from_str(text);
    let values: Option<Retained<NSArray<NSNumber>>> =
        unsafe { msg_send![embedding, vectorForString: &*text] };

    values
        .filter(|values| values.count() == dimension)
        .map_or_else(
            || vec![0.0; dimension],
            |values| values.iter().map(|value| value.as_f64() as f32).collect(),
        )
}

pub(super) fn text_embeddings(texts: &[String]) -> Reply {
    let Some(embedding) = SENTENCE_EMBEDDING
        .get_or_init(load_sentence_embedding)
        .0
        .as_deref()
    else {
        return Reply::Unsupported;
    };

    let dimension: usize = unsafe { msg_send![embedding, dimension] };

    if dimension == 0 {
        return Reply::Unsupported;
    }

    let bytes = autoreleasepool(|_| {
        texts
            .iter()
            .flat_map(|text| vector(embedding, text, dimension))
            .flat_map(f32::to_le_bytes)
            .collect()
    });

    Reply::Bytes(Some(bytes))
}
