use std::path::Path;

use wasmi::{Engine, Instance, Linker, Memory, Module, Store, TypedFunc};
use wasmi_wasi::{WasiCtx, WasiCtxBuilder, ambient_authority, sync::Dir};

use crate::{Phases, Runner};

pub struct Wasmi {
    store: Store<WasiCtx>,
    memory: Memory,
    alloc: TypedFunc<u32, u32>,
    free: TypedFunc<(u32, u32), ()>,
    start: TypedFunc<(u32, u32), u32>,
    rewrite: TypedFunc<(u32, u32), i32>,
    pump: TypedFunc<(), ()>,
}

fn failed<E: std::fmt::Display>(what: &str) -> impl Fn(E) -> String + '_ {
    move |error| format!("Failed to {what}: {error}")
}

fn export<P: wasmi::WasmParams, R: wasmi::WasmResults>(
    instance: &Instance,
    store: &Store<WasiCtx>,
    name: &str,
) -> Result<TypedFunc<P, R>, String> {
    instance
        .get_typed_func(store, name)
        .map_err(|error| format!("Failed to find export {name}: {error}"))
}

impl Wasmi {
    pub fn load(bytes: &[u8], root: &Path, phases: &mut Phases) -> Result<Self, String> {
        let engine = Engine::default();
        let module = phases
            .time("compile", || Module::new(&engine, bytes))
            .map_err(failed("compile the module"))?;
        let directory = Dir::open_ambient_dir(root, ambient_authority())
            .map_err(failed("open the bench root"))?;
        let wasi = WasiCtxBuilder::new()
            .inherit_stdio()
            .preopened_dir(directory, "/root")
            .map_err(failed("preopen the bench root"))?
            .build();
        let mut store = Store::new(&engine, wasi);
        let mut linker = <Linker<WasiCtx>>::new(&engine);
        wasmi_wasi::add_to_linker(&mut linker, |context| context).map_err(failed("link WASI"))?;
        let instance = phases
            .time("instantiate", || {
                linker.instantiate_and_start(&mut store, &module)
            })
            .map_err(failed("instantiate the module"))?;

        if let Ok(initialize) = instance.get_typed_func::<(), ()>(&store, "_initialize") {
            phases
                .time("initialize", || initialize.call(&mut store, ()))
                .map_err(failed("initialize the module"))?;
        }

        let memory = instance
            .get_memory(&store, "memory")
            .ok_or("the module exports no memory")?;
        Ok(Self {
            alloc: export(&instance, &store, "bench_alloc")?,
            free: export(&instance, &store, "bench_free")?,
            start: export(&instance, &store, "bench_start")?,
            rewrite: export(&instance, &store, "bench_rewrite")?,
            pump: export(&instance, &store, "bench_pump")?,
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
            .map_err(failed("copy into guest memory"))?;
        let result = work(self, pointer, length);
        self.free
            .call(&mut self.store, (pointer, length))
            .map_err(failed("free guest memory"))?;
        result
    }
}

impl Runner for Wasmi {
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
