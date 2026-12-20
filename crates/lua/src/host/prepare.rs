use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use super::{BUDGET_SLICES, MEMORY_LIMIT, Plugin, READ_WORKERS, SLICE_INSTRUCTIONS};
use crate::sandbox::{Sandbox, astral_lua_sandbox_free, astral_lua_sandbox_new};

struct Prepared(*mut Sandbox);

unsafe impl Send for Prepared {}

impl Prepared {
    fn into_raw(self) -> *mut Sandbox {
        let sandbox = self.0;
        core::mem::forget(self);
        sandbox
    }
}

impl Drop for Prepared {
    fn drop(&mut self) {
        unsafe { astral_lua_sandbox_free(self.0) };
    }
}

static PREPARED: Mutex<BTreeMap<String, Prepared>> = Mutex::new(BTreeMap::new());

struct Job<'a> {
    identifier: String,
    bytecode: &'a [u8],
}

fn job<'a>(plugin: *mut Plugin) -> Option<Job<'a>> {
    let plugin: &'a Plugin = unsafe { &*plugin };
    let compiled = plugin.signed && !plugin.package.main_bytecode.is_empty();
    let supported = plugin.package.min_api_version <= super::older::api_version();

    (compiled && supported).then(|| Job {
        identifier: plugin.identifier().to_owned(),
        bytecode: &plugin.package.main_bytecode,
    })
}

fn prepared(job: &Job) -> Option<Prepared> {
    let sandbox = Prepared(astral_lua_sandbox_new(
        MEMORY_LIMIT,
        BUDGET_SLICES,
        SLICE_INSTRUCTIONS,
    ));

    if unsafe { crate::sandbox::astral_lua_sandbox_state(sandbox.0) }.is_null() {
        return None;
    }

    let failed = unsafe { (*sandbox.0).load(job.bytecode, job.identifier.as_bytes(), b"b\0") };

    failed.is_none().then_some(sandbox)
}

fn worker_count(jobs: usize) -> usize {
    std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .clamp(1, READ_WORKERS)
        .min(jobs)
}

pub(crate) fn prepare_all(plugins: &[*mut Plugin]) {
    let jobs: Vec<Job> = plugins.iter().filter_map(|plugin| job(*plugin)).collect();

    if jobs.len() < 2 {
        return;
    }

    let _span = super::trace::span("prepare plugins");
    let chunk = jobs.len().div_ceil(worker_count(jobs.len()));

    let ready: Vec<(String, Prepared)> = std::thread::scope(|scope| {
        let workers: Vec<_> = jobs
            .chunks(chunk)
            .map(|batch| {
                scope.spawn(move || {
                    batch
                        .iter()
                        .filter_map(|job| {
                            prepared(job).map(|sandbox| (job.identifier.clone(), sandbox))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();

        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap_or_default())
            .collect()
    });

    PREPARED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .extend(ready);
}

pub(crate) fn take(identifier: &str) -> Option<*mut Sandbox> {
    PREPARED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(identifier)
        .map(Prepared::into_raw)
}

pub(crate) fn discard_unused() {
    PREPARED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}
