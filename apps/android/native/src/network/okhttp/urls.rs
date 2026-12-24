use astral_core::network::gateway_url;
use astral_core::support::address::{self, Address};
use jni::Env;
use jni::errors::Result;
use jni::objects::{JClass, JObject, JValue};

use crate::phoenix::classes::{self, local};
use crate::runtime::{java, reflection};

use super::shape::{int_class, string_class};

fn is_compression_pair(env: &mut Env, list: &JObject, index: i32) -> Result<bool> {
    let name = env
        .call_method(
            list,
            jni::jni_str!("get"),
            jni::jni_sig!("(I)Ljava/lang/Object;"),
            &[JValue::Int(index)],
        )?
        .l()?;

    if name.is_null() || !env.is_instance_of(&name, jni::jni_str!("java/lang/String"))? {
        return Ok(false);
    }

    Ok(gateway_url::is_compression_parameter(&java::text(
        env, &name,
    )?))
}

fn list_size(env: &mut Env, list: &JObject) -> Result<i32> {
    env.call_method(list, jni::jni_str!("size"), jni::jni_sig!("()I"), &[])?
        .i()
}

fn has_compression(env: &mut Env, list: &JObject) -> Result<bool> {
    let size = list_size(env, list)?;

    for index in (0..size).step_by(2) {
        if is_compression_pair(env, list, index)? {
            return Ok(true);
        }
    }

    Ok(false)
}

fn without_compression_pairs<'local>(
    env: &mut Env<'local>,
    list: &JObject,
) -> Result<JObject<'local>> {
    let kept = env.new_object(
        jni::jni_str!("java/util/ArrayList"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    let size = list_size(env, list)?;

    for index in (0..size).step_by(2) {
        if is_compression_pair(env, list, index)? {
            continue;
        }

        for offset in index..(index + 2).min(size) {
            let value = env
                .call_method(
                    list,
                    jni::jni_str!("get"),
                    jni::jni_sig!("(I)Ljava/lang/Object;"),
                    &[JValue::Int(offset)],
                )?
                .l()?;
            env.call_method(
                &kept,
                jni::jni_str!("add"),
                jni::jni_sig!("(Ljava/lang/Object;)Z"),
                &[JValue::Object(&value)],
            )?;
        }
    }

    Ok(kept)
}

fn single<'local>(found: Vec<JObject<'local>>, what: &str) -> Result<JObject<'local>> {
    let mut found = found;

    if found.len() != 1 {
        return Err(reflection::missing(what));
    }

    Ok(found.remove(0))
}

pub(super) fn remove_gateway_compression(
    env: &mut Env,
    url: &JObject,
    address: &str,
) -> Result<()> {
    let Some(changed) = gateway_url::without_compression(address) else {
        return Ok(());
    };

    let class = reflection::class_of(env, url)?;
    let string = string_class(env)?;
    let list = env.find_class(jni::jni_str!("java/util/List"))?;
    let mut address_fields = Vec::new();
    let mut query_fields = Vec::new();

    for field in reflection::instance_fields(env, &class)? {
        let kind = reflection::field_type(env, &field)?;
        let value = reflection::get(env, &field, url)?;

        if reflection::same(env, &kind, &string)? {
            if reflection::to_text(env, &value)? == address && !value.is_null() {
                address_fields.push(field);
            }
        } else if reflection::assignable(env, &list, &kind)?
            && !value.is_null()
            && has_compression(env, &value)?
        {
            query_fields.push(field);
        }
    }

    let name = reflection::class_name(env, &class)?;
    let address_field = single(
        address_fields,
        &format!("{name} has no single field holding its address"),
    )?;
    let query_field = single(query_fields, &format!("{name} has no single query list"))?;
    let query = reflection::get(env, &query_field, url)?;
    let kept = without_compression_pairs(env, &query)?;
    reflection::set(env, &query_field, url, &kept)?;
    let changed = java::string(env, &changed)?;

    reflection::set(env, &address_field, url, &changed)
}

fn decoded(part: &str) -> String {
    let bytes = part.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        let escaped = bytes
            .get(index + 1..index + 3)
            .filter(|_| bytes[index] == b'%')
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());

        match escaped {
            Some(byte) => {
                decoded.push(byte);
                index += 3;
            }
            None => {
                decoded.push(bytes[index]);
                index += 1;
            }
        }
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

fn raw_path_and_query(address: &str) -> (String, Option<String>) {
    let after_scheme = address.split_once("://").map_or(address, |(_, rest)| rest);
    let without_fragment = after_scheme.split('#').next().unwrap_or_default();

    let (authority_and_path, query) = match without_fragment.split_once('?') {
        Some((before, query)) => (before, Some(query.to_owned())),
        None => (without_fragment, None),
    };

    let path = authority_and_path.find('/').map_or_else(
        || "/".to_owned(),
        |start| authority_and_path[start..].to_owned(),
    );

    (path, query)
}

fn string_list<'local>(
    env: &mut Env<'local>,
    values: &[Option<String>],
) -> Result<JObject<'local>> {
    let list = env.new_object(
        jni::jni_str!("java/util/ArrayList"),
        jni::jni_sig!("()V"),
        &[],
    )?;

    for value in values {
        let element = match value {
            Some(value) => java::string(env, value)?,
            None => JObject::null(),
        };

        env.call_method(
            &list,
            jni::jni_str!("add"),
            jni::jni_sig!("(Ljava/lang/Object;)Z"),
            &[JValue::Object(&element)],
        )?;
    }

    Ok(list)
}

fn url_constructor<'local>(env: &mut Env<'local>, url_type: &JClass) -> Result<JObject<'local>> {
    let int = int_class(env)?;
    let list = env.find_class(jni::jni_str!("java/util/ArrayList"))?;
    let string = string_class(env)?;

    for constructor in reflection::declared_constructors(env, url_type)? {
        let mut counts = [0usize; 3];

        for parameter in reflection::parameter_types(env, &constructor)? {
            for (slot, kind) in [&int, &list, &string].into_iter().enumerate() {
                if reflection::same(env, &parameter, kind)? {
                    counts[slot] += 1;
                }
            }
        }

        if counts == [1, 2, 6] {
            return Ok(constructor);
        }
    }

    Err(reflection::missing("Phoenix's URL constructor"))
}

pub(super) fn url_like<'local>(
    env: &mut Env<'local>,
    template: &JObject,
    address: &str,
) -> Result<JObject<'local>> {
    let classes = classes::classes()?;
    let url_type = local(env, &classes.url)?;
    let target = Address::read(address)
        .ok_or_else(|| reflection::missing("a readable address for a changed request"))?;
    let template_host = address::host_of(&reflection::to_text(env, template)?);
    let (path, query) = raw_path_and_query(address);
    let segments: Vec<Option<String>> = path
        .trim_start_matches('/')
        .split('/')
        .map(|segment| Some(decoded(segment)))
        .collect();
    let query: Option<Vec<Option<String>>> = query.map(|query| {
        query
            .split('&')
            .flat_map(|pair| match pair.split_once('=') {
                Some((name, value)) => [Some(decoded(name)), Some(decoded(value))],
                None => [Some(decoded(pair)), None],
            })
            .collect()
    });
    let string = string_class(env)?;
    let int = int_class(env)?;
    let list = env.find_class(jni::jni_str!("java/util/ArrayList"))?;
    let mut identity = Vec::new();

    for field in reflection::instance_fields(env, &url_type)? {
        let kind = reflection::field_type(env, &field)?;

        if identity.len() < 4 && reflection::same(env, &kind, &string)? {
            let part = reflection::get(env, &field, template)?;
            let names_host = !part.is_null()
                && !template_host.is_empty()
                && java::text(env, &part)?.eq_ignore_ascii_case(&template_host);

            identity.push(if names_host {
                java::string(env, &target.host)?
            } else {
                part
            });
        }
    }

    let port = i32::from(target.port.unwrap_or_default());
    let port = java::boxed_int(env, port)?;
    let segments = string_list(env, &segments)?;

    let query = match &query {
        Some(query) => string_list(env, query)?,
        None => JObject::null(),
    };

    let address = java::string(env, address)?;
    let constructor = url_constructor(env, &url_type)?;
    let mut arguments: Vec<JObject> = Vec::new();
    let (mut strings, mut lists) = (0usize, 0usize);

    for parameter in reflection::parameter_types(env, &constructor)? {
        let argument = if reflection::same(env, &parameter, &int)? {
            env.new_local_ref(&port)?
        } else if reflection::same(env, &parameter, &list)? {
            lists += 1;
            env.new_local_ref(if lists == 1 { &segments } else { &query })?
        } else {
            strings += 1;

            match strings - 1 {
                index @ 0..=3 => match identity.get(index) {
                    Some(value) => env.new_local_ref(value)?,
                    None => JObject::null(),
                },
                4 => JObject::null(),
                _ => env.new_local_ref(&address)?,
            }
        };

        arguments.push(argument);
    }

    let references: Vec<&JObject> = arguments.iter().collect();

    reflection::construct(env, &constructor, &references)
}
