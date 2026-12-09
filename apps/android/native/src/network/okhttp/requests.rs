use astral_core::lua::host::http::HttpRequest;
use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::{JClass, JObject, JValue};

use crate::host::content;
use crate::phoenix::classes::{self, local};
use crate::runtime::{java, reflection};

use super::shape;
use super::shape::string_class;
use super::urls::url_like;

fn body_factory_matches(env: &mut JNIEnv, method: &JObject, body_type: &JClass) -> Result<bool> {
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
    env: &mut JNIEnv<'local>,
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

        env.call_method(&field, "setAccessible", "(Z)V", &[JValue::Bool(1)])?;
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

fn request_body<'local>(
    env: &mut JNIEnv<'local>,
    body_type: &JClass,
    content: &str,
) -> Result<JObject<'local>> {
    let (owner, factory) = body_factory(env, body_type)?;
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

fn string_array<'local>(
    env: &mut JNIEnv<'local>,
    headers: &[(String, String)],
) -> Result<JObject<'local>> {
    let flat: Vec<&str> = headers
        .iter()
        .flat_map(|(name, value)| [name.as_str(), value.as_str()])
        .collect();

    Ok(JObject::from(content::strings(env, &flat)?))
}

pub(super) fn new_request<'local>(
    env: &mut JNIEnv<'local>,
    template: &JObject,
    address: &str,
    method: &str,
    headers: &[(String, String)],
    body: Option<&str>,
) -> Result<JObject<'local>> {
    let shape = shape()?;
    let classes = classes::classes()?;
    let request_type = local(env, &classes.request)?;
    let url_type = local(env, &classes.url)?;
    let url = url_like(env, template, address)?;
    let headers_type = reflection::field_type(env, shape.request_headers.as_obj())?;
    let strings_class = env.find_class("[Ljava/lang/String;")?;
    let mut header_constructor = None;

    for constructor in reflection::declared_constructors(env, &headers_type)? {
        let parameters = reflection::parameter_types(env, &constructor)?;

        if parameters.len() == 1 && reflection::same(env, &parameters[0], &strings_class)? {
            header_constructor = Some(constructor);
            break;
        }
    }

    let header_constructor =
        header_constructor.ok_or_else(|| reflection::missing("Phoenix's headers constructor"))?;
    let header_values = string_array(env, headers)?;
    let header_object = reflection::construct(env, &header_constructor, &[&header_values])?;
    let body_type = reflection::field_type(env, shape.request_body.as_obj())?;

    let body = match body {
        Some(body) => request_body(env, &body_type, body)?,
        None => JObject::null(),
    };

    let string = string_class(env)?;
    let map = env.find_class("java/util/Map")?;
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
                env.new_local_ref(&body)?
            } else if reflection::assignable(env, &map, parameter)? {
                env.new_object("java/util/LinkedHashMap", "()V", &[])?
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
    env: &mut JNIEnv<'local>,
    request: &JObject,
    changed: &HttpRequest,
) -> Result<JObject<'local>> {
    let shape = shape()?;
    let template = reflection::get(env, shape.request_url.as_obj(), request)?;

    if template.is_null() {
        return Err(reflection::missing("Phoenix request URL"));
    }

    let body = String::from_utf8_lossy(&changed.body).into_owned();
    let body = (!body.is_empty()).then_some(body.as_str());

    new_request(
        env,
        &template,
        &changed.url,
        &changed.method,
        &changed.headers,
        body,
    )
}
