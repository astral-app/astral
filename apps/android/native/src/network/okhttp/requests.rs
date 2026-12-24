use astral_core::lua::host::http::HttpRequest;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JClass, JObject, JValue};

use crate::phoenix::classes::{self, local};
use crate::runtime::{java, reflection};

use super::bodies::fill_body;
use super::headers::new_headers;
use super::shape;
use super::shape::string_class;
use super::urls::url_like;

const PLACEHOLDER: &str = "x";

fn body_factory_matches(env: &mut Env, method: &JObject, body_type: &JClass) -> Result<bool> {
    let string = string_class(env)?;
    let parameters = reflection::parameter_types(env, method)?;

    if parameters.len() != 2 {
        return Ok(false);
    }

    let mut strings = 0;

    for parameter in &parameters {
        if reflection::is_primitive(env, parameter)? {
            return Ok(false);
        }

        if reflection::same(env, parameter, &string)? {
            strings += 1;
        }
    }

    let returned = reflection::return_type(env, method)?;

    Ok(strings == 1 && reflection::assignable(env, body_type, &returned)?)
}

fn body_factory<'local>(
    env: &mut Env<'local>,
    body_type: &JClass,
) -> Result<(JObject<'local>, JObject<'local>)> {
    for method in reflection::declared_methods(env, body_type)? {
        if reflection::is_static(env, &method)? && body_factory_matches(env, &method, body_type)? {
            return Ok((JObject::null(), method));
        }
    }

    let type_name = reflection::class_name(env, body_type)?;

    for field in reflection::declared_fields(env, body_type)? {
        if !reflection::is_static(env, &field)? {
            continue;
        }

        let kind = reflection::field_type(env, &field)?;

        if reflection::same(env, &kind, body_type)?
            || !reflection::class_name(env, &kind)?.starts_with(&type_name)
        {
            continue;
        }

        env.call_method(
            &field,
            jni::jni_str!("setAccessible"),
            jni::jni_sig!("(Z)V"),
            &[JValue::Bool(true)],
        )?;
        let companion = reflection::get(env, &field, &JObject::null())?;

        if companion.is_null() {
            continue;
        }

        let companion_class = reflection::class_of(env, &companion)?;

        for method in reflection::declared_methods(env, &companion_class)? {
            if !reflection::is_static(env, &method)?
                && body_factory_matches(env, &method, body_type)?
            {
                return Ok((companion, method));
            }
        }
    }

    Err(reflection::missing("Phoenix's request body factory"))
}

fn text_body<'local>(env: &mut Env<'local>, content: &str) -> Result<JObject<'local>> {
    let body_type = reflection::field_type(env, shape()?.request_body.as_obj())?;
    let (owner, factory) = body_factory(env, &body_type)?;
    let string = string_class(env)?;
    let content = java::string(env, content)?;
    let mut arguments = Vec::new();

    for parameter in reflection::parameter_types(env, &factory)? {
        arguments.push(if reflection::same(env, &parameter, &string)? {
            env.new_local_ref(&content)?
        } else {
            JObject::null()
        });
    }

    let references: Vec<&JObject> = arguments.iter().collect();

    reflection::invoke(env, &factory, &owner, &references)
}

pub(super) fn request_body<'local>(
    env: &mut Env<'local>,
    content: &[u8],
) -> Result<JObject<'local>> {
    if let Ok(text) = std::str::from_utf8(content) {
        return text_body(env, text);
    }

    let body = text_body(env, &PLACEHOLDER.repeat(content.len()))?;
    fill_body(env, &body, content)?;

    Ok(body)
}

fn changed_body<'local>(
    env: &mut Env<'local>,
    sent: &JObject,
    sent_bytes: &[u8],
    changed: &[u8],
) -> Result<JObject<'local>> {
    if sent_bytes == changed {
        return env.new_local_ref(sent);
    }

    request_body(env, changed)
}

pub(super) fn new_request<'local>(
    env: &mut Env<'local>,
    template: &JObject,
    address: &str,
    method: &str,
    headers: &[(String, String)],
    body: &JObject,
) -> Result<JObject<'local>> {
    let shape = shape()?;
    let classes = classes::classes()?;
    let request_type = local(env, &classes.request)?;
    let url_type = local(env, &classes.url)?;
    let url = url_like(env, template, address)?;
    let header_object = new_headers(env, headers)?;
    let headers_type = reflection::class_of(env, &header_object)?;
    let body_type = reflection::field_type(env, shape.request_body.as_obj())?;

    let string = string_class(env)?;
    let map = env.find_class(jni::jni_str!("java/util/Map"))?;
    let method = java::string(env, method)?;

    for constructor in reflection::declared_constructors(env, &request_type)? {
        let parameters = reflection::parameter_types(env, &constructor)?;
        let mut seen = [false; 4];

        for parameter in &parameters {
            for (slot, kind) in [&url_type, &string, &headers_type, &body_type]
                .into_iter()
                .enumerate()
            {
                if reflection::same(env, parameter, kind)? {
                    seen[slot] = true;
                }
            }
        }

        if seen != [true; 4] {
            continue;
        }

        let mut arguments = Vec::new();

        for parameter in &parameters {
            let argument = if reflection::same(env, parameter, &url_type)? {
                env.new_local_ref(&url)?
            } else if reflection::same(env, parameter, &string)? {
                env.new_local_ref(&method)?
            } else if reflection::same(env, parameter, &headers_type)? {
                env.new_local_ref(&header_object)?
            } else if reflection::same(env, parameter, &body_type)? {
                env.new_local_ref(body)?
            } else if reflection::assignable(env, &map, parameter)? {
                env.new_object(
                    jni::jni_str!("java/util/LinkedHashMap"),
                    jni::jni_sig!("()V"),
                    &[],
                )?
            } else {
                JObject::null()
            };

            arguments.push(argument);
        }

        let references: Vec<&JObject> = arguments.iter().collect();
        return reflection::construct(env, &constructor, &references);
    }

    Err(reflection::missing("Phoenix's request constructor"))
}

pub(super) fn rebuilt_request<'local>(
    env: &mut Env<'local>,
    request: &JObject,
    changed: &HttpRequest,
    sent_bytes: &[u8],
) -> Result<JObject<'local>> {
    let shape = shape()?;
    let template = reflection::get(env, shape.request_url.as_obj(), request)?;

    if template.is_null() {
        return Err(reflection::missing("Phoenix request URL"));
    }

    let sent = reflection::get(env, shape.request_body.as_obj(), request)?;
    let body = changed_body(env, &sent, sent_bytes, &changed.body)?;

    new_request(
        env,
        &template,
        &changed.url,
        &changed.method,
        &changed.headers,
        &body,
    )
}
