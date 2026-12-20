use astral_core::app::host::Reply;

#[cfg(astral_swift)]
mod linked;

const REASONS: [&str; 6] = [
    "available",
    "unsupported_system",
    "device_not_eligible",
    "intelligence_off",
    "model_not_ready",
    "unavailable",
];

fn availability_code() -> i32 {
    #[cfg(astral_swift)]
    return linked::availability_code();

    #[cfg(not(astral_swift))]
    1
}

pub(super) fn availability() -> Reply {
    let code = availability_code();
    let reason = usize::try_from(code)
        .ok()
        .and_then(|index| REASONS.get(index))
        .copied()
        .unwrap_or("unavailable");

    Reply::Text(Some(
        serde_json::json!({ "available": code == 0, "reason": reason, "provider": "apple" })
            .to_string(),
    ))
}

pub(super) fn generate(
    request: u64,
    prompt: &str,
    instructions: &str,
    maximum_tokens: i64,
    spec: &str,
) -> Reply {
    if availability_code() != 0 {
        return Reply::Flag(false);
    }

    #[cfg(astral_swift)]
    return Reply::Flag(linked::generate(
        request,
        prompt,
        instructions,
        maximum_tokens,
        spec,
    ));

    #[cfg(not(astral_swift))]
    {
        let _ = (request, prompt, instructions, maximum_tokens, spec);
        Reply::Flag(false)
    }
}
