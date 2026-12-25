use astral_tools::worker::{
    bindings, content_type, metadata, multipart, pending_migrations, read_config, recorded, shim,
    unseen,
};

const CONFIG: &str = r#"
name = "astral-api"
main = "build/worker/shim.mjs"
compatibility_date = "2026-11-01"
account_id = "account"
routes = [{ pattern = "api.astral.llc", custom_domain = true }]

[triggers]
crons = ["*/15 * * * *"]

[[kv_namespaces]]
binding = "LINKS"
id = "kv-id"

[[d1_databases]]
binding = "INSTALLS"
database_name = "astral-installs"
database_id = "d1-id"

[[r2_buckets]]
binding = "BUILDS"
bucket_name = "builds"

[[ratelimits]]
name = "REPORT_LIMIT"
namespace_id = "1001"
simple = { limit = 5, period = 60 }

[[durable_objects.bindings]]
name = "GATEWAY"
class_name = "Gateway"

[[migrations]]
tag = "v1"
new_sqlite_classes = ["Gateway"]

[[migrations]]
tag = "v2"
new_sqlite_classes = ["Other"]
"#;

#[test]
fn reads_the_worker_config_into_api_bindings() {
    let config = read_config(CONFIG).expect("config");
    assert_eq!(config.name, "astral-api");
    assert_eq!(config.triggers.crons, ["*/15 * * * *"]);
    assert!(config.routes[0].custom_domain);
    let bindings = bindings(&config);
    assert_eq!(bindings[0]["type"], "kv_namespace");
    assert_eq!(bindings[0]["namespace_id"], "kv-id");
    assert_eq!(bindings[1]["type"], "d1");
    assert_eq!(bindings[1]["id"], "d1-id");
    assert_eq!(bindings[2]["type"], "r2_bucket");
    assert_eq!(bindings[2]["bucket_name"], "builds");
    assert_eq!(bindings[3]["simple"]["period"], 60);
    assert_eq!(bindings[4]["type"], "durable_object_namespace");
    assert_eq!(bindings[4]["class_name"], "Gateway");
    let metadata = metadata(&config);
    assert_eq!(metadata["main_module"], "index.js");
    assert_eq!(metadata["keep_bindings"][0], "secret_text");
}

#[test]
fn uploads_only_the_migrations_that_are_missing() {
    let config = read_config(CONFIG).expect("config");
    let first = pending_migrations(&config, None).expect("migrations");
    assert_eq!(first["new_tag"], "v2");
    assert_eq!(first["steps"].as_array().map(Vec::len), Some(2));
    assert!(first.get("old_tag").is_none());
    let second = pending_migrations(&config, Some("v1")).expect("migrations");
    assert_eq!(second["old_tag"], "v1");
    assert_eq!(second["steps"][0]["new_sqlite_classes"][0], "Other");
    assert!(pending_migrations(&config, Some("v2")).is_none());
}

#[test]
fn the_shim_exports_durable_objects() {
    let text = shim(&["fetch"], &["Gateway"]);
    assert!(text.contains("export const Gateway = glue.Gateway;"));
    assert!(text.contains("glue.fetch(event, env, context)"));
}

#[test]
fn multipart_carries_metadata_then_each_module() {
    let config = read_config(CONFIG).expect("config");
    let body = multipart(
        &metadata(&config),
        &[
            ("index.js".into(), b"export default {}".to_vec()),
            ("index_bg.wasm".into(), vec![0, 97, 115, 109]),
        ],
    );
    let text = String::from_utf8_lossy(&body);
    let metadata_at = text.find("name=\"metadata\"").expect("metadata part");
    let module_at = text.find("name=\"index.js\"").expect("module part");
    assert!(metadata_at < module_at);
    assert!(text.contains("Content-Type: application/wasm"));
    assert!(text.trim_end().ends_with("--"));
    assert_eq!(content_type("index.js"), "application/javascript+module");
}

#[test]
fn only_migrations_the_database_has_not_seen_are_run() {
    let file = |name: &str| (name.to_owned(), "CREATE TABLE a (b);\n".to_owned());
    let left = unseen(
        vec![file("0001_a.sql"), file("0002_b.sql"), file("0003_c.sql")],
        &["0001_a.sql".to_owned(), "0002_b.sql".to_owned()],
    );
    assert_eq!(left, [file("0003_c.sql")]);
    assert_eq!(
        recorded(&left[0].0, &left[0].1),
        "CREATE TABLE a (b);\nINSERT INTO d1_migrations (name) VALUES ('0003_c.sql');"
    );
}
