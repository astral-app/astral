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
fn offset_field(parts: &mut libc::tm) -> &mut i32 {
    &mut parts.__tm_gmtoff
}

#[cfg(not(target_os = "wasi"))]
fn offset_field(parts: &mut libc::tm) -> &mut libc::c_long {
    &mut parts.tm_gmtoff
}

fn as_field<Field: TryFrom<i64>>(offset: i64) -> Option<Field> {
    Field::try_from(offset).ok()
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
        *offset_field(&mut parts) = as_field(offset)?;

        return Some((parts, offset));
    }

    let mut parts = converted(seconds, libc::localtime_r)?;
    let offset = i64::from(*offset_field(&mut parts) as i32);

    Some((parts, offset))
}
