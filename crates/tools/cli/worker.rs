use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::flags::Flags;

const API: &str = "https://api.cloudflare.com/client/v4";
const TOKEN_VARIABLE: &str = "CLOUDFLARE_API_TOKEN";
const CONFIG_FILE: &str = "wrangler.toml";
const BUILD_DIRECTORY: &str = "build";
const MAIN_MODULE: &str = "index.js";
const GLUE_NAME: &str = "glue";
const WASM_TARGET: &str = "wasm32-unknown-unknown";
const MIGRATIONS: &str = "migrations";
const EVENT_HANDLERS: [&str; 4] = ["fetch", "scheduled", "queue", "tail"];
const BOUNDARY: &str = "astral-worker-upload-7d3f1c";

const USAGE: &str = "usage: astral worker <command> <worker directory>
  build <directory>                               build the wasm, its glue and the module shim into build/
  deploy [--dry-run] [--skip-build] <directory>   build, run the new database migrations, then upload the script, crons and custom domains
  migrate [--dry-run] <directory>                 run the database migrations the live database has not seen
  secret <directory> <NAME>                       read a secret from stdin and store it on the worker
  limits [--from <percent>] [--dry-run]           compare today's usage with what the free plan allows, and keep an issue about it";

#[derive(Deserialize)]
pub struct Route {
    pub pattern: String,
    #[serde(default)]
    pub custom_domain: bool,
}

#[derive(Deserialize, Default)]
pub struct Triggers {
    #[serde(default)]
    pub crons: Vec<String>,
}

#[derive(Deserialize)]
pub struct KvNamespace {
    pub binding: String,
    pub id: String,
}

#[derive(Deserialize)]
pub struct D1Database {
    pub binding: String,
    pub database_id: String,
}

#[derive(Deserialize)]
pub struct R2Bucket {
    pub binding: String,
    pub bucket_name: String,
}

#[derive(Deserialize)]
pub struct Simple {
    pub limit: u64,
    pub period: u64,
}

#[derive(Deserialize)]
pub struct RateLimit {
    pub name: String,
    pub namespace_id: String,
    pub simple: Simple,
}

#[derive(Deserialize)]
pub struct DurableObject {
    pub name: String,
    pub class_name: String,
}

#[derive(Deserialize, Default)]
pub struct DurableObjects {
    #[serde(default)]
    pub bindings: Vec<DurableObject>,
}

#[derive(Deserialize)]
pub struct Migration {
    pub tag: String,
    #[serde(default)]
    pub new_sqlite_classes: Vec<String>,
}

#[derive(Deserialize)]
pub struct WorkerConfig {
    pub name: String,
    pub compatibility_date: String,
    pub account_id: String,
    #[serde(default)]
    pub routes: Vec<Route>,
    #[serde(default)]
    pub triggers: Triggers,
    #[serde(default)]
    pub kv_namespaces: Vec<KvNamespace>,
    #[serde(default)]
    pub d1_databases: Vec<D1Database>,
    #[serde(default)]
    pub r2_buckets: Vec<R2Bucket>,
    #[serde(default)]
    pub ratelimits: Vec<RateLimit>,
    #[serde(default)]
    pub durable_objects: DurableObjects,
    #[serde(default)]
    pub migrations: Vec<Migration>,
}

pub fn read_config(text: &str) -> Result<WorkerConfig, String> {
    toml::from_str(text).map_err(|error| format!("Failed to read {CONFIG_FILE}: {error}"))
}

pub fn bindings(config: &WorkerConfig) -> Vec<Value> {
    let kv = config.kv_namespaces.iter().map(|namespace| {
        json!({ "type": "kv_namespace", "name": namespace.binding, "namespace_id": namespace.id })
    });
    let d1 = config.d1_databases.iter().map(
        |database| json!({ "type": "d1", "name": database.binding, "id": database.database_id }),
    );
    let r2 = config.r2_buckets.iter().map(|bucket| {
        json!({ "type": "r2_bucket", "name": bucket.binding, "bucket_name": bucket.bucket_name })
    });
    let limits = config.ratelimits.iter().map(|limit| {
        json!({
            "type": "ratelimit",
            "name": limit.name,
            "namespace_id": limit.namespace_id,
            "simple": { "limit": limit.simple.limit, "period": limit.simple.period },
        })
    });

    let objects = config.durable_objects.bindings.iter().map(|object| {
        json!({
            "type": "durable_object_namespace",
            "name": object.name,
            "class_name": object.class_name,
        })
    });

    kv.chain(d1)
        .chain(r2)
        .chain(limits)
        .chain(objects)
        .collect()
}

pub fn pending_migrations(config: &WorkerConfig, applied: Option<&str>) -> Option<Value> {
    let done = applied.map_or(0, |tag| {
        config
            .migrations
            .iter()
            .position(|migration| migration.tag == tag)
            .map_or(config.migrations.len(), |index| index + 1)
    });
    let pending = &config.migrations[done..];
    let last = pending.last()?;
    let steps: Vec<Value> = pending
        .iter()
        .map(|migration| json!({ "new_sqlite_classes": migration.new_sqlite_classes }))
        .collect();
    let mut migrations = json!({ "new_tag": last.tag, "steps": steps });

    if let Some(tag) = applied {
        migrations["old_tag"] = tag.into();
    }

    Some(migrations)
}

fn applied_migration(scripts: &Value, name: &str) -> Option<String> {
    scripts
        .as_array()?
        .iter()
        .find(|script| script["id"] == name)?["migration_tag"]
        .as_str()
        .map(str::to_owned)
}

pub fn metadata(config: &WorkerConfig) -> Value {
    json!({
        "main_module": MAIN_MODULE,
        "compatibility_date": config.compatibility_date,
        "bindings": bindings(config),
        "keep_bindings": ["secret_text", "secret_key"],
    })
}

pub fn content_type(name: &str) -> &'static str {
    if name.ends_with(".wasm") {
        "application/wasm"
    } else {
        "application/javascript+module"
    }
}

pub fn multipart(metadata: &Value, modules: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut body = Vec::new();
    let _ = write!(
        body,
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"metadata\"; filename=\"metadata.json\"\r\nContent-Type: application/json\r\n\r\n{metadata}\r\n"
    );

    for (name, bytes) in modules {
        let _ = write!(
            body,
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"; filename=\"{name}\"\r\nContent-Type: {}\r\n\r\n",
            content_type(name)
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }

    let _ = write!(body, "--{BOUNDARY}--\r\n");

    body
}

fn collect_modules(root: &Path, folder: &Path, found: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = std::fs::read_dir(folder)
        .map_err(|error| format!("Failed to read {}: {error}", folder.display()))?;

    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            collect_modules(root, &path, found)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == "js" || extension == "wasm")
        {
            found.push(path.strip_prefix(root).unwrap_or(&path).to_owned());
        }
    }

    Ok(())
}

pub fn modules(build: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut paths = Vec::new();
    collect_modules(build, build, &mut paths)?;
    paths.sort();

    if !paths.iter().any(|path| path == Path::new(MAIN_MODULE)) {
        return Err(format!(
            "{} has no {MAIN_MODULE}; run astral worker build first",
            build.display()
        ));
    }

    paths
        .into_iter()
        .map(|relative| {
            let name = relative.to_string_lossy().replace('\\', "/");
            std::fs::read(build.join(&relative))
                .map(|bytes| (name, bytes))
                .map_err(|error| format!("Failed to read {}: {error}", relative.display()))
        })
        .collect()
}

fn token() -> Result<String, String> {
    std::env::var(TOKEN_VARIABLE)
        .ok()
        .filter(|token| !token.is_empty())
        .ok_or_else(|| format!("set {TOKEN_VARIABLE} to a Cloudflare API token with Workers Scripts, KV, D1 and Routes edit rights"))
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .build()
        .into()
}

fn answered(
    response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    action: &str,
) -> Result<Value, String> {
    let response = response.map_err(|error| format!("Failed to {action}: {error}"))?;
    let code = response.status().as_u16();
    let text = response
        .into_body()
        .into_with_config()
        .limit(u64::MAX)
        .read_to_string()
        .map_err(|error| format!("Failed to {action}: {error}"))?;

    if code >= 400 {
        return Err(format!("Failed to {action}: HTTP {code}: {text}"));
    }

    serde_json::from_str(&text).map_err(|error| format!("Failed to {action}: {error}"))
}

/// Asks Cloudflare's analytics a GraphQL question.
pub fn graphql(question: &Value) -> Result<Value, String> {
    answered(
        agent()
            .post(&format!("{API}/graphql"))
            .header("Authorization", &format!("Bearer {}", token()?))
            .header("Content-Type", "application/json")
            .send(question.to_string()),
        "read Cloudflare's analytics",
    )
}

fn checked(
    response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    action: &str,
) -> Result<Value, String> {
    let value = answered(response, action)?;

    if value["success"] == Value::Bool(true) {
        Ok(value["result"].clone())
    } else {
        Err(format!("Failed to {action}: {}", value["errors"]))
    }
}

fn zone_id(token: &str, hostname: &str) -> Result<String, String> {
    let labels: Vec<&str> = hostname.split('.').collect();
    let zone = labels[labels.len().saturating_sub(2)..].join(".");
    let result = checked(
        agent()
            .get(&format!("{API}/zones"))
            .query("name", &zone)
            .header("Authorization", &format!("Bearer {token}"))
            .call(),
        &format!("look up the zone of {hostname}"),
    )?;

    result[0]["id"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("Failed to look up the zone of {hostname}: no zone named {zone}"))
}

fn wasm_artifact(directory: &Path) -> Result<PathBuf, String> {
    let manifest = directory.join("Cargo.toml");
    let text = std::fs::read_to_string(&manifest)
        .map_err(|error| format!("Failed to read {}: {error}", manifest.display()))?;
    let parsed: toml::Table = text
        .parse()
        .map_err(|error| format!("Failed to parse {}: {error}", manifest.display()))?;
    let name = parsed
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(toml::Value::as_str)
        .ok_or_else(|| format!("{} has no package name", manifest.display()))?;

    Ok(directory
        .join("target")
        .join(WASM_TARGET)
        .join("release")
        .join(format!("{}.wasm", name.replace('-', "_"))))
}

pub fn exported_handlers(glue: &str) -> Vec<&'static str> {
    EVENT_HANDLERS
        .into_iter()
        .filter(|handler| glue.contains(&format!("export function {handler}(")))
        .collect()
}

pub fn shim(handlers: &[&str], classes: &[&str]) -> String {
    let entries: String = handlers
        .iter()
        .map(|handler| {
            format!("  {handler}: (event, env, context) => glue.{handler}(event, env, context),\n")
        })
        .collect();

    let exports: String = classes
        .iter()
        .map(|class| format!("export const {class} = glue.{class};\n"))
        .collect();

    format!(
        "import * as glue from \"./{GLUE_NAME}.js\";\nimport module from \"./{GLUE_NAME}_bg.wasm\";\n\nglue.initSync({{ module }});\n\n{exports}export default {{\n{entries}}};\n"
    )
}

fn build_worker(directory: &Path) -> Result<(), String> {
    let config = load(directory)?;
    let status = astral_tools_build::repo::cached_command("cargo")
        .args(["build", "--release", "--target", WASM_TARGET])
        .current_dir(directory)
        .status()
        .map_err(|error| format!("Failed to run cargo in {}: {error}", directory.display()))?;

    if !status.success() {
        return Err(format!("cargo build failed in {}", directory.display()));
    }

    let build = directory.join(BUILD_DIRECTORY);
    let _ = std::fs::remove_dir_all(&build);
    std::fs::create_dir_all(&build).map_err(|error| error.to_string())?;
    astral_tools_build::wasm_glue::generate(
        &wasm_artifact(directory)?,
        &build,
        GLUE_NAME,
        astral_tools_build::wasm_glue::Target::Web,
    )?;
    let glue = std::fs::read_to_string(build.join(format!("{GLUE_NAME}.js")))
        .map_err(|error| error.to_string())?;
    let handlers = exported_handlers(&glue);

    if handlers.is_empty() {
        return Err(format!("{} exports no event handler", directory.display()));
    }

    let classes: Vec<&str> = config
        .durable_objects
        .bindings
        .iter()
        .map(|object| object.class_name.as_str())
        .collect();

    std::fs::write(build.join(MAIN_MODULE), shim(&handlers, &classes))
        .map_err(|error| error.to_string())
}

fn build(arguments: &[String]) -> Result<(), String> {
    let [directory] = arguments else {
        return Err(USAGE.into());
    };

    build_worker(Path::new(directory))
}

fn load(directory: &Path) -> Result<WorkerConfig, String> {
    let path = directory.join(CONFIG_FILE);
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("Failed to read {}: {error}", path.display()))?;

    read_config(&text)
}

fn database_files(directory: &Path) -> Result<Vec<(String, String)>, String> {
    let folder = directory.join(MIGRATIONS);

    let Ok(entries) = std::fs::read_dir(&folder) else {
        return Ok(Vec::new());
    };

    let mut files = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "sql"))
        .map(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            std::fs::read_to_string(&path)
                .map(|sql| (name.into_owned(), sql))
                .map_err(|error| format!("Failed to read {}: {error}", path.display()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    files.sort();

    Ok(files)
}

pub fn unseen(files: Vec<(String, String)>, seen: &[String]) -> Vec<(String, String)> {
    files
        .into_iter()
        .filter(|(name, _)| !seen.contains(name))
        .collect()
}

pub fn recorded(name: &str, sql: &str) -> String {
    let sql = sql.trim_end().trim_end_matches(';');

    format!("{sql};\nINSERT INTO d1_migrations (name) VALUES ('{name}');")
}

fn query(config: &WorkerConfig, database: &str, token: &str, sql: &str) -> Result<Value, String> {
    checked(
        agent()
            .post(&format!(
                "{API}/accounts/{}/d1/database/{database}/query",
                config.account_id
            ))
            .header("Authorization", &format!("Bearer {token}"))
            .header("Content-Type", "application/json")
            .send(json!({ "sql": sql }).to_string()),
        &format!("query the database of {}", config.name),
    )
}

fn migrate_database(directory: &Path, config: &WorkerConfig, dry_run: bool) -> Result<(), String> {
    let files = database_files(directory)?;

    if files.is_empty() {
        return Ok(());
    }

    let [database] = config.d1_databases.as_slice() else {
        return Err(format!(
            "{} has migrations but not exactly one database in {CONFIG_FILE}",
            directory.display()
        ));
    };

    let token = token()?;
    let rows = query(
        config,
        &database.database_id,
        &token,
        "SELECT name FROM d1_migrations ORDER BY id",
    )?;
    let seen: Vec<String> = rows[0]["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| row["name"].as_str().map(str::to_owned))
        .collect();

    if seen.is_empty() {
        return Err(format!(
            "The database of {} names no finished migration, so astral can't tell which are new",
            config.name
        ));
    }

    for (name, sql) in unseen(files, &seen) {
        if dry_run {
            println!("would run {name}");
            continue;
        }

        query(
            config,
            &database.database_id,
            &token,
            &recorded(&name, &sql),
        )
        .map_err(|error| format!("{name}: {error}"))?;
        println!("ran {name}");
    }

    Ok(())
}

fn migrate(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("worker migrate")
        .boolean("dry-run")
        .parse(arguments)?;

    let [directory] = flags.rest.as_slice() else {
        return Err(USAGE.into());
    };

    let directory = Path::new(directory);

    migrate_database(directory, &load(directory)?, flags.flag("dry-run"))
}

fn deploy(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("worker deploy")
        .boolean("dry-run")
        .boolean("skip-build")
        .parse(arguments)?;

    let [directory] = flags.rest.as_slice() else {
        return Err(USAGE.into());
    };

    let directory = Path::new(directory);
    let config = load(directory)?;

    if !flags.flag("skip-build") {
        build_worker(directory)?;
    }

    let modules = modules(&directory.join(BUILD_DIRECTORY))?;
    let mut metadata = metadata(&config);

    if flags.flag("dry-run") {
        let names: Vec<&str> = modules.iter().map(|(name, _)| name.as_str()).collect();
        println!(
            "{}",
            serde_json::to_string_pretty(
                &json!({ "script": config.name, "modules": names, "metadata": metadata })
            )
            .unwrap_or_default()
        );
        return Ok(());
    }

    migrate_database(directory, &config, false)?;
    let token = token()?;
    let authorization = format!("Bearer {token}");
    let account = format!("{API}/accounts/{}", config.account_id);

    if !config.migrations.is_empty() {
        let scripts = checked(
            agent()
                .get(&format!("{account}/workers/scripts"))
                .header("Authorization", &authorization)
                .call(),
            "list the workers",
        )?;
        let applied = applied_migration(&scripts, &config.name);

        if let Some(migrations) = pending_migrations(&config, applied.as_deref()) {
            metadata["migrations"] = migrations;
        }
    }

    checked(
        agent()
            .put(&format!("{account}/workers/scripts/{}", config.name))
            .header("Authorization", &authorization)
            .header(
                "Content-Type",
                &format!("multipart/form-data; boundary={BOUNDARY}"),
            )
            .send(&multipart(&metadata, &modules)),
        &format!("upload worker {}", config.name),
    )?;
    println!("uploaded {}", config.name);
    let crons: Vec<Value> = config
        .triggers
        .crons
        .iter()
        .map(|cron| json!({ "cron": cron }))
        .collect();
    checked(
        agent()
            .put(&format!(
                "{account}/workers/scripts/{}/schedules",
                config.name
            ))
            .header("Authorization", &authorization)
            .header("Content-Type", "application/json")
            .send(Value::Array(crons).to_string()),
        &format!("set the cron triggers of {}", config.name),
    )?;

    for route in config.routes.iter().filter(|route| route.custom_domain) {
        let zone = zone_id(&token, &route.pattern)?;
        checked(
            agent().put(&format!("{account}/workers/domains"))
                .header("Authorization", &authorization)
                .header("Content-Type", "application/json")
            .send(json!({ "hostname": route.pattern, "service": config.name, "environment": "production", "zone_id": zone }).to_string()),
            &format!("attach {} to {}", route.pattern, config.name),
        )?;
        println!("serving {}", route.pattern);
    }

    Ok(())
}

fn secret(arguments: &[String]) -> Result<(), String> {
    let [directory, name] = arguments else {
        return Err(USAGE.into());
    };

    let config = load(Path::new(directory))?;
    let mut value = String::new();
    std::io::stdin()
        .read_to_string(&mut value)
        .map_err(|error| format!("Failed to read secret {name} from stdin: {error}"))?;
    let token = token()?;
    checked(
        agent().put(&format!(
            "{API}/accounts/{}/workers/scripts/{}/secrets",
            config.account_id, config.name
        ))
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .send(json!({ "name": name, "text": value.trim_end_matches('\n'), "type": "secret_text" }).to_string()),
        &format!("store secret {name} on {}", config.name),
    )?;
    println!("stored {name} on {}", config.name);

    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments.first().map(String::as_str) {
        Some("build") => build(&arguments[1..]),
        Some("deploy") => deploy(&arguments[1..]),
        Some("migrate") => migrate(&arguments[1..]),
        Some("secret") => secret(&arguments[1..]),
        Some("limits") => crate::cloudflare_limits::run(&arguments[1..]),
        _ => Err(USAGE.into()),
    }
}
