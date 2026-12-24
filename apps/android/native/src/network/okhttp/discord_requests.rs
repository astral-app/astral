use astral_core::app::{self, CompletedRequest};
use jni::errors::Result;
use jni::objects::JObject;
use jni::{Env, JavaVM};
use serde_json::{Map, Value};

use crate::host::content;
use crate::phoenix::classes::{self, local};
use crate::runtime::{java, reflection};

use super::bodies::body_text;
use super::headers::request_headers;
use super::interceptor::logged;
use super::requests::{new_request, request_body};
use super::responses::read_response;
use super::{API_PREFIX, DROPPED_TEMPLATE_HEADERS, NOT_READY, TEMPLATE, Template, shape};

struct DiscordAnswer {
    status: i32,
    url: String,
    headers: String,
    body: String,
}

fn api_base(template_url: &str) -> Option<String> {
    let address = template_url.split('?').next().unwrap_or_default();
    let start = address.find(API_PREFIX)?;
    let after = start + API_PREFIX.len();
    let end = address[after..]
        .find('/')
        .map_or(address.len(), |offset| after + offset);

    Some(address[..end].to_owned())
}

fn template_headers(
    env: &mut Env,
    template: &JObject,
    body: &str,
) -> Result<Vec<(String, String)>> {
    let mut headers: Vec<(String, String)> = request_headers(env, template)?
        .into_iter()
        .filter(|(name, _)| !DROPPED_TEMPLATE_HEADERS.contains(&name.to_ascii_lowercase().as_str()))
        .collect();

    if !body.is_empty() {
        headers.push(("Content-Type".into(), "application/json".into()));
    }

    Ok(headers)
}

fn new_call<'local>(
    env: &mut Env<'local>,
    template: &Template,
    request: &JObject,
) -> Result<JObject<'local>> {
    let classes = classes::classes()?;
    let client_type = local(env, &classes.client)?;
    let request_type = local(env, &classes.request)?;
    let boolean = reflection::primitive(env, "java/lang/Boolean")?;
    let call_class = local(env, &template.call_class)?;

    for constructor in reflection::declared_constructors(env, &call_class)? {
        let parameters = reflection::parameter_types(env, &constructor)?;

        if parameters.len() == 3
            && reflection::same(env, &parameters[0], &client_type)?
            && reflection::same(env, &parameters[1], &request_type)?
            && reflection::same(env, &parameters[2], &boolean)?
        {
            let no = java::boxed_bool(env, false)?;
            return reflection::construct(
                env,
                &constructor,
                &[template.client.as_obj(), request, &no],
            );
        }
    }

    Err(reflection::missing("Phoenix's call constructor"))
}

fn execute_method<'local>(env: &mut Env<'local>, call_class: &JObject) -> Result<JObject<'local>> {
    let shape = shape()?;
    let response = local(env, &shape.response)?;
    let mut candidates = Vec::new();

    for method in reflection::declared_methods(env, call_class)? {
        if reflection::is_static(env, &method)?
            || !reflection::parameter_types(env, &method)?.is_empty()
        {
            continue;
        }

        let returned = reflection::return_type(env, &method)?;

        if reflection::same(env, &returned, &response)? {
            let name = reflection::member_name(env, &method)?;
            candidates.push((name, method));
        }
    }

    candidates.sort_by(|first, second| first.0.cmp(&second.0));

    candidates
        .into_iter()
        .next()
        .map(|(_, method)| method)
        .ok_or_else(|| reflection::missing("Phoenix's call execute method"))
}

fn headers_json(headers: &[(String, String)]) -> String {
    let fields: Map<String, Value> = headers
        .iter()
        .map(|(name, value)| (name.clone(), Value::String(value.clone())))
        .collect();

    Value::Object(fields).to_string()
}

fn execute_discord_request(
    env: &mut Env,
    method: &str,
    path: &str,
    body: &str,
) -> Result<Option<DiscordAnswer>> {
    let Some(template) = TEMPLATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
    else {
        return Ok(None);
    };

    let shape = shape()?;
    let template_url = reflection::get(env, shape.request_url.as_obj(), template.request.as_obj())?;

    if template_url.is_null() {
        return Ok(None);
    }

    let Some(base) = api_base(&reflection::to_text(env, &template_url)?) else {
        return Ok(None);
    };

    let address = format!("{base}{path}");
    let headers = template_headers(env, template.request.as_obj(), body)?;

    let content = if body.is_empty() {
        JObject::null()
    } else {
        request_body(env, body.as_bytes())?
    };

    let request = new_request(env, &template_url, &address, method, &headers, &content)?;
    let call = new_call(env, &template, &request)?;
    let call_class = local(env, &template.call_class)?;
    let execute = execute_method(env, &call_class)?;
    let response = reflection::invoke(env, &execute, &call, &[])?;

    if response.is_null() {
        return Ok(None);
    }

    let read = read_response(env, &response).and_then(|read| {
        let text = body_text(env, &read.body)?;
        Ok(DiscordAnswer {
            status: read.status,
            url: address,
            headers: headers_json(&read.headers),
            body: text,
        })
    });

    let pending = env.exception_occurred();

    if pending.is_some() {
        env.exception_clear();
    }

    if env.is_instance_of(&response, jni::jni_str!("java/io/Closeable"))? {
        content::close(env, &response);
    }

    if let Some(pending) = pending {
        env.throw(pending)?;
    }

    read.map(Some)
}

fn not_ready(request: u64) -> CompletedRequest {
    CompletedRequest {
        request,
        status: 0,
        ok: false,
        url: String::new(),
        headers: "{}".into(),
        body: String::new(),
        body_base64: None,
        error: Some(NOT_READY.into()),
    }
}

fn direct(request: u64, method: &str, path: &str, body: &str) -> CompletedRequest {
    let Some(answer) = app::discord::perform_direct(method, path, body) else {
        return not_ready(request);
    };

    let text = |field: &str| answer[field].as_str().unwrap_or_default().to_owned();

    CompletedRequest {
        request,
        status: answer["status"].as_i64().unwrap_or_default(),
        ok: answer["ok"].as_bool().unwrap_or_default(),
        url: text("url"),
        headers: answer["headers"].to_string(),
        body: text("body"),
        body_base64: answer["body_base64"].as_str().map(str::to_owned),
        error: answer["error"].as_str().map(str::to_owned),
    }
}

fn discord_request(
    vm: &JavaVM,
    request: u64,
    method: &str,
    path: &str,
    body: &str,
) -> CompletedRequest {
    java::attached(vm, |env| {
        let outcome = execute_discord_request(env, method, path, body);

        let Some(Some(answer)) = logged(env, &format!("send Discord request {request}"), outcome)
        else {
            return direct(request, method, path, body);
        };

        CompletedRequest {
            request,
            status: i64::from(answer.status),
            ok: (200..300).contains(&answer.status),
            url: answer.url,
            headers: answer.headers,
            body: answer.body,
            body_base64: None,
            error: None,
        }
    })
    .unwrap_or_else(|_| not_ready(request))
}

pub fn send_discord_request(vm: JavaVM, request: u64, method: String, path: String, body: String) {
    let spawned = std::thread::Builder::new()
        .name("astral-discord-request".into())
        .spawn(move || app::complete_request(discord_request(&vm, request, &method, &path, &body)));

    if spawned.is_err() {
        app::complete_request(not_ready(request));
    }
}
