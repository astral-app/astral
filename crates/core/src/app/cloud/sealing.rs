//! Locks what syncs with a key only the user's own devices have, so the astral cloud stores what it cannot read.

use std::sync::{Mutex, PoisonError};

use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::hkdf::{HKDF_SHA256, Salt};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::json;

use astral_sync_format::{Document, MAX_SEALED_BYTES, Put, State, URL_MAX_LENGTH, strip};

use super::api::ApiError;
use super::local;
use crate::app::host::{self, Request};
use crate::support::base64::{decode_base64, encode_base64};
use crate::support::crypto::sha256;
use crate::support::translations::tr;

const SECRET_BYTES: usize = 16;
const CHECK_BYTES: usize = 2;
const CODE_BITS: usize = 5;
const GROUP: usize = 4;
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const CODE_LENGTH: usize = ((SECRET_BYTES + CHECK_BYTES) * 8).div_ceil(CODE_BITS);
const PURPOSE: &[u8] = b"astral-sync-1";
const PADDED_TO: usize = 4096;
const FORMAT: u32 = 1;
const KEYS_BUCKET: &str = "astral::sync-keys";

static KNOWN: Mutex<Option<(String, Option<Key>)>> = Mutex::new(None);

/// The secret behind a user's recovery code.
#[derive(Clone, PartialEq, Eq)]
pub struct Key([u8; SECRET_BYTES]);

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The key belongs to other data, or the data was changed on its way.
    WrongKey,
    /// A newer astral wrote the data.
    TooNew,
    /// The data is sealed and this device has no key.
    NoKey,
    /// This device has a key, but the data is readable.
    NotSealed,
}

#[derive(Serialize)]
struct Written<'a> {
    format: u32,
    document: &'a Document,
}

#[derive(Deserialize)]
struct Format {
    format: u32,
}

#[derive(Deserialize)]
struct Contents {
    document: Document,
}

fn check(secret: &[u8]) -> [u8; CHECK_BYTES] {
    let digest = sha256(secret);

    [digest[0], digest[1]]
}

fn bits(bytes: &[u8]) -> impl Iterator<Item = u8> {
    bytes
        .iter()
        .flat_map(|byte| (0..8).rev().map(move |bit| byte >> bit & 1))
}

fn digit(character: char) -> Option<u8> {
    let character = match character.to_ascii_uppercase() {
        'O' => '0',
        'I' | 'L' => '1',
        other => other,
    };

    ALPHABET
        .iter()
        .position(|known| char::from(*known) == character)
        .and_then(|position| u8::try_from(position).ok())
}

impl Key {
    pub fn random() -> Option<Key> {
        let mut secret = [0; SECRET_BYTES];
        SystemRandom::new().fill(&mut secret).ok()?;

        Some(Key(secret))
    }

    /// The recovery code: the secret and a check for typing mistakes, in letters that are hard to mix up.
    pub fn code(&self) -> String {
        let bytes = [self.0.as_slice(), &check(&self.0)].concat();
        let bits: Vec<u8> = bits(&bytes).collect();
        let characters: Vec<char> = bits
            .chunks(CODE_BITS)
            .map(|chunk| {
                let value = (0..CODE_BITS).fold(0, |value, index| {
                    value << 1 | usize::from(chunk.get(index).copied().unwrap_or_default())
                });
                char::from(ALPHABET[value])
            })
            .collect();

        characters
            .chunks(GROUP)
            .map(|group| group.iter().collect::<String>())
            .collect::<Vec<_>>()
            .join("-")
    }

    pub fn parse(code: &str) -> Option<Key> {
        let digits = code
            .chars()
            .filter(|character| !character.is_whitespace() && *character != '-')
            .map(digit)
            .collect::<Option<Vec<u8>>>()?;

        if digits.len() != CODE_LENGTH {
            return None;
        }

        let bits: Vec<u8> = digits
            .iter()
            .flat_map(|value| (0..CODE_BITS).rev().map(move |bit| value >> bit & 1))
            .collect();
        let bytes: Vec<u8> = bits
            .as_chunks::<8>()
            .0
            .iter()
            .map(|byte| byte.iter().fold(0, |value, bit| value << 1 | bit))
            .collect();
        let (secret, checked) = bytes.split_at_checked(SECRET_BYTES)?;

        (check(secret) == *checked)
            .then(|| secret.try_into().ok().map(Key))
            .flatten()
    }

    fn cipher(&self, account: &str) -> Option<LessSafeKey> {
        let pseudorandom = Salt::new(HKDF_SHA256, account.as_bytes()).extract(&self.0);
        let mut bytes = [0; 32];
        pseudorandom
            .expand(&[PURPOSE], HKDF_SHA256)
            .and_then(|expanded| expanded.fill(&mut bytes))
            .ok()?;

        UnboundKey::new(&CHACHA20_POLY1305, &bytes)
            .ok()
            .map(LessSafeKey::new)
    }
}

/// Ties the data to its account and revision, so nobody can pass an old copy off as the newest one.
fn place(account: &str, revision: u64) -> Aad<Vec<u8>> {
    Aad::from(format!("{account}\n{revision}").into_bytes())
}

/// The document as `revision` of the account's data, padded so its size says little about it.
pub fn seal(key: &Key, account: &str, revision: u64, document: &Document) -> Option<String> {
    let mut data = serde_json::to_vec(&Written {
        format: FORMAT,
        document,
    })
    .ok()?;
    data.resize(data.len().next_multiple_of(PADDED_TO), b' ');
    let mut nonce = [0; NONCE_LEN];
    SystemRandom::new().fill(&mut nonce).ok()?;
    key.cipher(account)?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            place(account, revision),
            &mut data,
        )
        .ok()?;

    Some(encode_base64(&[nonce.as_slice(), &data].concat()))
}

pub fn open(key: &Key, account: &str, revision: u64, sealed: &str) -> Result<Document, Refusal> {
    let data = decrypted(key, account, revision, sealed).ok_or(Refusal::WrongKey)?;
    let written: Format = serde_json::from_slice(&data).map_err(|_| Refusal::TooNew)?;

    if written.format > FORMAT {
        return Err(Refusal::TooNew);
    }

    serde_json::from_slice::<Contents>(&data)
        .map(|contents| contents.document)
        .map_err(|_| Refusal::TooNew)
}

fn decrypted(key: &Key, account: &str, revision: u64, sealed: &str) -> Option<Vec<u8>> {
    let mut data = decode_base64(sealed)?;
    let (nonce, contents) = data.split_first_chunk_mut::<NONCE_LEN>()?;
    let nonce = Nonce::assume_unique_for_key(*nonce);

    key.cipher(account)?
        .open_in_place(nonce, place(account, revision), contents)
        .ok()
        .map(|opened| opened.to_vec())
}

/// The form an install link syncs in: without sign-in details and without what follows a #.
pub fn synced_link(link: &str) -> Option<String> {
    let (scheme, rest) = link.split_once("://")?;
    let rest = rest.split('#').next().unwrap_or_default();
    let (authority, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
    let host = authority.rsplit('@').next().unwrap_or_default();
    let synced = format!("{scheme}://{host}{path}");

    (matches!(scheme, "http" | "https") && !host.is_empty() && synced.len() <= URL_MAX_LENGTH)
        .then_some(synced)
}

/// The cloud's data as this device can read it.
pub fn read(state: State, account: &str, key: Option<&Key>) -> Result<State, Refusal> {
    let sealed = match (&state.sealed, key) {
        (None, None) => return Ok(state),
        (None, Some(_)) if state.revision == 0 => return Ok(state),
        (None, Some(_)) => return Err(Refusal::NotSealed),
        (Some(_), None) => return Err(Refusal::NoKey),
        (Some(sealed), Some(key)) => open(key, account, state.revision, sealed)?,
    };

    Ok(State {
        document: sealed,
        sealed: None,
        ..state
    })
}

/// Whether the cloud's data is locked and this key opens it.
pub fn is_locked_with(state: State, account: &str, key: &Key) -> bool {
    state.sealed.is_some() && read(state, account, Some(key)).is_ok()
}

/// An upload the service cannot read, with the document it holds and the settings too large for it.
pub fn write(
    remote: &State,
    document: &Document,
    account: &str,
    key: &Key,
) -> Result<(Put, State), String> {
    let (document, skipped) = strip::settle(document, &remote.document, synced_link)
        .map_err(|strip::TooLarge(message)| message)?;
    let revision = remote.revision + 1;
    let sealed = seal(key, account, revision, &document)
        .ok_or_else(|| tr("ASTRAL_SYNC_LOCK_FAILED").to_owned())?;

    if sealed.len() > MAX_SEALED_BYTES {
        return Err("The Sync document is too large.".to_owned());
    }

    let put = Put {
        revision: remote.revision,
        document: Document::default(),
        restart: false,
        sealed: Some(sealed),
        unseal: false,
        keep_copy: false,
    };

    let expected = State {
        revision,
        updated_at: None,
        document,
        skipped,
        deleted: false,
        sealed: None,
    };

    Ok((put, expected))
}

fn secret_name(account: &str) -> String {
    format!("astral::sync.key.{account}")
}

/// The key this device keeps for an account.
pub fn kept(account: &str) -> Option<Key> {
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);

    if known.as_ref().is_none_or(|(owner, _)| owner != account) {
        *known = Some((account.to_owned(), read_kept(account)));
    }

    known.as_ref().and_then(|(_, key)| key.clone())
}

fn forget_known() {
    *KNOWN.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

fn read_kept(account: &str) -> Option<Key> {
    let name = secret_name(account);

    host::request(Request::ReadSecret { name: &name })
        .into_text()
        .filter(|code| !code.is_empty())
        .or_else(|| Some(local::text(KEYS_BUCKET, account)))
        .and_then(|code| Key::parse(&code))
}

/// Keeps the key where the system keeps secrets, or in a file of this device where it keeps none. Fails when it
/// cannot be read back, since data locked with a lost key stays locked.
pub fn keep(account: &str, key: &Key) -> Result<(), ApiError> {
    let code = key.code();
    let secret = host::request(Request::WriteSecret {
        name: &secret_name(account),
        value: &code,
    })
    .flag();
    local::put(KEYS_BUCKET, account, (!secret).then(|| json!(code)));
    forget_known();

    if kept(account).as_ref() == Some(key) {
        Ok(())
    } else {
        Err(ApiError::local(tr("ASTRAL_SYNC_LOCK_NOT_KEPT")))
    }
}

pub fn forget(account: &str) {
    host::request(Request::WriteSecret {
        name: &secret_name(account),
        value: "",
    });
    local::put(KEYS_BUCKET, account, None);
    forget_known();
}
