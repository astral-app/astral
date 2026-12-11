use astral_core::app::host::Reply;

#[cfg(astral_swift)]
mod linked {
    use core::ffi::{CStr, c_char};
    use std::ffi::CString;

    use astral_core::app;
    use serde_json::json;

    type Finished = extern "C" fn(u64, *const c_char, *const c_char);
    type ToolCall = extern "C" fn(u64, *const c_char, *const c_char) -> *mut c_char;
    type ToolAnswerFree = extern "C" fn(*mut c_char);

    unsafe extern "C" {
        fn astral_ai_availability() -> i32;
        fn astral_ai_generate(
            request: u64,
            prompt: *const c_char,
            instructions: *const c_char,
            maximum_tokens: i32,
            spec: *const c_char,
            finished: Finished,
            tool_call: ToolCall,
            tool_answer_free: ToolAnswerFree,
        );
    }

    fn owned(text: *const c_char) -> Option<String> {
        (!text.is_null()).then(|| {
            unsafe { CStr::from_ptr(text) }
                .to_string_lossy()
                .into_owned()
        })
    }

    extern "C" fn finished(request: u64, text: *const c_char, error: *const c_char) {
        let result = match (owned(text), owned(error)) {
            (Some(text), _) => json!({ "text": text }),
            (None, Some(error)) => json!({ "error": error }),
            (None, None) => json!({ "error": "the model returned nothing" }),
        };
        app::complete_ai_generation(request, &result);
    }

    extern "C" fn tool_call(
        request: u64,
        name: *const c_char,
        arguments: *const c_char,
    ) -> *mut c_char {
        let name = owned(name).unwrap_or_default();
        let arguments = owned(arguments).unwrap_or_default();
        let answer = app::ai_tool_call(request, &name, &arguments).replace('\0', "");

        CString::new(answer).unwrap_or_default().into_raw()
    }

    extern "C" fn tool_answer_free(answer: *mut c_char) {
        if !answer.is_null() {
            drop(unsafe { CString::from_raw(answer) });
        }
    }

    pub fn availability_code() -> i32 {
        unsafe { astral_ai_availability() }
    }

    pub fn generate(
        request: u64,
        prompt: &str,
        instructions: &str,
        maximum_tokens: i64,
        spec: &str,
    ) -> bool {
        let (Ok(prompt), Ok(instructions), Ok(spec)) = (
            CString::new(prompt),
            CString::new(instructions),
            CString::new(spec),
        ) else {
            return false;
        };
        let maximum_tokens = i32::try_from(maximum_tokens.clamp(0, 4096)).unwrap_or(0);
        unsafe {
            astral_ai_generate(
                request,
                prompt.as_ptr(),
                instructions.as_ptr(),
                maximum_tokens,
                spec.as_ptr(),
                finished,
                tool_call,
                tool_answer_free,
            );
        }

        true
    }
}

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
