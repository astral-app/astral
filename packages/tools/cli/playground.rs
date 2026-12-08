use crate::repo;

const COMPILER: &str = "em++";
const FOLDER: [&str; 2] = ["packages", "playground"];
const SOURCES: [&str; 5] = ["packages", "core", "lua", "pluto", "sources.txt"];
const FLAGS: &[&str] = &[
    "-std=c++17",
    "-O2",
    "-w",
    "-fwasm-exceptions",
    "-include",
    "exception",
    "-DLUA_USE_LONGJMP",
    "-Ivendor/pluto/src",
    "-sMODULARIZE",
    "-sEXPORT_ES6",
    "-sENVIRONMENT=web",
    "-sALLOW_MEMORY_GROWTH",
    "-sSTACK_SIZE=1048576",
    "-sEXPORTED_FUNCTIONS=_playground_run",
    "-sEXPORTED_RUNTIME_METHODS=ccall",
];

pub fn compiler_arguments(sources: &str) -> Vec<String> {
    let mut arguments = repo::strings(FLAGS);
    arguments.extend(sources.split_whitespace().map(str::to_owned));
    arguments.push("packages/playground/glue.cpp".into());
    arguments.push("-o".into());
    arguments.push("packages/playground/pluto.js".into());
    arguments
}

pub fn build() -> Result<(), String> {
    if !repo::has_command(COMPILER) {
        return Err(format!(
            "{COMPILER} is missing; install Emscripten (brew install emscripten)"
        ));
    }
    let root = repo::root()?;
    let sources = repo::read(&repo::path(&SOURCES))?;
    repo::run(&root, COMPILER, &compiler_arguments(&sources))?;
    println!(
        "wrote {}/pluto.js and pluto.wasm",
        repo::relative(&repo::path(&FOLDER))
    );
    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments.first().map(String::as_str) {
        Some("build") => build(),
        _ => Err("usage: playground build".into()),
    }
}
