use std::path::Path;

use wasmtime::{Config, Engine, Instance, Linker, Memory, Module, Store, TypedFunc};
use wasmtime_wasi::p1::{self, WasiP1Ctx};
use wasmtime_wasi::{FsPerms, WasiCtxBuilder};

use crate::{Phases, Runner};

pub struct Wasmtime {
    store: Store<WasiP1Ctx>,
    memory: Memory,
    alloc: TypedFunc<u32, u32>,
    free: TypedFunc<(u32, u32), ()>,
    start: TypedFunc<(u32, u32), u32>,
    rewrite: TypedFunc<(u32, u32), i32>,
    pump: TypedFunc<(), ()>,
}

fn failed(what: &str) -> impl Fn(wasmtime::Error) -> String + '_ {
    move |error| format!("Failed to {what}: {error:#}")
}

fn engine(pulley: bool) -> Result<Engine, String> {
    let mut config = Config::new();
    config.wasm_exceptions(true);

    if pulley {
        config.target("pulley64").map_err(failed("select Pulley"))?;
    }

    Engine::new(&config).map_err(failed("create the engine"))
}

fn module(
    engine: &Engine,
    bytes: &[u8],
    cache: Option<&Path>,
    phases: &mut Phases,
) -> Result<Module, String> {
    let Some(cache) = cache else {
        return phases
            .time("compile", || Module::new(engine, bytes))
            .map_err(failed("compile the module"));
    };

    if !cache.exists() {
        let compiled = engine
            .precompile_module(bytes)
            .map_err(failed("precompile the module"))?;
        std::fs::write(cache, compiled)
            .map_err(|error| format!("Failed to write {}: {error}", cache.display()))?;
    }

    phases
        .time("load_cached", || unsafe {
            Module::deserialize_file(engine, cache)
        })
        .map_err(failed("load the cached module"))
}

fn export<P: wasmtime::WasmParams, R: wasmtime::WasmResults>(
    instance: &Instance,
    store: &mut Store<WasiP1Ctx>,
    name: &str,
) -> Result<TypedFunc<P, R>, String> {
    instance
        .get_typed_func(&mut *store, name)
        .map_err(|error| format!("Failed to find export {name}: {error:#}"))
}

impl Wasmtime {
    pub fn load(
        bytes: &[u8],
        root: &Path,
        pulley: bool,
        cache: Option<&Path>,
        phases: &mut Phases,
    ) -> Result<Self, String> {
        let engine = engine(pulley)?;
        let module = module(&engine, bytes, cache, phases)?;
        let wasi = WasiCtxBuilder::new()
            .inherit_stdio()
            .preopened_dir(root, "/root", FsPerms::ReadWrite)
            .map_err(failed("open the bench root"))?
            .build_p1();
        let mut store = Store::new(&engine, wasi);
        let mut linker: Linker<WasiP1Ctx> = Linker::new(&engine);
        p1::add_to_linker_sync(&mut linker, |context| context).map_err(failed("link WASI"))?;
        let instance = phases
            .time("instantiate", || linker.instantiate(&mut store, &module))
            .map_err(failed("instantiate the module"))?;

        if let Ok(initialize) = instance.get_typed_func::<(), ()>(&mut store, "_initialize") {
            phases
                .time("initialize", || initialize.call(&mut store, ()))
                .map_err(failed("initialize the module"))?;
        }

        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or("the module exports no memory")?;
        Ok(Self {
            alloc: export(&instance, &mut store, "bench_alloc")?,
            free: export(&instance, &mut store, "bench_free")?,
            start: export(&instance, &mut store, "bench_start")?,
            rewrite: export(&instance, &mut store, "bench_rewrite")?,
            pump: export(&instance, &mut store, "bench_pump")?,
            memory,
            store,
        })
    }

    fn with_bytes<T>(
        &mut self,
        bytes: &[u8],
        work: impl FnOnce(&mut Self, u32, u32) -> Result<T, String>,
    ) -> Result<T, String> {
        let length = bytes.len() as u32;
        let pointer = self
            .alloc
            .call(&mut self.store, length)
            .map_err(failed("allocate guest memory"))?;
        self.memory
            .write(&mut self.store, pointer as usize, bytes)
            .map_err(|error| format!("Failed to copy into guest memory: {error}"))?;
        let result = work(self, pointer, length);
        self.free
            .call(&mut self.store, (pointer, length))
            .map_err(failed("free guest memory"))?;
        result
    }
}

impl Runner for Wasmtime {
    fn start(&mut self, root: &str) -> Result<u32, String> {
        self.with_bytes(root.as_bytes(), |runner, pointer, length| {
            runner
                .start
                .call(&mut runner.store, (pointer, length))
                .map_err(failed("start core"))
        })
    }

    fn rewrite(&mut self, batch: &[u8]) -> Result<i32, String> {
        self.with_bytes(batch, |runner, pointer, length| {
            runner
                .rewrite
                .call(&mut runner.store, (pointer, length))
                .map_err(failed("rewrite a batch"))
        })
    }

    fn pump(&mut self) -> Result<(), String> {
        self.pump
            .call(&mut self.store, ())
            .map_err(failed("pump timers"))
    }
}
