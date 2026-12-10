use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub label: String,
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub from: u64,
    pub to: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CapturedScreen {
    pub properties: Vec<Option<String>>,
    pub batches: Vec<Vec<u8>>,
    pub flow: Vec<Transition>,
}

pub fn encode(screen: &CapturedScreen) -> Result<Vec<u8>, String> {
    postcard::to_stdvec(screen)
        .map_err(|error| format!("Failed to encode the captured screen: {error}"))
}

pub fn decode(bytes: &[u8]) -> Result<CapturedScreen, String> {
    postcard::from_bytes(bytes)
        .map_err(|error| format!("Failed to decode the captured screen: {error}"))
}
