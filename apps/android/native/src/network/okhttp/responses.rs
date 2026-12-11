use astral_core::app::exchange;
use astral_core::lua::host::http::HttpResponse;
use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::JObject;

use crate::phoenix::classes::{self, local};
use crate::runtime::{java, reflection};

use super::bodies::{body_content_type, body_text};
use super::headers::{header_texts, header_value, pairs};
use super::shape::{empty_stream, headers_field, int_class, string_class};
use super::{ReadResponse, shape};

fn response_body<'local>(
    env: &mut JNIEnv<'local>,
    content_type: Option<&str>,
    bytes: &[u8],
) -> Result<JObject<'local>> {
    let shape = shape()?;
    let stream = empty_stream(env, bytes)?;
    let source = reflection::invoke(
        env,
        shape.source_of_stream.as_obj(),
        &JObject::null(),
        &[&stream],
    )?;
    let buffered = reflection::invoke(
        env,
        shape.buffered_source.as_obj(),
        &JObject::null(),
        &[&source],
    )?;

    let content_type = match content_type {
        Some(kind) => java::string(env, kind)?,
        None => JObject::null(),
    };

    let length = reflection::boxed_long(env, i64::try_from(bytes.len()).unwrap_or(i64::MAX))?;
    let one = java::boxed_int(env, 1)?;

    reflection::construct(
        env,
        shape.body_constructor.as_obj(),
        &[&content_type, &length, &buffered, &one],
    )
}

fn response<'local>(
    env: &mut JNIEnv<'local>,
    request: &JObject,
    status: i32,
    message: &str,
    content_type: Option<&str>,
    body: &[u8],
) -> Result<JObject<'local>> {
    let shape = shape()?;
    let classes = classes::classes()?;
    let builder_class = local(env, &classes.response_builder)?;
    let builder = env.new_object(&builder_class, "()V", &[])?;
    reflection::set(env, shape.builder_request.as_obj(), &builder, request)?;
    reflection::set(
        env,
        shape.builder_protocol.as_obj(),
        &builder,
        shape.http11.as_obj(),
    )?;
    reflection::set_int(env, shape.builder_code.as_obj(), &builder, status)?;
    let message = java::string(env, message)?;
    reflection::set(env, shape.builder_message.as_obj(), &builder, &message)?;
    let body = response_body(env, content_type, body)?;
    reflection::set(env, shape.builder_body.as_obj(), &builder, &body)?;

    reflection::invoke(env, shape.build.as_obj(), &builder, &[])
}

pub(super) fn no_content<'local>(
    env: &mut JNIEnv<'local>,
    request: &JObject,
) -> Result<JObject<'local>> {
    response(env, request, 204, "No Content", None, &[])
}

pub(super) fn local_response<'local>(
    env: &mut JNIEnv<'local>,
    request: &JObject,
    answer: &HttpResponse,
) -> Result<JObject<'local>> {
    let status = i32::try_from(answer.status).unwrap_or(200);

    response(
        env,
        request,
        status,
        "OK",
        header_value(&answer.headers, "content-type"),
        &answer.body,
    )
}

pub(super) fn read_response<'local>(
    env: &mut JNIEnv<'local>,
    response: &JObject,
) -> Result<ReadResponse<'local>> {
    let shape = shape()?;
    let class = reflection::class_of(env, response)?;
    let body_base = local(env, &shape.body_base)?;
    let body_field = reflection::typed_field(env, &class, &body_base)?;
    let body = reflection::get(env, &body_field, response)?;
    let int = int_class(env)?;
    let status_field = reflection::typed_field(env, &class, &int)?;
    let status = reflection::get_int(env, &status_field, response)?;

    let headers = match headers_field(env, &class)? {
        Some(field) => {
            let headers = reflection::get(env, &field, response)?;
            pairs(&header_texts(env, &headers)?)
        }
        None => Vec::new(),
    };

    Ok(ReadResponse {
        body,
        status,
        headers,
    })
}

fn rebuilt_response<'local>(
    env: &mut JNIEnv<'local>,
    response: JObject<'local>,
    status: i32,
    content_type: Option<&str>,
    body: &[u8],
) -> Result<JObject<'local>> {
    let shape = shape()?;
    let class = reflection::class_of(env, &response)?;
    let new_builder = reflection::method_named(env, &class, "i", &[])?;
    let builder = reflection::invoke(env, &new_builder, &response, &[])?;

    if builder.is_null() {
        return Ok(response);
    }

    let builder_class = reflection::class_of(env, &builder)?;
    let headers_field = reflection::named_field(env, &builder_class, "f")?;
    let headers = reflection::get(env, &headers_field, &builder)?;
    let headers_class = reflection::class_of(env, &headers)?;
    let string = string_class(env)?;
    let remove = header_remover(env, &headers_class, &string)?;

    for name in ["Content-Encoding", "Content-Length"] {
        let name = java::string(env, name)?;
        reflection::invoke(env, &remove, &headers, &[&name])?;
    }

    let int = int_class(env)?;
    let code = reflection::typed_field(env, &builder_class, &int)?;
    reflection::set_int(env, &code, &builder, status)?;
    let body_base = local(env, &shape.body_base)?;
    let body_field = reflection::typed_field(env, &builder_class, &body_base)?;
    let replacement = response_body(env, content_type, body)?;
    reflection::set(env, &body_field, &builder, &replacement)?;
    let build = reflection::method_named(env, &builder_class, "a", &[])?;
    let built = reflection::invoke(env, &build, &builder, &[])?;

    Ok(if built.is_null() { response } else { built })
}

pub(super) fn finished_response<'local>(
    env: &mut JNIEnv<'local>,
    response: JObject<'local>,
    exchange_id: u64,
) -> Result<JObject<'local>> {
    let read = read_response(env, &response)?;

    if read.body.is_null() {
        exchange::abandon(exchange_id);
        return Ok(response);
    }

    let content = body_text(env, &read.body)?.into_bytes();
    let content_type = body_content_type(env, &read.body)?;

    let unchanged = HttpResponse {
        status: i64::from(read.status),
        headers: read.headers,
        body: content.clone(),
    };

    match exchange::finish_response(exchange_id, unchanged) {
        None => rebuilt_response(
            env,
            response,
            read.status,
            content_type.as_deref(),
            &content,
        ),
        Some(changed) => {
            let kind = header_value(&changed.headers, "content-type")
                .map(str::to_owned)
                .or(content_type);
            let status = i32::try_from(changed.status).unwrap_or(read.status);
            rebuilt_response(env, response, status, kind.as_deref(), &changed.body)
        }
    }
}

fn header_remover<'local>(
    env: &mut JNIEnv<'local>,
    headers: &JObject,
    string: &JObject,
) -> Result<JObject<'local>> {
    let void = reflection::primitive(env, "java/lang/Void")?;

    for method in reflection::declared_methods(env, headers)? {
        if reflection::is_static(env, &method)? {
            continue;
        }

        let parameters = reflection::parameter_types(env, &method)?;

        if parameters.len() != 1 || !reflection::same(env, &parameters[0], string)? {
            continue;
        }

        let returned = reflection::return_type(env, &method)?;

        if reflection::same(env, &returned, &void)? || reflection::same(env, &returned, headers)? {
            return Ok(method);
        }
    }

    Err(reflection::missing("Phoenix's header remover"))
}
