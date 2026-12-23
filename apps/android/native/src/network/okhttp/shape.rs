use crate::runtime::java::GlobalRef;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JClass, JObject, JObjectArray, JValue};

use crate::phoenix::classes::{self, local};
use crate::runtime::{java, reflection};

use super::Shape;

pub(super) fn global(env: &mut Env, object: &JObject) -> Result<GlobalRef> {
    java::keep(env, object)
}

fn typed_global(env: &mut Env, class: &JObject, kind: &JObject) -> Result<GlobalRef> {
    let field = reflection::typed_field(env, class, kind)?;

    java::keep(env, field)
}

pub(super) fn string_class<'local>(env: &mut Env<'local>) -> Result<JClass<'local>> {
    env.find_class(jni::jni_str!("java/lang/String"))
}

pub(super) fn int_class<'local>(env: &mut Env<'local>) -> Result<JClass<'local>> {
    reflection::primitive(env, "java/lang/Integer")
}

fn string_array_constructor<'local>(
    env: &mut Env<'local>,
    class: &JObject,
) -> Result<Option<JObject<'local>>> {
    let strings = env.find_class(jni::jni_str!("[Ljava/lang/String;"))?;

    for constructor in reflection::declared_constructors(env, class)? {
        let parameters = reflection::parameter_types(env, &constructor)?;

        if parameters.len() == 1 && reflection::same(env, &parameters[0], &strings)? {
            return Ok(Some(constructor));
        }
    }

    Ok(None)
}

fn headers_field<'local>(
    env: &mut Env<'local>,
    class: &JObject,
) -> Result<Option<JObject<'local>>> {
    for field in reflection::instance_fields(env, class)? {
        let kind = reflection::field_type(env, &field)?;

        if string_array_constructor(env, &kind)?.is_some() {
            return Ok(Some(field));
        }
    }

    Ok(None)
}

fn body_field<'local>(env: &mut Env<'local>, request: &JObject) -> Result<JObject<'local>> {
    for field in reflection::instance_fields(env, request)? {
        let kind = reflection::field_type(env, &field)?;

        if reflection::is_abstract(env, &kind)? && !reflection::is_interface(env, &kind)? {
            return Ok(field);
        }
    }

    Err(reflection::missing("Phoenix's request body field"))
}

fn http11<'local>(env: &mut Env<'local>, protocol: &JClass) -> Result<JObject<'local>> {
    let constants = env
        .call_method(
            protocol,
            jni::jni_str!("getEnumConstants"),
            jni::jni_sig!("()[Ljava/lang/Object;"),
            &[],
        )?
        .l()?;

    if constants.is_null() {
        return Err(reflection::missing("Phoenix HTTP/1.1 protocol"));
    }

    let constants = crate::runtime::java::typed::<JObjectArray>(constants);

    for index in 0..constants.len(env)? {
        let value = constants.get_element(env, index)?;
        let text = reflection::to_text(env, &value)?;
        let name = env
            .call_method(
                &value,
                jni::jni_str!("name"),
                jni::jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let name = java::text(env, &name)?;

        if text.eq_ignore_ascii_case("http/1.1") || name == "HTTP_1_1" {
            return Ok(value);
        }
    }

    Err(reflection::missing("Phoenix HTTP/1.1 protocol"))
}

fn buffered_source_factory<'local>(
    env: &mut Env<'local>,
    okio: &JClass,
    source: &JObject,
) -> Result<JObject<'local>> {
    for method in reflection::public_methods(env, okio)? {
        if !reflection::is_static(env, &method)? {
            continue;
        }

        let parameters = reflection::parameter_types(env, &method)?;

        if parameters.len() == 1
            && reflection::is_instance(env, &parameters[0], source)?
            && returns_from(env, &method, okio)?
        {
            return Ok(method);
        }
    }

    Err(reflection::missing("Phoenix's buffered source factory"))
}

fn stream_source_factory<'local>(
    env: &mut Env<'local>,
    okio: &JClass,
    input_stream: &JClass,
) -> Result<JObject<'local>> {
    for method in reflection::public_methods(env, okio)? {
        let parameters = reflection::parameter_types(env, &method)?;

        if reflection::is_static(env, &method)?
            && parameters.len() == 1
            && reflection::same(env, &parameters[0], input_stream)?
            && returns_from(env, &method, okio)?
        {
            return Ok(method);
        }
    }

    Err(reflection::missing("Phoenix's stream source factory"))
}

fn body_constructor<'local>(
    env: &mut Env<'local>,
    body: &JClass,
    source: &JClass,
) -> Result<JObject<'local>> {
    let long = reflection::primitive(env, "java/lang/Long")?;
    let int = int_class(env)?;

    for constructor in reflection::declared_constructors(env, body)? {
        let parameters = reflection::parameter_types(env, &constructor)?;

        if parameters.len() == 4
            && !reflection::is_primitive(env, &parameters[0])?
            && reflection::same(env, &parameters[1], &long)?
            && reflection::same(env, &parameters[2], source)?
            && reflection::same(env, &parameters[3], &int)?
        {
            return Ok(constructor);
        }
    }

    Err(reflection::missing("Phoenix's response body constructor"))
}

pub(super) fn empty_stream<'local>(env: &mut Env<'local>, bytes: &[u8]) -> Result<JObject<'local>> {
    let array = env.byte_array_from_slice(bytes)?;

    env.new_object(
        jni::jni_str!("java/io/ByteArrayInputStream"),
        jni::jni_sig!("([B)V"),
        &[JValue::Object(&array)],
    )
}

pub(super) fn verify_shape(env: &mut Env) -> Result<Shape> {
    let classes = classes::classes()?;
    let chain = local(env, &classes.chain)?;
    let request = local(env, &classes.request)?;
    let url = local(env, &classes.url)?;
    let builder = local(env, &classes.response_builder)?;
    let protocol = local(env, &classes.protocol)?;
    let okio = local(env, &classes.okio)?;
    let okio_source = local(env, &classes.okio_source)?;
    let response_body = local(env, &classes.response_body)?;
    let string = string_class(env)?;
    let int = int_class(env)?;
    let body_base = reflection::superclass(env, &response_body)?
        .ok_or_else(|| reflection::missing("Phoenix's response body base class"))?;
    let chain_request = reflection::typed_field(env, &chain, &request)?;

    let request_url = reflection::typed_field(env, &request, &url)?;
    let request_method = reflection::typed_field(env, &request, &string)?;
    let request_headers = headers_field(env, &request)?
        .ok_or_else(|| reflection::missing("Phoenix's request headers field"))?;
    let request_body = body_field(env, &request)?;
    let build = build_method(env, &builder)?;
    let response = reflection::return_type(env, &build)?;
    let response_headers = headers_field(env, &response)?
        .ok_or_else(|| reflection::missing("Phoenix's response headers field"))?;
    let headers = reflection::field_type(env, &response_headers)?;
    let headers_constructor = string_array_constructor(env, &headers)?
        .ok_or_else(|| reflection::missing("Phoenix's headers constructor"))?;
    let chain_proceed = proceed_method(env, &chain, &request, &response)?;
    let input_stream = env.find_class(jni::jni_str!("java/io/InputStream"))?;
    let source_of_stream = stream_source_factory(env, &okio, &input_stream)?;
    let stream = empty_stream(env, &[])?;
    let source = reflection::invoke(env, &source_of_stream, &JObject::null(), &[&stream])?;
    let buffered_source = buffered_source_factory(env, &okio, &source)?;
    let body_constructor = body_constructor(env, &response_body, &okio_source)?;
    let http11 = http11(env, &protocol)?;

    Ok(Shape {
        chain_request: global(env, &chain_request)?,
        chain_proceed: global(env, &chain_proceed)?,
        request_url: global(env, &request_url)?,
        request_method: global(env, &request_method)?,
        request_headers: global(env, &request_headers)?,
        request_body: global(env, &request_body)?,
        builder_request: typed_global(env, &builder, &request)?,
        builder_protocol: typed_global(env, &builder, &protocol)?,
        builder_code: typed_global(env, &builder, &int)?,
        builder_message: typed_global(env, &builder, &string)?,
        builder_body: typed_global(env, &builder, &body_base)?,
        build: global(env, &build)?,
        response: global(env, &response)?,
        response_status: typed_global(env, &response, &int)?,
        response_headers: global(env, &response_headers)?,
        response_body: typed_global(env, &response, &body_base)?,
        headers_constructor: global(env, &headers_constructor)?,
        http11: global(env, &http11)?,
        source_of_stream: global(env, &source_of_stream)?,
        buffered_source: global(env, &buffered_source)?,
        body_constructor: global(env, &body_constructor)?,
    })
}

fn returns_from(env: &mut Env, method: &JObject, owner: &JClass) -> Result<bool> {
    let returned = reflection::return_type(env, method)?;

    reflection::same_package(env, &returned, owner)
}

fn build_method<'local>(env: &mut Env<'local>, builder: &JClass) -> Result<JObject<'local>> {
    for method in reflection::declared_methods(env, builder)? {
        if reflection::is_static(env, &method)?
            || !reflection::parameter_types(env, &method)?.is_empty()
        {
            continue;
        }

        let returned = reflection::return_type(env, &method)?;

        if !reflection::is_primitive(env, &returned)?
            && !reflection::same(env, &returned, builder)?
            && reflection::same_package(env, &returned, builder)?
            && !reflection::is_interface(env, &returned)?
        {
            return Ok(method);
        }
    }

    Err(reflection::missing(
        "Phoenix's response builder build method",
    ))
}

fn proceed_method<'local>(
    env: &mut Env<'local>,
    chain: &JClass,
    request: &JClass,
    response: &JClass,
) -> Result<JObject<'local>> {
    for method in reflection::declared_methods(env, chain)? {
        let parameters = reflection::parameter_types(env, &method)?;

        if parameters.len() != 1 || !reflection::same(env, &parameters[0], request)? {
            continue;
        }

        let returned = reflection::return_type(env, &method)?;

        if reflection::same(env, &returned, response)? {
            return Ok(method);
        }
    }

    Err(reflection::missing(
        "Phoenix's interceptor chain proceed method",
    ))
}
