use std::path::Path;
use std::sync::OnceLock;

use crate::runtime::java::GlobalRef;
use jni::Env;
use jni::errors::{Error, Result};
use jni::objects::{JClass, JObject};
use serde_json::{Value, json};

use crate::runtime::bridge::log;
use crate::{runtime::java, runtime::reflection};

const CACHE: &str = "files/astral/phoenix-classes.toml";
const OKIO_CACHE: &str = "files/astral/phoenix-okio.toml";
const OBFUSCATED_NUMBERS: u32 = 10;
const CLIENT_ANCHOR: &str = "Null interceptor: ";
const REQUEST_ANCHOR: &str = "Request{method=";
const CHAIN_ANCHOR: &str = "network interceptor ";
const RESPONSE_BUILDER_ANCHOR: &str = "code < 0: ";
const PROTOCOL_ANCHOR: &str = "h2_prior_knowledge";

const ANCHORS: [&str; 5] = [
    CLIENT_ANCHOR,
    REQUEST_ANCHOR,
    CHAIN_ANCHOR,
    RESPONSE_BUILDER_ANCHOR,
    PROTOCOL_ANCHOR,
];

struct Names {
    client: String,
    builder: String,
    interceptor: String,
    chain: String,
    request: String,
    url: String,
    response_builder: String,
    response_body: String,
    protocol: String,
    okio: String,
    okio_source: String,
}

impl Default for Names {
    fn default() -> Self {
        Self {
            client: "g90.i0".into(),
            builder: "g90.h0".into(),
            interceptor: "g90.c0".into(),
            chain: "m90.e".into(),
            request: "g90.k0".into(),
            url: "g90.b0".into(),
            response_builder: "g90.p0".into(),
            response_body: "g90.r0".into(),
            protocol: "g90.j0".into(),
            okio: "w90.b".into(),
            okio_source: "w90.j".into(),
        }
    }
}

pub struct Classes {
    pub client: GlobalRef,
    pub builder: GlobalRef,
    pub interceptor: GlobalRef,
    pub chain: GlobalRef,
    pub request: GlobalRef,
    pub url: GlobalRef,
    pub response_builder: GlobalRef,
    pub response_body: GlobalRef,
    pub protocol: GlobalRef,
    pub okio: GlobalRef,
    pub okio_source: GlobalRef,
    pub okio_package: String,
}

static CLASSES: OnceLock<Classes> = OnceLock::new();

pub fn classes() -> Result<&'static Classes> {
    CLASSES
        .get()
        .ok_or(Error::NullPtr("Phoenix's OkHttp classes are not resolved"))
}

pub fn obfuscated_names() -> impl Iterator<Item = String> {
    let letters = || (b'a'..=b'z').map(char::from);

    let numbered = (0..OBFUSCATED_NUMBERS)
        .flat_map(move |number| letters().map(move |letter| format!("{letter}{number}")));
    let paired =
        letters().flat_map(move |first| letters().map(move |second| format!("{first}{second}")));

    letters().map(String::from).chain(numbered).chain(paired)
}

pub fn local<'local>(env: &mut Env<'local>, class: &GlobalRef) -> Result<JClass<'local>> {
    Ok(crate::runtime::java::typed::<JClass>(
        env.new_local_ref(class.as_obj())?,
    ))
}

fn apk_key(apk: &Path) -> Option<String> {
    let metadata = std::fs::metadata(apk).ok()?;
    let modified = metadata
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis();
    Some(format!("{}:{modified}", metadata.len()))
}

fn cached(cache: &Path, key: &str) -> Option<Value> {
    let stored: Value = toml::from_str(&std::fs::read_to_string(cache).ok()?).ok()?;
    (stored.get("key")?.as_str()? == key).then(|| stored.get("classes").cloned())?
}

fn anchored(source_dir: &str, data_dir: &str) -> Value {
    let apk = Path::new(source_dir);
    let cache = Path::new(data_dir).join(CACHE);
    let key = apk_key(apk).unwrap_or_default();

    if let Some(found) = cached(&cache, &key) {
        return found;
    }

    let classes = astral_core::support::dex::anchored_classes(source_dir, &ANCHORS);
    let stored = json!({ "key": key, "classes": classes });
    let written = toml::to_string(&stored)
        .map_err(|error| error.to_string())
        .and_then(|text| std::fs::write(&cache, text).map_err(|error| error.to_string()));

    if let Err(error) = written {
        log(&format!("Failed to cache Discord's classes: {error}"));
    }

    classes
}

fn first_anchored<'local>(
    env: &mut Env<'local>,
    found: &Value,
    anchor: &str,
    accept: fn(&mut Env, &JClass) -> Result<bool>,
) -> Result<Option<JClass<'local>>> {
    let Some(names) = found.get(anchor).and_then(Value::as_array) else {
        return Ok(None);
    };

    for name in names.iter().filter_map(Value::as_str) {
        let Some(class) = java::discord_class(env, name, false)? else {
            continue;
        };

        if accept(env, &class)? {
            return Ok(Some(class));
        }
    }

    Ok(None)
}

fn any_class(_: &mut Env, _: &JClass) -> Result<bool> {
    Ok(true)
}

fn enum_class(env: &mut Env, class: &JClass) -> Result<bool> {
    reflection::is_enum(env, class)
}

fn builder_of<'local>(env: &mut Env<'local>, client: &JClass) -> Result<Option<JClass<'local>>> {
    for constructor in reflection::declared_constructors(env, client)? {
        let mut parameters = reflection::parameter_types(env, &constructor)?;

        if parameters.len() != 1 {
            continue;
        }

        let parameter = parameters.remove(0);

        if !reflection::is_primitive(env, &parameter)?
            && reflection::same_package(env, &parameter, client)?
        {
            return Ok(Some(parameter));
        }
    }

    Ok(None)
}

fn interceptor_of<'local>(
    env: &mut Env<'local>,
    builder: &JClass,
) -> Result<Option<JClass<'local>>> {
    for method in reflection::declared_methods(env, builder)? {
        let returned = reflection::return_type(env, &method)?;
        let mut parameters = reflection::parameter_types(env, &method)?;

        let chains = reflection::same(env, &returned, builder)?;

        if parameters.len() != 1 || !(chains || returns_nothing(env, &returned)?) {
            continue;
        }

        let parameter = parameters.remove(0);

        if reflection::is_interface(env, &parameter)?
            && reflection::same_package(env, &parameter, builder)?
        {
            return Ok(Some(parameter));
        }
    }

    Ok(None)
}

fn plain_type(env: &mut Env, kind: &JClass, owner: &JClass) -> Result<bool> {
    let iterable = env.find_class(jni::jni_str!("java/lang/Iterable"))?;
    Ok(reflection::same_package(env, kind, owner)?
        && !reflection::is_interface(env, kind)?
        && !reflection::is_abstract(env, kind)?
        && !reflection::assignable(env, &iterable, kind)?
        && !reflection::is_enum(env, kind)?)
}

fn url_of<'local>(env: &mut Env<'local>, request: &JClass) -> Result<Option<JClass<'local>>> {
    for field in reflection::declared_fields(env, request)? {
        if reflection::is_static(env, &field)? {
            continue;
        }

        let kind = reflection::field_type(env, &field)?;

        if plain_type(env, &kind, request)? {
            return Ok(Some(kind));
        }
    }

    Ok(None)
}

fn named(env: &mut Env, class: &JClass) -> Result<String> {
    reflection::class_name(env, class)
}

struct OkioNames {
    response_body: String,
    okio_source: String,
    okio: String,
}

fn body_source_of(env: &mut Env, class: &JClass) -> Result<Option<String>> {
    if reflection::is_interface(env, class)? {
        return Ok(None);
    }

    let long = reflection::primitive(env, "java/lang/Long")?;
    let int = reflection::primitive(env, "java/lang/Integer")?;

    for constructor in reflection::declared_constructors(env, class)? {
        let parameters = reflection::parameter_types(env, &constructor)?;

        if parameters.len() == 4
            && !reflection::is_primitive(env, &parameters[0])?
            && reflection::same(env, &parameters[1], &long)?
            && reflection::is_interface(env, &parameters[2])?
            && !reflection::same_package(env, &parameters[2], class)?
            && reflection::same(env, &parameters[3], &int)?
        {
            return Ok(Some(named(env, &parameters[2])?));
        }
    }

    Ok(None)
}

fn opens_streams(env: &mut Env, class: &JClass) -> Result<bool> {
    let stream = env.find_class(jni::jni_str!("java/io/InputStream"))?;

    for method in reflection::public_methods(env, class)? {
        let parameters = reflection::parameter_types(env, &method)?;

        if reflection::is_static(env, &method)?
            && parameters.len() == 1
            && reflection::same(env, &parameters[0], &stream)?
            && returns_from(env, &method, class)?
        {
            return Ok(true);
        }
    }

    Ok(false)
}

fn first_in_package(
    env: &mut Env,
    package: &str,
    matches: fn(&mut Env, &JClass) -> Result<Option<String>>,
) -> Result<Option<(String, String)>> {
    for name in obfuscated_names() {
        let class_name = format!("{package}.{name}");
        let found = env.with_local_frame(32, |env| -> Result<Option<String>> {
            match java::discord_class(env, &class_name, false)? {
                Some(class) => matches(env, &class),
                None => Ok(None),
            }
        })?;

        if let Some(found) = found {
            return Ok(Some((class_name, found)));
        }
    }

    Ok(None)
}

fn okio_names(env: &mut Env, client: &str) -> Result<Option<OkioNames>> {
    let Some((response_body, okio_source)) =
        first_in_package(env, reflection::package_of(client), body_source_of)?
    else {
        return Ok(None);
    };
    let okio = first_in_package(env, reflection::package_of(&okio_source), |env, class| {
        Ok(opens_streams(env, class)?.then(String::new))
    })?;

    Ok(okio.map(|(okio, _)| OkioNames {
        response_body,
        okio_source,
        okio,
    }))
}

fn cached_okio(cache: &Path, key: &str) -> Option<OkioNames> {
    let stored: Value = toml::from_str(&std::fs::read_to_string(cache).ok()?).ok()?;
    let text = |field: &str| stored.get(field).and_then(Value::as_str).map(str::to_owned);

    (text("key")? == key).then_some(())?;

    Some(OkioNames {
        response_body: text("response_body")?,
        okio_source: text("okio_source")?,
        okio: text("okio")?,
    })
}

fn resolve_okio(env: &mut Env, names: &mut Names, source_dir: &str, data_dir: &str) {
    let cache = Path::new(data_dir).join(OKIO_CACHE);
    let key = apk_key(Path::new(source_dir)).unwrap_or_default();
    let found = match cached_okio(&cache, &key) {
        Some(found) => Some(found),
        None => match okio_names(env, &names.client) {
            Ok(Some(found)) => {
                let stored = json!({
                    "key": key,
                    "response_body": found.response_body,
                    "okio_source": found.okio_source,
                    "okio": found.okio,
                });
                let written = toml::to_string(&stored)
                    .map_err(|error| error.to_string())
                    .and_then(|text| {
                        std::fs::write(&cache, text).map_err(|error| error.to_string())
                    });

                if let Err(error) = written {
                    log(&format!("Failed to cache Discord's okio classes: {error}"));
                }

                Some(found)
            }
            Ok(None) => None,
            Err(error) => {
                java::log_failure(env, "scan Discord's okio classes", Err::<(), _>(error));
                None
            }
        },
    };

    if let Some(found) = found {
        names.response_body = found.response_body;
        names.okio_source = found.okio_source;
        names.okio = found.okio;
    }
}

fn refine(env: &mut Env, names: &mut Names, found: &Value) -> Result<()> {
    if let Some(client) = first_anchored(env, found, CLIENT_ANCHOR, any_class)? {
        names.client = named(env, &client)?;

        if let Some(builder) = builder_of(env, &client)? {
            names.builder = named(env, &builder)?;

            if let Some(interceptor) = interceptor_of(env, &builder)? {
                names.interceptor = named(env, &interceptor)?;
            }
        }
    }

    if let Some(request) = first_anchored(env, found, REQUEST_ANCHOR, any_class)? {
        names.request = named(env, &request)?;

        if let Some(url) = url_of(env, &request)? {
            names.url = named(env, &url)?;
        }
    }

    if let Some(chain) = first_anchored(env, found, CHAIN_ANCHOR, any_class)? {
        names.chain = named(env, &chain)?;
    }

    if let Some(builder) = first_anchored(env, found, RESPONSE_BUILDER_ANCHOR, any_class)? {
        names.response_builder = named(env, &builder)?;
    }

    if let Some(protocol) = first_anchored(env, found, PROTOCOL_ANCHOR, enum_class)? {
        names.protocol = named(env, &protocol)?;
    }

    Ok(())
}

fn load(env: &mut Env, name: &str) -> Result<GlobalRef> {
    let class = java::discord_class(env, name, false)?.ok_or_else(|| reflection::missing(name))?;
    java::keep(env, JObject::from(class))
}

fn loaded(env: &mut Env, names: &Names) -> Result<Classes> {
    Ok(Classes {
        client: load(env, &names.client)?,
        builder: load(env, &names.builder)?,
        interceptor: load(env, &names.interceptor)?,
        chain: load(env, &names.chain)?,
        request: load(env, &names.request)?,
        url: load(env, &names.url)?,
        response_builder: load(env, &names.response_builder)?,
        response_body: load(env, &names.response_body)?,
        protocol: load(env, &names.protocol)?,
        okio: load(env, &names.okio)?,
        okio_source: load(env, &names.okio_source)?,
        okio_package: reflection::package_of(&names.okio).to_owned(),
    })
}

pub fn resolve(env: &mut Env, source_dir: &str, data_dir: &str) -> Result<()> {
    let mut names = Names::default();
    let found = anchored(source_dir, data_dir);
    let refined = refine(env, &mut names, &found);
    java::log_failure(env, "scan Discord's classes", refined);
    resolve_okio(env, &mut names, source_dir, data_dir);
    log(&format!(
        "Found Phoenix's OkHttp classes: client {}, builder {}, interceptor {}, request {}, url {}, chain {}, response builder {}, protocol {}, response body {}, okio {}, okio source {}",
        names.client,
        names.builder,
        names.interceptor,
        names.request,
        names.url,
        names.chain,
        names.response_builder,
        names.protocol,
        names.response_body,
        names.okio,
        names.okio_source
    ));
    let classes = loaded(env, &names)?;
    let _ = CLASSES.set(classes);
    Ok(())
}

fn returns_from(env: &mut Env, method: &JObject, owner: &JClass) -> Result<bool> {
    let returned = reflection::return_type(env, method)?;

    reflection::same_package(env, &returned, owner)
}

fn returns_nothing(env: &mut Env, returned: &JClass) -> Result<bool> {
    let void = reflection::primitive(env, "java/lang/Void")?;

    reflection::same(env, returned, &void)
}
