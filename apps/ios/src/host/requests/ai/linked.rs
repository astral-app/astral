use astral_core::app;
use serde_json::json;

#[swift_bridge::bridge]
mod bridge {
    extern "Rust" {
        fn ai_finished(request: u64, text: Option<String>, error: Option<String>);
        fn ai_tool_call(request: u64, name: String, arguments: String) -> String;
    }

    extern "Swift" {
        fn ai_availability() -> i32;
        fn ai_generate(
            request: u64,
            prompt: String,
            instructions: String,
            maximum_tokens: i32,
            specification: String,
        );
    }
}

fn ai_finished(request: u64, text: Option<String>, error: Option<String>) {
    let result = match (text, error) {
        (Some(text), _) => json!({ "text": text }),
        (None, Some(error)) => json!({ "error": error }),
        (None, None) => json!({ "error": "the model returned nothing" }),
    };
    app::complete_ai_generation(request, &result);
}

fn ai_tool_call(request: u64, name: String, arguments: String) -> String {
    app::ai_tool_call(request, &name, &arguments)
}

pub fn availability_code() -> i32 {
    bridge::ai_availability()
}

pub fn generate(
    request: u64,
    prompt: &str,
    instructions: &str,
    maximum_tokens: i64,
    spec: &str,
) -> bool {
    let maximum_tokens = i32::try_from(maximum_tokens.clamp(0, 4096)).unwrap_or(0);
    bridge::ai_generate(
        request,
        prompt.to_owned(),
        instructions.to_owned(),
        maximum_tokens,
        spec.to_owned(),
    );

    true
}
