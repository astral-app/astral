use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;

use super::account;
use super::api::{self, ApiError};
use crate::app::host::{self, Request};

const PATH: &str = "/v1/account/data";
const FILE_NAME: &str = "astral-cloud-data.json";

#[derive(Clone, Debug, Default, PartialEq)]
pub enum StoredData {
    #[default]
    Unknown,
    Loading,
    Deleting,
    Failed(String),
    Listed(Value),
}

static STORED: Mutex<StoredData> = Mutex::new(StoredData::Unknown);

fn held() -> MutexGuard<'static, StoredData> {
    STORED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn current() -> StoredData {
    held().clone()
}

pub fn forget() {
    *held() = StoredData::Unknown;
}

pub fn read(answer: Result<Value, ApiError>) -> StoredData {
    match answer {
        Ok(data) if data["account"].is_object() => StoredData::Listed(data),
        Ok(_) => StoredData::Failed("the astral cloud sent an unreadable copy".to_owned()),
        Err(error) => StoredData::Failed(error.message),
    }
}

fn fail(verb: &str, message: &str) {
    host::log(&format!("Failed to {verb} the stored data: {message}"));
}

pub fn load() {
    *held() = StoredData::Loading;
    crate::support::executor::spawn(|| {
        let stored = read(api::authenticated("GET", PATH, None));

        if let StoredData::Failed(message) = &stored {
            fail("load", message);
        }

        *held() = stored;
        crate::app::refresh_settings();
    });
}

pub fn delete() {
    *held() = StoredData::Deleting;
    crate::app::refresh_settings();
    crate::support::executor::spawn(|| {
        match api::authenticated("DELETE", PATH, None) {
            Ok(_) => account::expire(),
            Err(error) => {
                fail("delete", &error.message);
                *held() = StoredData::Failed(error.message);
            }
        }

        crate::app::refresh_settings();
    });
}

pub fn download() {
    let StoredData::Listed(data) = current() else {
        return;
    };

    host::request(Request::SaveFile {
        name: FILE_NAME,
        contents: format!("{data:#}").as_bytes(),
    });
}
