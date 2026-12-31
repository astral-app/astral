use std::sync::{PoisonError, RwLock};

use serde::Deserialize;

const SECOND_MS: i64 = 1000;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct LocalZone {
    pub name: String,
    pub changes: Vec<(i64, i64)>,
}

static CHOSEN: RwLock<Option<LocalZone>> = RwLock::new(None);

pub fn offset_among(changes: &[(i64, i64)], milliseconds: i64) -> Option<i64> {
    let passed = changes.partition_point(|(from, _)| *from <= milliseconds);

    changes
        .get(passed.saturating_sub(1))
        .map(|(_, offset)| *offset)
}

impl LocalZone {
    pub fn offset_ms(&self, milliseconds: i64) -> i64 {
        offset_among(&self.changes, milliseconds).unwrap_or(0) * SECOND_MS
    }
}

pub fn choose(zone: LocalZone) {
    *CHOSEN.write().unwrap_or_else(PoisonError::into_inner) = Some(zone);
}

pub fn chosen_name() -> Option<String> {
    CHOSEN
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .map(|zone| zone.name.clone())
}

fn chosen_offset(seconds: i64) -> Option<i64> {
    CHOSEN
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .map(|zone| offset_among(&zone.changes, seconds.saturating_mul(SECOND_MS)).unwrap_or(0))
}

#[cfg(target_os = "wasi")]
fn offset_of(parts: &libc::tm) -> i64 {
    i64::from(parts.__tm_gmtoff)
}

#[cfg(not(target_os = "wasi"))]
fn offset_of(parts: &libc::tm) -> i64 {
    parts.tm_gmtoff
}

#[cfg(target_os = "wasi")]
fn set_offset(parts: &mut libc::tm, offset: i64) -> Option<()> {
    parts.__tm_gmtoff = offset.try_into().ok()?;

    Some(())
}

#[cfg(not(target_os = "wasi"))]
fn set_offset(parts: &mut libc::tm, offset: i64) -> Option<()> {
    parts.tm_gmtoff = offset;

    Some(())
}

fn converted(
    seconds: i64,
    convert: unsafe extern "C" fn(*const libc::time_t, *mut libc::tm) -> *mut libc::tm,
) -> Option<libc::tm> {
    let seconds = libc::time_t::try_from(seconds).ok()?;
    let mut parts: libc::tm = unsafe { core::mem::zeroed() };
    let written = unsafe { convert(&seconds, &mut parts) };

    (!written.is_null()).then_some(parts)
}

pub fn local_time(seconds: i64) -> Option<(libc::tm, i64)> {
    if let Some(offset) = chosen_offset(seconds) {
        let mut parts = converted(seconds.saturating_add(offset), libc::gmtime_r)?;
        set_offset(&mut parts, offset)?;

        return Some((parts, offset));
    }

    let parts = converted(seconds, libc::localtime_r)?;
    let offset = offset_of(&parts);

    Some((parts, offset))
}
