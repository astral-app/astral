use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

const PROBE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../packages/e2e/plugins/probe"
);
const PROBE_PAGE: &str = "astral://settings/plugins/plugin:astral.e2e-probe";
const LOUD: &str = "id:astral.row.setting.loud";

struct Agent {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
        .port()
}

impl Agent {
    fn start() -> Agent {
        let program = std::env::var_os("NEXTEST_BIN_EXE_astral")
            .unwrap_or_else(|| env!("CARGO_BIN_EXE_astral").into());
        let mut child = Command::new(program)
            .arg("mcp")
            .env("ASTRAL_STUDIO_PORT", free_port().to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the MCP server");
        let input = child.stdin.take().expect("input");
        let output = BufReader::new(child.stdout.take().expect("output"));

        Agent {
            child,
            input,
            output,
        }
    }

    fn call(&mut self, name: &str, arguments: &Value) -> Result<Value, String> {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": arguments}});
        writeln!(self.input, "{request}").expect("a request");
        let mut line = String::new();
        self.output.read_line(&mut line).expect("a reply");
        let reply: Value = serde_json::from_str(&line).expect("JSON");
        let result = &reply["result"];
        let text = result["content"][0]["text"].as_str().expect("text");

        if result["isError"] == true {
            return Err(text.to_owned());
        }

        Ok(serde_json::from_str(text).expect("an object"))
    }

    fn does(&mut self, name: &str, arguments: &Value) -> Value {
        self.call(name, arguments)
            .unwrap_or_else(|error| panic!("{name}: {error}"))
    }
}

fn is_loud(seen: &Value) -> bool {
    seen["screen"]
        .as_array()
        .expect("lines")
        .iter()
        .any(|line| line["id"] == "astral.row.setting.loud" && line["on"] == true)
}

#[test]
fn an_agent_uses_rewinds_and_compares_the_simulated_phone() {
    let mut agent = Agent::start();

    let early = agent.call("sim_tap", &json!({ "locator": LOUD }));
    assert!(early.expect_err("no phone").contains("sim_start"));

    agent.does("sim_start", &json!({ "plugins": [PROBE] }));
    agent.does("sim_open", &json!({ "target": PROBE_PAGE }));
    let quiet = agent.does(
        "sim_tap",
        &json!({ "locator": "id:astral.row.open-settings" }),
    );
    assert!(!is_loud(&quiet), "{quiet}");

    let lost = agent.call("sim_tap", &json!({ "locator": "id:no.such.control" }));
    assert!(lost.expect_err("no control").contains("no.such.control"));

    let loud = agent.does("sim_tap", &json!({ "locator": LOUD }));
    assert!(is_loud(&loud), "{loud}");

    let compared = agent.does(
        "sim_compare",
        &json!({ "before": quiet["moment"], "after": loud["moment"] }),
    );
    let named = compared["differences"].to_string();
    assert!(named.contains("loud"), "{compared}");

    let then = agent.does("sim_read", &json!({ "moment": quiet["moment"] }));
    assert!(!is_loud(&then), "{then}");

    let history = agent.does("sim_history", &json!({ "after": quiet["moment"] }));
    assert!(
        history
            .as_array()
            .is_some_and(|moments| !moments.is_empty())
    );

    let rewound = agent.does("sim_rewind", &json!({ "moment": quiet["moment"] }));
    assert!(!is_loud(&rewound), "{rewound}");

    assert_eq!(agent.does("sim_stop", &json!({}))["stopped"], true);

    let unknown = agent.call("sim_start", &json!({ "scene": "elsewhere" }));
    assert!(unknown.expect_err("no such scene").contains("moderator"));

    agent.does("sim_start", &json!({}));
    let sent = agent.does(
        "sim_type",
        &json!({ "locator": "id:composer", "text": "hi from an agent", "submit": true }),
    );
    assert_eq!(sent["touched"], "composer");
    let read = agent.does("sim_read", &json!({ "containing": "hi from an agent" }));
    assert_eq!(read["screen"][0]["text"], "hi from an agent", "{read}");
}
