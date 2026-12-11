#[cfg(feature = "native")]
mod native;

#[cfg(feature = "wasmi")]
mod wasmi_runner;

#[cfg(feature = "wasmtime")]
mod wasmtime_runner;

use std::path::{Path, PathBuf};
use std::time::Instant;

pub trait Runner {
    fn start(&mut self, root: &str) -> Result<u32, String>;
    fn rewrite(&mut self, batch: &[u8]) -> Result<i32, String>;
    fn pump(&mut self) -> Result<(), String>;
}

#[derive(Default)]
pub struct Phases(Vec<(&'static str, f64)>);

impl Phases {
    pub fn time<T>(&mut self, name: &'static str, work: impl FnOnce() -> T) -> T {
        let started = Instant::now();
        let result = work();
        self.0
            .push((name, started.elapsed().as_secs_f64() * 1000.0));
        result
    }

    fn total(&self) -> f64 {
        self.0.iter().map(|(_, milliseconds)| milliseconds).sum()
    }

    fn json(&self) -> String {
        let parts: Vec<String> = self
            .0
            .iter()
            .map(|(name, milliseconds)| format!("\"{name}\":{milliseconds:.3}"))
            .collect();
        format!("{{{}}}", parts.join(","))
    }
}

struct Options {
    mode: String,
    root: PathBuf,
    wasm: Option<PathBuf>,
    cache: Option<PathBuf>,
    rounds: usize,
}

fn usage() -> String {
    "usage: astral-ota-bench <native|cranelift|pulley|wasmi> <root> [--wasm <file>] [--cache <file>] [--rounds <n>]".to_owned()
}

fn options() -> Result<Options, String> {
    let mut arguments = std::env::args().skip(1);
    let mode = arguments.next().ok_or_else(usage)?;
    let root = PathBuf::from(arguments.next().ok_or_else(usage)?);

    let mut options = Options {
        mode,
        root,
        wasm: None,
        cache: None,
        rounds: 20,
    };

    while let Some(flag) = arguments.next() {
        let value = arguments.next().ok_or_else(usage)?;

        match flag.as_str() {
            "--wasm" => options.wasm = Some(PathBuf::from(value)),
            "--cache" => options.cache = Some(PathBuf::from(value)),
            "--rounds" => options.rounds = value.parse().map_err(|_| usage())?,
            _ => return Err(usage()),
        }
    }

    Ok(options)
}

fn batches(root: &Path) -> Result<Vec<Vec<u8>>, String> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(root.join("capture"))
        .map_err(|error| format!("Failed to read the capture in {}: {error}", root.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "bin"))
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|path| {
            std::fs::read(path)
                .map_err(|error| format!("Failed to read {}: {error}", path.display()))
        })
        .filter(|batch| batch.as_ref().map_or(true, |bytes| !bytes.is_empty()))
        .collect()
}

fn wasm_bytes(options: &Options) -> Result<Vec<u8>, String> {
    let path = options.wasm.as_ref().ok_or("wasm modes need --wasm")?;
    std::fs::read(path).map_err(|error| format!("Failed to read {}: {error}", path.display()))
}

fn runner(options: &Options, phases: &mut Phases) -> Result<(Box<dyn Runner>, String), String> {
    let guest_root = "/root".to_owned();

    match options.mode.as_str() {
        #[cfg(feature = "native")]
        "native" => Ok((Box::new(native::Native), options.root.display().to_string())),
        #[cfg(feature = "wasmtime")]
        "cranelift" | "pulley" => {
            let bytes = wasm_bytes(options)?;
            let runner = wasmtime_runner::Wasmtime::load(
                &bytes,
                &options.root,
                options.mode == "pulley",
                options.cache.as_deref(),
                phases,
            )?;
            Ok((Box::new(runner), guest_root))
        }
        #[cfg(feature = "wasmi")]
        "wasmi" => {
            let bytes = wasm_bytes(options)?;
            let runner = wasmi_runner::Wasmi::load(&bytes, &options.root, phases)?;
            Ok((Box::new(runner), guest_root))
        }
        other => Err(format!("mode {other} is not built in; {}", usage())),
    }
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }

    let index = ((sorted.len() - 1) as f64 * fraction).round() as usize;
    sorted[index]
}

const SLOWEST_SHOWN: usize = 6;

fn slowest_batches(per_batch: &mut [Vec<f64>], batches: &[Vec<u8>]) -> String {
    let mut medians: Vec<(usize, f64)> = per_batch
        .iter_mut()
        .enumerate()
        .map(|(index, times)| {
            times.sort_by(f64::total_cmp);
            (index, percentile(times, 0.5))
        })
        .collect();
    medians.sort_by(|left, right| right.1.total_cmp(&left.1));
    medians
        .iter()
        .take(SLOWEST_SHOWN)
        .map(|(index, median)| {
            format!(
                "{{\"batch\":{index},\"bytes\":{},\"median_ms\":{median:.4}}}",
                batches[*index].len()
            )
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn run() -> Result<String, String> {
    let options = options()?;
    let batches = batches(&options.root)?;
    let mut phases = Phases::default();
    let (mut runner, root) = runner(&options, &mut phases)?;
    let plugins = phases.time("start", || runner.start(&root))?;
    phases.time("pump", || runner.pump())?;
    let launch = phases.total();

    for batch in &batches {
        runner.rewrite(batch)?;
        runner.pump()?;
    }

    let mut samples = Vec::with_capacity(batches.len() * options.rounds);
    let mut per_batch = vec![Vec::with_capacity(options.rounds); batches.len()];
    let mut rewritten = 0;

    for _ in 0..options.rounds {
        for (index, batch) in batches.iter().enumerate() {
            let started = Instant::now();
            let size = runner.rewrite(batch)?;
            let elapsed = started.elapsed().as_secs_f64() * 1000.0;
            samples.push(elapsed);
            per_batch[index].push(elapsed);
            rewritten += usize::from(size >= 0);
            runner.pump()?;
        }
    }

    samples.sort_by(f64::total_cmp);
    let slowest = slowest_batches(&mut per_batch, &batches);
    let mean = samples.iter().sum::<f64>() / samples.len().max(1) as f64;
    Ok(format!(
        "{{\"mode\":\"{}\",\"plugins\":{plugins},\"batches\":{},\"samples\":{},\"rewritten\":{rewritten},\"launch_ms\":{launch:.3},\"phases\":{},\"batch_ms\":{{\"mean\":{mean:.4},\"p50\":{:.4},\"p95\":{:.4},\"p99\":{:.4},\"max\":{:.4}}},\"slowest\":[{slowest}]}}",
        options.mode,
        batches.len(),
        samples.len(),
        phases.json(),
        percentile(&samples, 0.5),
        percentile(&samples, 0.95),
        percentile(&samples, 0.99),
        samples.last().copied().unwrap_or_default(),
    ))
}

fn main() {
    match run() {
        Ok(report) => println!("{report}"),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
