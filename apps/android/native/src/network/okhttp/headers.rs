use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JObjectArray};

use crate::host::content;
use crate::runtime::{java, reflection};

use super::shape;

pub(super) fn header_texts(env: &mut Env, headers: &JObject) -> Result<Vec<String>> {
    if headers.is_null() {
        return Ok(Vec::new());
    }

    let class = reflection::class_of(env, headers)?;
    let strings = env.find_class(jni::jni_str!("[Ljava/lang/String;"))?;
    let field = reflection::typed_field(env, &class, &strings)?;
    let values = JObjectArray::from(reflection::get(env, &field, headers)?);

    if values.is_null() {
        return Ok(Vec::new());
    }

    let mut texts = Vec::new();

    for index in 0..env.get_array_length(&values)? {
        let value = env.get_object_array_element(&values, index)?;
        texts.push(java::text(env, &value)?);
    }

    Ok(texts)
}

pub(super) fn pairs(texts: &[String]) -> Vec<(String, String)> {
    let (pairs, _) = texts.as_chunks::<2>();

    pairs
        .iter()
        .map(|[name, value]| (name.clone(), value.clone()))
        .collect()
}

pub(super) fn header_value<'value>(
    headers: &'value [(String, String)],
    name: &str,
) -> Option<&'value str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

pub(super) fn new_headers<'local>(
    env: &mut Env<'local>,
    headers: &[(String, String)],
) -> Result<JObject<'local>> {
    let texts: Vec<&str> = headers
        .iter()
        .flat_map(|(name, value)| [name.as_str(), value.as_str()])
        .collect();
    let texts = JObject::from(content::strings(env, &texts)?);

    reflection::construct(env, shape()?.headers_constructor.as_obj(), &[&texts])
}

pub(super) fn request_headers(
    env: &mut Env,
    request: &JObject,
) -> Result<Vec<(String, String)>> {
    let shape = shape()?;
    let headers = reflection::get(env, shape.request_headers.as_obj(), request)?;

    Ok(pairs(&header_texts(env, &headers)?))
}
