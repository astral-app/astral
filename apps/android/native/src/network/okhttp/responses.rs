use astral_core::app::exchange;
use astral_core::lua::host::http::HttpResponse;
use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::JObject;

use crate::phoenix::classes::{self, local};
use crate::runtime::{java, reflection};

use super::bodies::body_text;
use super::headers::{header_texts, header_value, new_headers, pairs};
use super::shape::empty_stream;
use super::{ReadResponse, shape};

const CONTENT_TYPE: &str = "content-type";
const DECODED_HEADERS: [&str; 2] = ["content-encoding", "content-length"];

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
        header_value(&answer.headers, CONTENT_TYPE),
        &answer.body,
    )
}

pub(super) fn read_response<'local>(
    env: &mut JNIEnv<'local>,
    response: &JObject,
) -> Result<ReadResponse<'local>> {
    let shape = shape()?;
    let body = reflection::get(env, shape.response_body.as_obj(), response)?;
    let status = reflection::get_int(env, shape.response_status.as_obj(), response)?;
    let headers = reflection::get(env, shape.response_headers.as_obj(), response)?;
    let headers = pairs(&header_texts(env, &headers)?);

    Ok(ReadResponse {
        body,
        status,
        headers,
    })
}

fn set_body(
    env: &mut JNIEnv,
    response: &JObject,
    content_type: Option<&str>,
    body: &[u8],
) -> Result<()> {
    let body = response_body(env, content_type, body)?;

    reflection::set(env, shape()?.response_body.as_obj(), response, &body)
}

fn set_headers(env: &mut JNIEnv, response: &JObject, headers: &[(String, String)]) -> Result<()> {
    let headers = new_headers(env, headers)?;

    reflection::set(env, shape()?.response_headers.as_obj(), response, &headers)
}

fn without_encoding(headers: &[(String, String)]) -> Vec<(String, String)> {
    headers
        .iter()
        .filter(|(name, _)| {
            !DECODED_HEADERS
                .iter()
                .any(|decoded| name.eq_ignore_ascii_case(decoded))
        })
        .cloned()
        .collect()
}

pub(super) fn finish_response(
    env: &mut JNIEnv,
    response: &JObject,
    exchange_id: u64,
) -> Result<()> {
    let read = read_response(env, response)?;

    if read.body.is_null() {
        exchange::abandon(exchange_id);
        return Ok(());
    }

    let content = body_text(env, &read.body)?.into_bytes();
    let headers = without_encoding(&read.headers);
    set_body(
        env,
        response,
        header_value(&headers, CONTENT_TYPE),
        &content,
    )?;
    set_headers(env, response, &headers)?;

    let received = HttpResponse {
        status: i64::from(read.status),
        headers: read.headers,
        body: content,
    };

    let Some(changed) = exchange::finish_response(exchange_id, received) else {
        return Ok(());
    };

    let kind = header_value(&changed.headers, CONTENT_TYPE)
        .or_else(|| header_value(&headers, CONTENT_TYPE));
    set_body(env, response, kind, &changed.body)?;

    let status = i32::try_from(changed.status).unwrap_or(read.status);
    reflection::set_int(env, shape()?.response_status.as_obj(), response, status)
}
