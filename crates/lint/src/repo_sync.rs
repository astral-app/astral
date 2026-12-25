use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

#[derive(Debug, Deserialize)]
pub struct SyncState {
    /// The remote's blob id after the last sync.
    pub base: Option<String>,
    /// The blob id of the local text after the last sync, when it is not the remote's.
    pub synced: Option<String>,
    pub local: String,
    pub remote: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SyncStep {
    Same,
    Pull,
    Push,
    Conflict,
}

pub fn blob_id(text: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(format!("blob {}\0", text.len()).as_bytes());
    hasher.update(text.as_bytes());

    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn plan(state: &SyncState) -> SyncStep {
    let local = blob_id(&state.local);

    let Some(remote) = state.remote.as_deref() else {
        return SyncStep::Push;
    };

    if remote == local {
        return SyncStep::Same;
    }

    let Some(base) = state.base.as_deref() else {
        return SyncStep::Conflict;
    };

    let edited = local != state.synced.as_deref().unwrap_or(base);

    match (edited, remote != base) {
        (false, false) => SyncStep::Same,
        (true, false) => SyncStep::Push,
        (false, true) => SyncStep::Pull,
        (true, true) => SyncStep::Conflict,
    }
}
