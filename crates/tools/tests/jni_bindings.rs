use astral_tools::jni_bindings::exports;

const SOURCE: &str = r#"
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_astral_android_Native_initialize<'local>(
    env: EnvUnowned<'local>,
    _: JClass<'local>,
    property_names: JObjectArray<'local>,
    data_directory: JString<'local>,
    retries: jni::sys::jint,
) -> jint {
    0
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_astral_android_Native_attachBridge<'local>(_: EnvUnowned<'local>, _: JClass<'local>, bridge: JClass<'local>) {}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_astral_android_Native_invokeNamed<'local>(
    env: EnvUnowned<'local>,
    _: JClass<'local>,
    body: JByteArray<'local>,
) -> jobject {
    core::ptr::null_mut()
}
"#;

#[test]
fn reads_exports_with_dex_types() {
    let found = exports(SOURCE).unwrap();
    assert_eq!(found.len(), 3);
    assert_eq!(found[0].name, "initialize");
    assert_eq!(
        found[0].parameters,
        ["[Ljava/lang/String;", "Ljava/lang/String;", "I"]
    );
    assert_eq!(found[0].returns, "I");
    assert_eq!(found[1].parameters, ["Ljava/lang/Class;"]);
    assert_eq!(found[1].returns, "V");
    assert_eq!(found[2].returns, "Ljava/lang/Object;");
}

#[test]
fn rejects_unknown_types() {
    let unknown = SOURCE.replace("JByteArray<'local>", "JIntArray<'local>");
    assert!(exports(&unknown).unwrap_err().contains("JIntArray"));
}
