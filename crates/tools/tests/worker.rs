use astral_tools::worker::{bindings, content_type, metadata, multipart, read_config};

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
    let metadata = metadata(&config);
    assert_eq!(metadata["main_module"], "index.js");
    assert_eq!(metadata["keep_bindings"][0], "secret_text");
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
