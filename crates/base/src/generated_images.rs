use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};

pub const NAME_PREFIX: &str = "astral_image_";
pub const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
const MAX_IMAGES: usize = 64;
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
const NAME_DIGITS: usize = 16;

type Image = (String, Arc<Vec<u8>>);

static IMAGES: Mutex<VecDeque<Image>> = Mutex::new(VecDeque::new());
static FRESH: Mutex<Vec<Image>> = Mutex::new(Vec::new());

pub fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(&PNG_SIGNATURE)
}

pub fn name_of(png: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    png.hash(&mut hasher);

    format!("{NAME_PREFIX}{:0NAME_DIGITS$x}", hasher.finish())
}

pub fn is_name(name: &str) -> bool {
    name.strip_prefix(NAME_PREFIX).is_some_and(|digits| {
        digits.len() == NAME_DIGITS && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

pub fn register(png: Vec<u8>) -> String {
    let name = name_of(&png);
    let mut images = IMAGES.lock().unwrap_or_else(PoisonError::into_inner);

    if let Some(index) = images.iter().position(|(known, _)| *known == name) {
        if let Some(found) = images.remove(index) {
            images.push_back(found);
        }

        return name;
    }

    let image = (name.clone(), Arc::new(png));

    if images.len() >= MAX_IMAGES {
        images.pop_front();
    }

    images.push_back(image.clone());
    FRESH
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(image);

    name
}

pub fn image(name: &str) -> Option<Arc<Vec<u8>>> {
    IMAGES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(known, _)| known == name)
        .map(|(_, png)| png.clone())
}

pub fn take_fresh() -> Vec<(String, Arc<Vec<u8>>)> {
    std::mem::take(&mut *FRESH.lock().unwrap_or_else(PoisonError::into_inner))
}
