use jni::Env;
use jni::errors::{Error, Result};
use jni::objects::{JClass, JObject, JObjectArray, JThrowable, JValue};
use jni::sys::jint;

use crate::runtime::java;

const STATIC: jint = 0x8;
const ABSTRACT: jint = 0x400;
const OBJECT_ARRAY: &str = "java/lang/Object";

pub fn missing(what: &str) -> Error {
    Error::MethodNotFound {
        name: what.to_owned(),
        sig: String::from("(reflected)"),
    }
}

fn objects<'local>(env: &mut Env<'local>, array: JObject<'local>) -> Result<Vec<JObject<'local>>> {
    let array = crate::runtime::java::typed::<JObjectArray>(array);
    let length = array.len(env)?;
    let mut found = Vec::with_capacity(length);

    for index in 0..length {
        found.push(array.get_element(env, index)?);
    }

    Ok(found)
}

pub fn object_array<'local>(
    env: &mut Env<'local>,
    values: &[&JObject],
) -> Result<JObjectArray<'local>> {
    let length = jint::try_from(values.len()).unwrap_or(jint::MAX);
    let array = env.new_object_array(
        length,
        crate::runtime::java::name(OBJECT_ARRAY),
        JObject::null(),
    )?;

    for (index, value) in values.iter().enumerate() {
        array.set_element(env, index, value)?;
    }

    Ok(array)
}

pub fn class_of<'local>(env: &mut Env<'local>, object: &JObject) -> Result<JClass<'local>> {
    env.get_object_class(object)
}

pub fn class_name(env: &mut Env, class: &JObject) -> Result<String> {
    let name = env
        .call_method(
            class,
            jni::jni_str!("getName"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    java::text(env, &name)
}

pub fn package_of(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |(package, _)| package)
}

pub fn same_package(env: &mut Env, first: &JObject, second: &JObject) -> Result<bool> {
    let first = class_name(env, first)?;
    let second = class_name(env, second)?;

    Ok(package_of(&first) == package_of(&second))
}

pub fn superclass<'local>(
    env: &mut Env<'local>,
    class: &JObject,
) -> Result<Option<JClass<'local>>> {
    let parent = env
        .call_method(
            class,
            jni::jni_str!("getSuperclass"),
            jni::jni_sig!("()Ljava/lang/Class;"),
            &[],
        )?
        .l()?;

    Ok((!parent.is_null()).then(|| crate::runtime::java::typed::<JClass>(parent)))
}

pub fn modifiers(env: &mut Env, member: &JObject) -> Result<jint> {
    env.call_method(
        member,
        jni::jni_str!("getModifiers"),
        jni::jni_sig!("()I"),
        &[],
    )?
    .i()
}

pub fn is_static(env: &mut Env, member: &JObject) -> Result<bool> {
    Ok(modifiers(env, member)? & STATIC != 0)
}

pub fn is_abstract(env: &mut Env, member: &JObject) -> Result<bool> {
    Ok(modifiers(env, member)? & ABSTRACT != 0)
}

fn class_flag(env: &mut Env, class: &JObject, name: &str) -> Result<bool> {
    env.call_method(
        class,
        crate::runtime::java::name(name),
        jni::jni_sig!("()Z"),
        &[],
    )?
    .z()
}

pub fn is_interface(env: &mut Env, class: &JObject) -> Result<bool> {
    class_flag(env, class, "isInterface")
}

pub fn is_primitive(env: &mut Env, class: &JObject) -> Result<bool> {
    class_flag(env, class, "isPrimitive")
}

pub fn is_enum(env: &mut Env, class: &JObject) -> Result<bool> {
    class_flag(env, class, "isEnum")
}

pub fn assignable(env: &mut Env, target: &JObject, source: &JObject) -> Result<bool> {
    env.call_method(
        target,
        jni::jni_str!("isAssignableFrom"),
        jni::jni_sig!("(Ljava/lang/Class;)Z"),
        &[JValue::Object(source)],
    )?
    .z()
}

pub fn is_instance(env: &mut Env, class: &JObject, object: &JObject) -> Result<bool> {
    env.call_method(
        class,
        jni::jni_str!("isInstance"),
        jni::jni_sig!("(Ljava/lang/Object;)Z"),
        &[JValue::Object(object)],
    )?
    .z()
}

pub fn primitive<'local>(env: &mut Env<'local>, boxed: &str) -> Result<JClass<'local>> {
    let class = env
        .get_static_field(
            crate::runtime::java::name(boxed),
            jni::jni_str!("TYPE"),
            jni::jni_sig!("Ljava/lang/Class;"),
        )?
        .l()?;

    Ok(crate::runtime::java::typed::<JClass>(class))
}

pub fn same(env: &mut Env, first: &JObject, second: &JObject) -> Result<bool> {
    env.is_same_object(first, second)
}

fn set_accessible(env: &mut Env, member: &JObject) -> Result<()> {
    env.call_method(
        member,
        jni::jni_str!("setAccessible"),
        jni::jni_sig!("(Z)V"),
        &[JValue::Bool(true)],
    )?;

    Ok(())
}

pub fn declared_fields<'local>(
    env: &mut Env<'local>,
    class: &JObject,
) -> Result<Vec<JObject<'local>>> {
    let fields = env
        .call_method(
            class,
            jni::jni_str!("getDeclaredFields"),
            jni::jni_sig!("()[Ljava/lang/reflect/Field;"),
            &[],
        )?
        .l()?;

    objects(env, fields)
}

pub fn instance_fields<'local>(
    env: &mut Env<'local>,
    class: &JObject,
) -> Result<Vec<JObject<'local>>> {
    let mut found = Vec::new();
    let mut current = Some(crate::runtime::java::typed::<JClass>(
        env.new_local_ref(class)?,
    ));

    while let Some(class) = current {
        if class_name(env, &class)? == "java.lang.Object" {
            break;
        }

        for field in declared_fields(env, &class)? {
            if !is_static(env, &field)? {
                set_accessible(env, &field)?;
                found.push(field);
            }
        }

        current = superclass(env, &class)?;
    }

    Ok(found)
}

pub fn field_type<'local>(env: &mut Env<'local>, field: &JObject) -> Result<JClass<'local>> {
    Ok(crate::runtime::java::typed::<JClass>(
        env.call_method(
            field,
            jni::jni_str!("getType"),
            jni::jni_sig!("()Ljava/lang/Class;"),
            &[],
        )?
        .l()?,
    ))
}

pub fn member_name(env: &mut Env, member: &JObject) -> Result<String> {
    let name = env
        .call_method(
            member,
            jni::jni_str!("getName"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    java::text(env, &name)
}

pub fn fields_of_type<'local>(
    env: &mut Env<'local>,
    class: &JObject,
    kind: &JObject,
) -> Result<Vec<JObject<'local>>> {
    let mut matching = Vec::new();

    for field in instance_fields(env, class)? {
        let own = field_type(env, &field)?;

        if same(env, &own, kind)? {
            matching.push(field);
        }
    }

    Ok(matching)
}

pub fn typed_field<'local>(
    env: &mut Env<'local>,
    class: &JObject,
    kind: &JObject,
) -> Result<JObject<'local>> {
    let mut matching = fields_of_type(env, class, kind)?;

    if matching.len() != 1 {
        let owner = class_name(env, class)?;
        let wanted = class_name(env, kind)?;
        return Err(missing(&format!(
            "{owner} has {} fields of type {wanted}; expected one",
            matching.len()
        )));
    }

    Ok(matching.remove(0))
}

pub fn named_field<'local>(
    env: &mut Env<'local>,
    class: &JObject,
    name: &str,
) -> Result<JObject<'local>> {
    let mut current = Some(crate::runtime::java::typed::<JClass>(
        env.new_local_ref(class)?,
    ));

    while let Some(class) = current {
        for field in declared_fields(env, &class)? {
            if member_name(env, &field)? == name {
                set_accessible(env, &field)?;
                return Ok(field);
            }
        }

        current = superclass(env, &class)?;
    }

    Err(missing(name))
}

pub fn get<'local>(
    env: &mut Env<'local>,
    field: &JObject,
    target: &JObject,
) -> Result<JObject<'local>> {
    env.call_method(
        field,
        jni::jni_str!("get"),
        jni::jni_sig!("(Ljava/lang/Object;)Ljava/lang/Object;"),
        &[JValue::Object(target)],
    )?
    .l()
}

pub fn set(env: &mut Env, field: &JObject, target: &JObject, value: &JObject) -> Result<()> {
    env.call_method(
        field,
        jni::jni_str!("set"),
        jni::jni_sig!("(Ljava/lang/Object;Ljava/lang/Object;)V"),
        &[JValue::Object(target), JValue::Object(value)],
    )?;

    Ok(())
}

pub fn get_int(env: &mut Env, field: &JObject, target: &JObject) -> Result<jint> {
    env.call_method(
        field,
        jni::jni_str!("getInt"),
        jni::jni_sig!("(Ljava/lang/Object;)I"),
        &[JValue::Object(target)],
    )?
    .i()
}

pub fn set_int(env: &mut Env, field: &JObject, target: &JObject, value: jint) -> Result<()> {
    env.call_method(
        field,
        jni::jni_str!("setInt"),
        jni::jni_sig!("(Ljava/lang/Object;I)V"),
        &[JValue::Object(target), JValue::Int(value)],
    )?;

    Ok(())
}

pub fn declared_methods<'local>(
    env: &mut Env<'local>,
    class: &JObject,
) -> Result<Vec<JObject<'local>>> {
    let methods = env
        .call_method(
            class,
            jni::jni_str!("getDeclaredMethods"),
            jni::jni_sig!("()[Ljava/lang/reflect/Method;"),
            &[],
        )?
        .l()?;
    let found = objects(env, methods)?;

    for method in &found {
        set_accessible(env, method)?;
    }

    Ok(found)
}

pub fn public_methods<'local>(
    env: &mut Env<'local>,
    class: &JObject,
) -> Result<Vec<JObject<'local>>> {
    let methods = env
        .call_method(
            class,
            jni::jni_str!("getMethods"),
            jni::jni_sig!("()[Ljava/lang/reflect/Method;"),
            &[],
        )?
        .l()?;

    objects(env, methods)
}

pub fn declared_constructors<'local>(
    env: &mut Env<'local>,
    class: &JObject,
) -> Result<Vec<JObject<'local>>> {
    let constructors = env
        .call_method(
            class,
            jni::jni_str!("getDeclaredConstructors"),
            jni::jni_sig!("()[Ljava/lang/reflect/Constructor;"),
            &[],
        )?
        .l()?;
    let found = objects(env, constructors)?;

    for constructor in &found {
        set_accessible(env, constructor)?;
    }

    Ok(found)
}

pub fn parameter_types<'local>(
    env: &mut Env<'local>,
    executable: &JObject,
) -> Result<Vec<JClass<'local>>> {
    let types = env
        .call_method(
            executable,
            jni::jni_str!("getParameterTypes"),
            jni::jni_sig!("()[Ljava/lang/Class;"),
            &[],
        )?
        .l()?;

    Ok(objects(env, types)?.into_iter().map(java::typed).collect())
}

pub fn return_type<'local>(env: &mut Env<'local>, method: &JObject) -> Result<JClass<'local>> {
    Ok(crate::runtime::java::typed::<JClass>(
        env.call_method(
            method,
            jni::jni_str!("getReturnType"),
            jni::jni_sig!("()Ljava/lang/Class;"),
            &[],
        )?
        .l()?,
    ))
}

pub fn method_named<'local>(
    env: &mut Env<'local>,
    class: &JObject,
    name: &str,
    parameters: &[&JClass],
) -> Result<JObject<'local>> {
    let name = env.new_string(name)?;
    let parameters = java::class_array(env, parameters)?;

    env.call_method(
        class,
        jni::jni_str!("getMethod"),
        jni::jni_sig!("(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;"),
        &[JValue::Object(&name), JValue::Object(&parameters)],
    )?
    .l()
}

pub fn take_exception<'local>(env: &mut Env<'local>) -> Result<Option<JThrowable<'local>>> {
    let thrown = env.exception_occurred();

    if thrown.is_some() {
        env.exception_clear();
    }

    Ok(thrown)
}

fn unwrap_invocation_failure(env: &mut Env) -> Result<()> {
    let Some(thrown) = take_exception(env)? else {
        return Ok(());
    };

    if !env.is_instance_of(
        &thrown,
        jni::jni_str!("java/lang/reflect/InvocationTargetException"),
    )? {
        return env.throw(thrown);
    }

    let target = env
        .call_method(
            &thrown,
            jni::jni_str!("getTargetException"),
            jni::jni_sig!("()Ljava/lang/Throwable;"),
            &[],
        )?
        .l()?;

    env.throw(crate::runtime::java::typed::<JThrowable>(target))
}

pub fn invoke<'local>(
    env: &mut Env<'local>,
    method: &JObject,
    target: &JObject,
    arguments: &[&JObject],
) -> Result<JObject<'local>> {
    let array = object_array(env, arguments)?;
    let outcome = env.call_method(
        method,
        jni::jni_str!("invoke"),
        jni::jni_sig!("(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;"),
        &[JValue::Object(target), JValue::Object(&array)],
    );

    match outcome {
        Ok(value) => value.l(),
        Err(Error::JavaException) => {
            unwrap_invocation_failure(env)?;
            Err(Error::JavaException)
        }
        Err(other) => Err(other),
    }
}

pub fn construct<'local>(
    env: &mut Env<'local>,
    constructor: &JObject,
    arguments: &[&JObject],
) -> Result<JObject<'local>> {
    let array = object_array(env, arguments)?;
    let outcome = env.call_method(
        constructor,
        jni::jni_str!("newInstance"),
        jni::jni_sig!("([Ljava/lang/Object;)Ljava/lang/Object;"),
        &[JValue::Object(&array)],
    );

    match outcome {
        Ok(value) => value.l(),
        Err(Error::JavaException) => {
            unwrap_invocation_failure(env)?;
            Err(Error::JavaException)
        }
        Err(other) => Err(other),
    }
}

pub fn boxed_long<'local>(env: &mut Env<'local>, value: i64) -> Result<JObject<'local>> {
    env.call_static_method(
        jni::jni_str!("java/lang/Long"),
        jni::jni_str!("valueOf"),
        jni::jni_sig!("(J)Ljava/lang/Long;"),
        &[JValue::Long(value)],
    )?
    .l()
}

pub fn to_text(env: &mut Env, object: &JObject) -> Result<String> {
    if object.is_null() {
        return Ok(String::new());
    }

    let text = env
        .call_method(
            object,
            jni::jni_str!("toString"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;

    java::text(env, &text)
}

pub fn chain_arguments<'local>(
    env: &mut Env<'local>,
    chain: &JObject,
) -> Result<JObjectArray<'local>> {
    let list = env
        .call_method(
            chain,
            jni::jni_str!("getArgs"),
            jni::jni_sig!("()Ljava/util/List;"),
            &[],
        )?
        .l()?;

    Ok(crate::runtime::java::typed::<JObjectArray>(
        env.call_method(
            &list,
            jni::jni_str!("toArray"),
            jni::jni_sig!("()[Ljava/lang/Object;"),
            &[],
        )?
        .l()?,
    ))
}

pub fn proceed_replacing<'local>(
    env: &mut Env<'local>,
    chain: &JObject,
    index: jint,
    value: &JObject,
) -> Result<JObject<'local>> {
    let arguments = chain_arguments(env, chain)?;
    arguments.set_element(env, usize::try_from(index).unwrap_or(0), value)?;

    env.call_method(
        chain,
        jni::jni_str!("proceed"),
        jni::jni_sig!("([Ljava/lang/Object;)Ljava/lang/Object;"),
        &[JValue::Object(&arguments)],
    )?
    .l()
}

pub fn proceed_with<'local>(
    env: &mut Env<'local>,
    chain: &JObject,
    values: &[&JObject],
) -> Result<JObject<'local>> {
    let arguments = object_array(env, values)?;

    env.call_method(
        chain,
        jni::jni_str!("proceed"),
        jni::jni_sig!("([Ljava/lang/Object;)Ljava/lang/Object;"),
        &[JValue::Object(&arguments)],
    )?
    .l()
}
