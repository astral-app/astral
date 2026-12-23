use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use super::install::{Identity, install_api, install_require, prelude};
use super::{BUDGET_SLICES, MEMORY_LIMIT, Plugin, SLICE_INSTRUCTIONS};
use crate::handle::Lua;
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

/// The plugin a prepared state calls back into. Workers store the address and never follow it.
struct Owner(*mut Plugin);

unsafe impl Send for Owner {}
unsafe impl Sync for Owner {}

pub(crate) struct Job {
    owner: Owner,
    identity: Identity,
    bytecode: Vec<u8>,
}

fn job(owner: *mut Plugin) -> Option<Job> {
    let plugin: &Plugin = unsafe { &*owner };
    let compiled = plugin.signed && !plugin.package.main_bytecode.is_empty();
    let supported = plugin.package.min_api_version <= super::older::api_version();

    (compiled && supported).then(|| Job {
        owner: Owner(owner),
        identity: Identity::of(plugin),
        bytecode: plugin.package.main_bytecode.clone(),
    })
}

fn prepared(job: &Job) -> Option<Prepared> {
    let sandbox = Prepared(astral_lua_sandbox_new(
        MEMORY_LIMIT,
        BUDGET_SLICES,
        SLICE_INSTRUCTIONS,
    ));

    let state = unsafe { crate::sandbox::astral_lua_sandbox_state(sandbox.0) };

    if state.is_null() {
        return None;
    }

    let lua = &mut unsafe { Lua::from_raw(state) };
    install_api(lua, job.owner.0, &job.identity);
    install_require(lua, job.owner.0);

    let failed = unsafe {
        let sandbox = &mut *sandbox.0;

        sandbox
            .load_trusted(prelude(), c"=astral")
            .or_else(|| sandbox.call(0, 0))
            .or_else(|| sandbox.load(&job.bytecode, job.identity.identifier.as_bytes(), b"b\0"))
    };

    failed.is_none().then_some(sandbox)
}

fn worker_count(jobs: usize) -> usize {
    super::worker_threads().min(jobs)
}

pub(crate) fn jobs(plugins: &[*mut Plugin]) -> Vec<Job> {
    plugins.iter().filter_map(|plugin| job(*plugin)).collect()
}

pub(crate) fn prepare_all(jobs: &[Job]) {
    let workers = worker_count(jobs.len());

    if workers < 2 || super::provenance::is_on() || crate::branches::hunting() {
        return;
    }

    let _span = super::trace::span("prepare plugins");
    let chunk = jobs.len().div_ceil(workers);

    let ready: Vec<(String, Prepared)> = std::thread::scope(|scope| {
        let workers: Vec<_> = jobs
            .chunks(chunk)
            .map(|batch| {
                scope.spawn(move || {
                    batch
                        .iter()
                        .filter_map(|job| {
                            prepared(job).map(|sandbox| (job.identity.identifier.clone(), sandbox))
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
