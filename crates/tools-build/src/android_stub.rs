use crate::dex::{self, Class, Field, FieldRef, Method, MethodRef, field, method, proto};
use crate::dex_code::{Assembler, Invoke, Kind};

const PUBLIC: u32 = 0x1;
const PRIVATE: u32 = 0x2;
const PROTECTED: u32 = 0x4;
const STATIC: u32 = 0x8;
const FINAL: u32 = 0x10;
const NATIVE: u32 = 0x100;
const CONSTRUCTOR: u32 = 0x1_0000;

const OBJECT: &str = "Ljava/lang/Object;";
const STRING: &str = "Ljava/lang/String;";
const CLASS: &str = "Ljava/lang/Class;";
const THROWABLE: &str = "Ljava/lang/Throwable;";
const OBJECTS: &str = "[Ljava/lang/Object;";
const CLASSES: &str = "[Ljava/lang/Class;";
const CLASS_LOADER: &str = "Ljava/lang/ClassLoader;";
const METHOD: &str = "Ljava/lang/reflect/Method;";
const EXECUTABLE: &str = "Ljava/lang/reflect/Executable;";
const APPLICATION_INFO: &str = "Landroid/content/pm/ApplicationInfo;";
const INTENT: &str = "Landroid/content/Intent;";
const FACTORY: &str = "Landroid/app/AppComponentFactory;";
const PACKAGE_READY: &str = "Lio/github/libxposed/api/XposedModuleInterface$PackageReadyParam;";

const ASTRAL: &str = "Lapp/astral/android/Astral;";
const LOADER: &str = "Lapp/astral/android/Loader;";
const NATIVE_CLASS: &str = "Lapp/astral/android/Native;";
const HANDLER: &str = "Lapp/astral/android/NativeHandler;";
const HOOK: &str = "Lapp/astral/android/NativeHook;";
const CHAIN: &str = "Lapp/astral/android/NativeChain;";

const LINK_CLASS: &str = "Lapp/astral/android/LinkActivity;";
const ACTIVITY: &str = "Landroid/app/Activity;";
const BUNDLE: &str = "Landroid/os/Bundle;";
const URI: &str = "Landroid/net/Uri;";

pub const LINK_ACTIVITY: &str = "app.astral.android.LinkActivity";
pub const LINK_SCHEME: &str = "astral";
const LINK_START: &str = "^astral://";
const DISCORD_LINK_START: &str = "discord://app/astral/";
const ACTION_VIEW: &str = "android.intent.action.VIEW";
const FAILED_LINK: &str = "Failed to open an astral link in Discord";

const DISCORD: &str = "com.discord";
const LOG_TAG: &str = "astral";
const LIBRARY_FILE: &str = "/libastral.so";
const LIBRARY_NAME: &str = "astral";
const FAILED_TO_START: &str = "Failed to start astral";
const FAILED_FACTORY: &str = "Failed to create Discord's component factory";
const FAILED_HOOK: &str = "A hook failed; running the original method";

pub struct LoaderConfig<'a> {
    pub factory: Option<&'a str>,
    pub signature: &'a str,
}

fn invoke_named() -> MethodRef {
    method(
        NATIVE_CLASS,
        "invokeNamed",
        proto(OBJECT, &["J", OBJECT, STRING, OBJECT]),
    )
}

fn release_handler() -> MethodRef {
    method(NATIVE_CLASS, "releaseHandler", proto("V", &["J"]))
}

fn object_init() -> MethodRef {
    method(OBJECT, "<init>", proto("V", &[]))
}

fn log_error() -> MethodRef {
    method(
        "Landroid/util/Log;",
        "e",
        proto("I", &[STRING, STRING, THROWABLE]),
    )
}

fn string_equals() -> MethodRef {
    method(STRING, "equals", proto("Z", &[OBJECT]))
}

fn process_name() -> MethodRef {
    method(
        "Landroid/app/Application;",
        "getProcessName",
        proto(STRING, &[]),
    )
}

fn handle(class: &str) -> FieldRef {
    field(class, "handle", "J")
}

fn class(descriptor: &str, superclass: &str, interfaces: &[&str]) -> Class {
    Class {
        descriptor: descriptor.to_owned(),
        access: PUBLIC | FINAL,
        superclass: superclass.to_owned(),
        interfaces: interfaces.iter().map(|name| (*name).to_owned()).collect(),
        fields: Vec::new(),
        methods: Vec::new(),
    }
}

fn member(name: &str, descriptor: &str, access: u32) -> Field {
    Field {
        name: name.to_owned(),
        descriptor: descriptor.to_owned(),
        access,
    }
}

fn coded(name: &str, proto: dex::Proto, access: u32, code: &mut Assembler) -> Method {
    Method {
        name: name.to_owned(),
        proto,
        access,
        code: Some(code.finish()),
    }
}

fn native(name: &str, proto: dex::Proto) -> Method {
    Method {
        name: name.to_owned(),
        proto,
        access: STATIC | NATIVE,
        code: None,
    }
}

fn log_failure(code: &mut Assembler, exception: u8, scratch: u8, message: &str) {
    code.const_string(scratch, LOG_TAG)
        .const_string(scratch + 1, message)
        .invoke(
            Invoke::Static,
            log_error(),
            &[scratch, scratch + 1, exception],
        );
}

fn handle_constructor(descriptor: &str, superclass: &str) -> Method {
    let mut code = Assembler::new(3);
    code.invoke(
        Invoke::Direct,
        method(superclass, "<init>", proto("V", &[])),
        &[0],
    )
    .iput(Kind::Wide, 1, 0, handle(descriptor))
    .return_void();
    coded(
        "<init>",
        proto("V", &["J"]),
        PUBLIC | CONSTRUCTOR,
        &mut code,
    )
}

fn finalizer(descriptor: &str) -> Method {
    let mut code = Assembler::new(3);
    code.iget(Kind::Wide, 0, 2, handle(descriptor))
        .invoke(Invoke::Static, release_handler(), &[0, 1])
        .return_void();
    coded("finalize", proto("V", &[]), PROTECTED, &mut code)
}

#[derive(Clone, Copy)]
enum Returns {
    Nothing,
    Object,
    True,
}

fn forwarder(descriptor: &str, name: &str, parameters: &[&str], returns: Returns) -> Method {
    const LOCALS: u8 = 5;
    let receiver = LOCALS;
    let mut code = Assembler::new(u16::from(LOCALS) + 1 + parameters.len() as u16);
    code.iget(Kind::Wide, 0, receiver, handle(descriptor))
        .const_string(2, name)
        .const4(4, parameters.len() as i8)
        .new_array(3, 4, OBJECTS);

    for index in 0..parameters.len() {
        code.const4(4, index as i8)
            .aput_object(receiver + 1 + index as u8, 3, 4);
    }

    code.invoke(Invoke::Static, invoke_named(), &[0, 1, receiver, 2, 3]);

    let return_type = match returns {
        Returns::Nothing => {
            code.return_void();
            "V"
        }
        Returns::Object => {
            code.move_result_object(0).return_object(0);
            OBJECT
        }
        Returns::True => {
            code.move_result_object(0)
                .sget_object(
                    1,
                    field("Ljava/lang/Boolean;", "TRUE", "Ljava/lang/Boolean;"),
                )
                .invoke(
                    Invoke::Virtual,
                    method("Ljava/lang/Boolean;", "equals", proto("Z", &[OBJECT])),
                    &[1, 0],
                )
                .move_result(0)
                .return_value(0);
            "Z"
        }
    };

    coded(name, proto(return_type, parameters), PUBLIC, &mut code)
}

fn handle_class(
    descriptor: &str,
    superclass: &str,
    interfaces: &[&str],
    methods: Vec<Method>,
) -> Class {
    let mut built = class(descriptor, superclass, interfaces);
    built.fields.push(member("handle", "J", PRIVATE | FINAL));
    built
        .methods
        .push(handle_constructor(descriptor, superclass));
    built.methods.push(finalizer(descriptor));
    built.methods.extend(methods);
    built
}

fn native_class() -> Result<Class, String> {
    let mut built = class(NATIVE_CLASS, OBJECT, &[]);
    built.methods = crate::jni_bindings::native_exports()?
        .into_iter()
        .map(|export| {
            let parameters: Vec<&str> = export.parameters.iter().map(String::as_str).collect();
            native(&export.name, proto(&export.returns, &parameters))
        })
        .collect();
    Ok(built)
}

fn astral_class() -> Class {
    let mut built = class(ASTRAL, "Lio/github/libxposed/api/XposedModule;", &[]);
    let mut constructor = Assembler::new(1);
    constructor
        .invoke(
            Invoke::Direct,
            method(
                "Lio/github/libxposed/api/XposedModule;",
                "<init>",
                proto("V", &[]),
            ),
            &[0],
        )
        .return_void();
    let (this, param) = (3, 4);
    let mut ready = Assembler::new(5);
    ready
        .invoke(
            Invoke::Interface,
            method(PACKAGE_READY, "isFirstPackage", proto("Z", &[])),
            &[param],
        )
        .move_result(0)
        .if_eqz(0, "done")
        .invoke(
            Invoke::Interface,
            method(PACKAGE_READY, "getPackageName", proto(STRING, &[])),
            &[param],
        )
        .move_result_object(0)
        .const_string(1, DISCORD)
        .invoke(Invoke::Virtual, string_equals(), &[1, 0])
        .move_result(0)
        .if_eqz(0, "done")
        .invoke(Invoke::Static, process_name(), &[])
        .move_result_object(0)
        .invoke(Invoke::Virtual, string_equals(), &[1, 0])
        .move_result(0)
        .if_eqz(0, "done")
        .label("start")
        .invoke(
            Invoke::Virtual,
            method(
                ASTRAL,
                "getModuleApplicationInfo",
                proto(APPLICATION_INFO, &[]),
            ),
            &[this],
        )
        .move_result_object(0)
        .iget(
            Kind::Object,
            0,
            0,
            field(APPLICATION_INFO, "nativeLibraryDir", STRING),
        )
        .const_string(1, LIBRARY_FILE)
        .invoke(
            Invoke::Virtual,
            method(STRING, "concat", proto(STRING, &[STRING])),
            &[0, 1],
        )
        .move_result_object(0)
        .invoke(
            Invoke::Static,
            method("Ljava/lang/System;", "load", proto("V", &[STRING])),
            &[0],
        )
        .const_class(0, HANDLER)
        .invoke(
            Invoke::Static,
            method(NATIVE_CLASS, "start", proto("V", &[OBJECT, OBJECT, CLASS])),
            &[this, param, 0],
        )
        .label("end")
        .label("done")
        .return_void()
        .label("failed")
        .move_exception(0);
    log_failure(&mut ready, 0, 1, FAILED_TO_START);
    ready.return_void().catching("start", "end", "failed", None);
    built.methods = vec![
        coded(
            "<init>",
            proto("V", &[]),
            PUBLIC | CONSTRUCTOR,
            &mut constructor,
        ),
        coded(
            "onPackageReady",
            proto("V", &[PACKAGE_READY]),
            PUBLIC,
            &mut ready,
        ),
    ];
    built
}

fn original_field() -> FieldRef {
    field(LOADER, "original", FACTORY)
}

fn delegate(name: &str, returns: &str, parameters: &[&str]) -> Method {
    let receiver = 1u8;
    let mut code = Assembler::new(2 + parameters.len() as u16);
    let arguments: Vec<u8> = std::iter::once(0)
        .chain((0..parameters.len() as u8).map(|index| receiver + 1 + index))
        .collect();
    code.iget(Kind::Object, 0, receiver, original_field())
        .invoke(
            Invoke::Virtual,
            method(FACTORY, name, proto(returns, parameters)),
            &arguments,
        )
        .move_result_object(0)
        .return_object(0);
    coded(name, proto(returns, parameters), PUBLIC, &mut code)
}

fn create_original(code: &mut Assembler, factory: Option<&str>, this: u8, loader: u8) {
    let Some(factory) = factory.filter(|name| !name.is_empty()) else {
        return;
    };

    code.label("factory_start")
        .const_string(0, factory)
        .invoke(
            Invoke::Virtual,
            method(CLASS_LOADER, "loadClass", proto(CLASS, &[STRING])),
            &[loader, 0],
        )
        .move_result_object(0)
        .invoke(
            Invoke::Virtual,
            method(CLASS, "newInstance", proto(OBJECT, &[])),
            &[0],
        )
        .move_result_object(0)
        .check_cast(0, FACTORY)
        .iput(Kind::Object, 0, this, original_field())
        .label("factory_end")
        .goto("boot")
        .label("factory_failed")
        .move_exception(0);
    log_failure(code, 0, 1, FAILED_FACTORY);
    code.catching("factory_start", "factory_end", "factory_failed", None);
}

fn loader_class(config: &LoaderConfig) -> Class {
    let mut built = class(LOADER, FACTORY, &[]);
    built.fields.push(member("original", FACTORY, PRIVATE));
    let mut constructor = Assembler::new(2);
    constructor
        .invoke(
            Invoke::Direct,
            method(FACTORY, "<init>", proto("V", &[])),
            &[1],
        )
        .new_instance(0, FACTORY)
        .invoke(
            Invoke::Direct,
            method(FACTORY, "<init>", proto("V", &[])),
            &[0],
        )
        .iput(Kind::Object, 0, 1, original_field())
        .return_void();
    let (this, loader, info) = (5, 6, 7);
    let mut instantiate = Assembler::new(8);
    create_original(&mut instantiate, config.factory, this, loader);
    instantiate
        .label("boot")
        .invoke(Invoke::Static, process_name(), &[])
        .move_result_object(0)
        .const_string(1, DISCORD)
        .invoke(Invoke::Virtual, string_equals(), &[1, 0])
        .move_result(0)
        .if_eqz(0, "delegate")
        .label("boot_start")
        .const_string(0, LIBRARY_NAME)
        .invoke(
            Invoke::Static,
            method("Ljava/lang/System;", "loadLibrary", proto("V", &[STRING])),
            &[0],
        )
        .const_string(0, config.signature)
        .const_class(1, HANDLER)
        .invoke(
            Invoke::Static,
            method(
                NATIVE_CLASS,
                "boot",
                proto("V", &[OBJECT, OBJECT, STRING, CLASS]),
            ),
            &[loader, info, 0, 1],
        )
        .label("boot_end")
        .goto("delegate")
        .label("boot_failed")
        .move_exception(0);
    log_failure(&mut instantiate, 0, 1, FAILED_TO_START);
    instantiate
        .label("delegate")
        .iget(Kind::Object, 0, this, original_field())
        .invoke(
            Invoke::Virtual,
            method(
                FACTORY,
                "instantiateClassLoader",
                proto(CLASS_LOADER, &[CLASS_LOADER, APPLICATION_INFO]),
            ),
            &[0, loader, info],
        )
        .move_result_object(0)
        .return_object(0)
        .catching("boot_start", "boot_end", "boot_failed", None);
    built.methods = vec![
        coded(
            "<init>",
            proto("V", &[]),
            PUBLIC | CONSTRUCTOR,
            &mut constructor,
        ),
        coded(
            "instantiateClassLoader",
            proto(CLASS_LOADER, &[CLASS_LOADER, APPLICATION_INFO]),
            PUBLIC,
            &mut instantiate,
        ),
        delegate(
            "instantiateApplication",
            "Landroid/app/Application;",
            &[CLASS_LOADER, STRING],
        ),
        delegate(
            "instantiateActivity",
            "Landroid/app/Activity;",
            &[CLASS_LOADER, STRING, INTENT],
        ),
        delegate(
            "instantiateReceiver",
            "Landroid/content/BroadcastReceiver;",
            &[CLASS_LOADER, STRING, INTENT],
        ),
        delegate(
            "instantiateService",
            "Landroid/app/Service;",
            &[CLASS_LOADER, STRING, INTENT],
        ),
        delegate(
            "instantiateProvider",
            "Landroid/content/ContentProvider;",
            &[CLASS_LOADER, STRING],
        ),
    ];
    built
}

fn hook_field(name: &str, descriptor: &str) -> FieldRef {
    field(HOOK, name, descriptor)
}

fn chain_field(name: &str, descriptor: &str) -> FieldRef {
    field(CHAIN, name, descriptor)
}

fn hook_class() -> Class {
    let mut built = class(HOOK, OBJECT, &[]);
    built.fields = vec![
        member("handle", "J", PRIVATE | FINAL),
        member("passthrough", "Z", PRIVATE | FINAL),
        member("instance", "Z", FINAL),
        member("backup", METHOD, 0),
    ];
    let mut constructor = Assembler::new(6);
    constructor
        .invoke(Invoke::Direct, object_init(), &[1])
        .iput(Kind::Wide, 2, 1, hook_field("handle", "J"))
        .iput(Kind::Boolean, 5, 1, hook_field("passthrough", "Z"))
        .invoke(
            Invoke::Virtual,
            method(EXECUTABLE, "getModifiers", proto("I", &[])),
            &[4],
        )
        .move_result(0)
        .invoke(
            Invoke::Static,
            method(
                "Ljava/lang/reflect/Modifier;",
                "isStatic",
                proto("Z", &["I"]),
            ),
            &[0],
        )
        .move_result(0)
        .if_nez(0, "static")
        .const4(0, 1)
        .goto("store")
        .label("static")
        .const4(0, 0)
        .label("store")
        .iput(Kind::Boolean, 0, 1, hook_field("instance", "Z"))
        .return_void();
    let mut callback_method = Assembler::new(5);
    callback_method
        .const_class(0, HOOK)
        .const_string(1, "callback")
        .const4(2, 1)
        .new_array(2, 2, CLASSES)
        .const_class(3, OBJECTS)
        .const4(4, 0)
        .aput_object(3, 2, 4)
        .invoke(
            Invoke::Virtual,
            method(
                CLASS,
                "getDeclaredMethod",
                proto(METHOD, &[STRING, CLASSES]),
            ),
            &[0, 1, 2],
        )
        .move_result_object(0)
        .return_object(0);
    let (this, arguments) = (6, 7);
    let mut callback = Assembler::new(8);
    callback
        .new_instance(5, CHAIN)
        .invoke(
            Invoke::Direct,
            method(CHAIN, "<init>", proto("V", &[HOOK, OBJECTS])),
            &[5, this, arguments],
        )
        .label("start")
        .iget(Kind::Wide, 0, this, hook_field("handle", "J"))
        .const_string(2, "intercept")
        .const4(4, 1)
        .new_array(3, 4, OBJECTS)
        .const4(4, 0)
        .aput_object(5, 3, 4)
        .invoke(Invoke::Static, invoke_named(), &[0, 1, this, 2, 3])
        .move_result_object(0)
        .label("end")
        .return_object(0)
        .label("failed")
        .move_exception(0)
        .iget(Kind::Boolean, 1, this, hook_field("passthrough", "Z"))
        .if_nez(1, "rethrow")
        .iget(Kind::Boolean, 1, 5, chain_field("originalFailed", "Z"))
        .if_nez(1, "rethrow");
    log_failure(&mut callback, 0, 1, FAILED_HOOK);
    callback
        .iget(Kind::Boolean, 1, 5, chain_field("proceeded", "Z"))
        .if_eqz(1, "run")
        .iget(Kind::Object, 1, 5, chain_field("result", OBJECT))
        .return_object(1)
        .label("run")
        .invoke(
            Invoke::Virtual,
            method(CHAIN, "proceed", proto(OBJECT, &[])),
            &[5],
        )
        .move_result_object(1)
        .return_object(1)
        .label("rethrow")
        .throw(0)
        .catching("start", "end", "failed", None);
    built.methods = vec![
        coded(
            "<init>",
            proto("V", &["J", EXECUTABLE, "Z"]),
            PUBLIC | CONSTRUCTOR,
            &mut constructor,
        ),
        coded(
            "callbackMethod",
            proto(METHOD, &[]),
            STATIC,
            &mut callback_method,
        ),
        coded("callback", proto(OBJECT, &[OBJECTS]), PUBLIC, &mut callback),
        finalizer(HOOK),
    ];
    built
}

fn first() -> MethodRef {
    method(CHAIN, "first", proto("I", &[]))
}

fn chain_invoke() -> MethodRef {
    method(CHAIN, "invoke", proto(OBJECT, &[OBJECTS]))
}

fn copy_of_range() -> MethodRef {
    method(
        "Ljava/util/Arrays;",
        "copyOfRange",
        proto(OBJECTS, &[OBJECTS, "I", "I"]),
    )
}

fn arguments_field() -> FieldRef {
    chain_field("arguments", OBJECTS)
}

fn chain_class() -> Class {
    let mut built = class(CHAIN, OBJECT, &[]);
    built.fields = vec![
        member("hook", HOOK, PRIVATE | FINAL),
        member("arguments", OBJECTS, PRIVATE | FINAL),
        member("proceeded", "Z", 0),
        member("originalFailed", "Z", 0),
        member("result", OBJECT, 0),
    ];
    let mut constructor = Assembler::new(3);
    constructor
        .invoke(Invoke::Direct, object_init(), &[0])
        .iput(Kind::Object, 1, 0, chain_field("hook", HOOK))
        .iput(Kind::Object, 2, 0, arguments_field())
        .return_void();
    let mut first_code = Assembler::new(2);
    first_code
        .iget(Kind::Object, 0, 1, chain_field("hook", HOOK))
        .iget(Kind::Boolean, 0, 0, hook_field("instance", "Z"))
        .return_value(0);
    let mut this_object = Assembler::new(3);
    this_object
        .invoke(Invoke::Direct, first(), &[2])
        .move_result(0)
        .if_eqz(0, "none")
        .iget(Kind::Object, 1, 2, arguments_field())
        .const4(0, 0)
        .aget_object(0, 1, 0)
        .return_object(0)
        .label("none")
        .const4(0, 0)
        .return_object(0);
    let mut argument = Assembler::new(4);
    argument
        .invoke(Invoke::Direct, first(), &[2])
        .move_result(0)
        .add_int(0, 0, 3)
        .iget(Kind::Object, 1, 2, arguments_field())
        .aget_object(0, 1, 0)
        .return_object(0);
    let mut all_arguments = Assembler::new(4);
    all_arguments
        .iget(Kind::Object, 0, 3, arguments_field())
        .invoke(Invoke::Direct, first(), &[3])
        .move_result(1)
        .array_length(2, 0)
        .invoke(Invoke::Static, copy_of_range(), &[0, 1, 2])
        .move_result_object(0)
        .invoke(
            Invoke::Static,
            method(
                "Ljava/util/Arrays;",
                "asList",
                proto("Ljava/util/List;", &[OBJECTS]),
            ),
            &[0],
        )
        .move_result_object(0)
        .return_object(0);
    let mut proceed = Assembler::new(2);
    proceed
        .iget(Kind::Object, 0, 1, arguments_field())
        .invoke(Invoke::Direct, chain_invoke(), &[1, 0])
        .move_result_object(0)
        .return_object(0);
    let (this, replaced) = (6, 7);
    let mut proceed_with = Assembler::new(8);
    proceed_with
        .iget(Kind::Object, 0, this, arguments_field())
        .invoke(
            Invoke::Virtual,
            method(OBJECTS, "clone", proto(OBJECT, &[])),
            &[0],
        )
        .move_result_object(0)
        .check_cast(0, OBJECTS)
        .invoke(Invoke::Direct, first(), &[this])
        .move_result(1)
        .array_length(2, replaced)
        .array_length(3, 0)
        .sub_int(3, 3, 1)
        .if_ge(3, 2, "replaced_fits")
        .goto("copy")
        .label("replaced_fits")
        .array_length(3, replaced)
        .label("copy")
        .const4(4, 0)
        .invoke(
            Invoke::Static,
            method(
                "Ljava/lang/System;",
                "arraycopy",
                proto("V", &[OBJECT, "I", OBJECT, "I", "I"]),
            ),
            &[replaced, 4, 0, 1, 3],
        )
        .invoke(Invoke::Direct, chain_invoke(), &[this, 0])
        .move_result_object(0)
        .return_object(0);
    let (this, full) = (5, 6);
    let mut invoke = Assembler::new(7);
    invoke
        .label("start")
        .invoke(Invoke::Direct, first(), &[this])
        .move_result(0)
        .const4(1, 0)
        .if_eqz(0, "call")
        .const4(2, 0)
        .aget_object(1, full, 2)
        .label("call")
        .array_length(2, full)
        .invoke(Invoke::Static, copy_of_range(), &[full, 0, 2])
        .move_result_object(2)
        .iget(Kind::Object, 3, this, chain_field("hook", HOOK))
        .iget(Kind::Object, 3, 3, hook_field("backup", METHOD))
        .invoke(
            Invoke::Virtual,
            method(METHOD, "invoke", proto(OBJECT, &[OBJECT, OBJECTS])),
            &[3, 1, 2],
        )
        .move_result_object(1)
        .iput(Kind::Object, 1, this, chain_field("result", OBJECT))
        .const4(0, 1)
        .iput(Kind::Boolean, 0, this, chain_field("proceeded", "Z"))
        .label("end")
        .return_object(1)
        .label("failed")
        .move_exception(0)
        .const4(1, 1)
        .iput(Kind::Boolean, 1, this, chain_field("originalFailed", "Z"))
        .invoke(
            Invoke::Virtual,
            method(
                "Ljava/lang/reflect/InvocationTargetException;",
                "getCause",
                proto(THROWABLE, &[]),
            ),
            &[0],
        )
        .move_result_object(0)
        .throw(0)
        .catching(
            "start",
            "end",
            "failed",
            Some("Ljava/lang/reflect/InvocationTargetException;"),
        );
    built.methods = vec![
        coded(
            "<init>",
            proto("V", &[HOOK, OBJECTS]),
            PUBLIC | CONSTRUCTOR,
            &mut constructor,
        ),
        coded("first", proto("I", &[]), PRIVATE, &mut first_code),
        coded(
            "getThisObject",
            proto(OBJECT, &[]),
            PUBLIC,
            &mut this_object,
        ),
        coded("getArg", proto(OBJECT, &["I"]), PUBLIC, &mut argument),
        coded(
            "getArgs",
            proto("Ljava/util/List;", &[]),
            PUBLIC,
            &mut all_arguments,
        ),
        coded("proceed", proto(OBJECT, &[]), PUBLIC, &mut proceed),
        coded(
            "proceed",
            proto(OBJECT, &[OBJECTS]),
            PUBLIC,
            &mut proceed_with,
        ),
        coded("invoke", proto(OBJECT, &[OBJECTS]), PRIVATE, &mut invoke),
    ];
    built
}

fn handler_class() -> Class {
    let mut invoke = Assembler::new(6);
    invoke
        .iget(Kind::Wide, 0, 2, handle(HANDLER))
        .invoke(
            Invoke::Static,
            method(
                NATIVE_CLASS,
                "invokeHandler",
                proto(OBJECT, &["J", OBJECT, OBJECT, OBJECT]),
            ),
            &[0, 1, 3, 4, 5],
        )
        .move_result_object(0)
        .return_object(0);
    handle_class(
        HANDLER,
        OBJECT,
        &["Ljava/lang/reflect/InvocationHandler;"],
        vec![coded(
            "invoke",
            proto(OBJECT, &[OBJECT, METHOD, OBJECTS]),
            PUBLIC,
            &mut invoke,
        )],
    )
}

fn forwarding_classes() -> Vec<Class> {
    const RECEIVER: &str = "Lapp/astral/android/NativeBroadcastReceiver;";
    const HOOKER: &str = "Lapp/astral/android/NativeHooker;";
    const NETWORK: &str = "Lapp/astral/android/NativeNetworkCallback;";
    const WEB: &str = "Lapp/astral/android/NativeWebViewClient;";
    vec![
        handle_class(
            RECEIVER,
            "Landroid/content/BroadcastReceiver;",
            &[],
            vec![forwarder(
                RECEIVER,
                "onReceive",
                &["Landroid/content/Context;", INTENT],
                Returns::Nothing,
            )],
        ),
        handle_class(
            HOOKER,
            OBJECT,
            &["Lio/github/libxposed/api/XposedInterface$Hooker;"],
            vec![forwarder(
                HOOKER,
                "intercept",
                &["Lio/github/libxposed/api/XposedInterface$Chain;"],
                Returns::Object,
            )],
        ),
        handle_class(
            NETWORK,
            "Landroid/net/ConnectivityManager$NetworkCallback;",
            &[],
            vec![
                forwarder(
                    NETWORK,
                    "onAvailable",
                    &["Landroid/net/Network;"],
                    Returns::Nothing,
                ),
                forwarder(
                    NETWORK,
                    "onLost",
                    &["Landroid/net/Network;"],
                    Returns::Nothing,
                ),
            ],
        ),
        handle_class(
            WEB,
            "Landroid/webkit/WebViewClient;",
            &[],
            vec![forwarder(
                WEB,
                "shouldOverrideUrlLoading",
                &[
                    "Landroid/webkit/WebView;",
                    "Landroid/webkit/WebResourceRequest;",
                ],
                Returns::True,
            )],
        ),
    ]
}

fn link_class() -> Class {
    let mut built = class(LINK_CLASS, ACTIVITY, &[]);
    let mut constructor = Assembler::new(1);
    constructor
        .invoke(
            Invoke::Direct,
            method(ACTIVITY, "<init>", proto("V", &[])),
            &[0],
        )
        .return_void();
    let (link, find, replacement, intent, action) = (0, 1, 2, 1, 2);
    let (this, saved) = (3, 4);
    let mut create = Assembler::new(5);
    create
        .invoke(
            Invoke::Super,
            method(ACTIVITY, "onCreate", proto("V", &[BUNDLE])),
            &[this, saved],
        )
        .label("open_start")
        .invoke(
            Invoke::Virtual,
            method(ACTIVITY, "getIntent", proto(INTENT, &[])),
            &[this],
        )
        .move_result_object(link)
        .invoke(
            Invoke::Virtual,
            method(INTENT, "getDataString", proto(STRING, &[])),
            &[link],
        )
        .move_result_object(link)
        .const_string(find, LINK_START)
        .const_string(replacement, DISCORD_LINK_START)
        .invoke(
            Invoke::Virtual,
            method(STRING, "replaceFirst", proto(STRING, &[STRING, STRING])),
            &[link, find, replacement],
        )
        .move_result_object(link)
        .invoke(
            Invoke::Static,
            method(URI, "parse", proto(URI, &[STRING])),
            &[link],
        )
        .move_result_object(link)
        .new_instance(intent, INTENT)
        .const_string(action, ACTION_VIEW)
        .invoke(
            Invoke::Direct,
            method(INTENT, "<init>", proto("V", &[STRING, URI])),
            &[intent, action, link],
        )
        .const_string(action, DISCORD)
        .invoke(
            Invoke::Virtual,
            method(INTENT, "setPackage", proto(INTENT, &[STRING])),
            &[intent, action],
        )
        .invoke(
            Invoke::Virtual,
            method(ACTIVITY, "startActivity", proto("V", &[INTENT])),
            &[this, intent],
        )
        .label("open_end")
        .goto("finish")
        .label("open_failed")
        .move_exception(0);
    log_failure(&mut create, 0, 1, FAILED_LINK);
    create
        .label("finish")
        .invoke(
            Invoke::Virtual,
            method(ACTIVITY, "finish", proto("V", &[])),
            &[this],
        )
        .return_void()
        .catching("open_start", "open_end", "open_failed", None);
    built.methods = vec![
        coded(
            "<init>",
            proto("V", &[]),
            PUBLIC | CONSTRUCTOR,
            &mut constructor,
        ),
        coded("onCreate", proto("V", &[BUNDLE]), PROTECTED, &mut create),
    ];
    built
}

pub fn classes(config: &LoaderConfig) -> Result<Vec<Class>, String> {
    let mut all = vec![
        astral_class(),
        loader_class(config),
        native_class()?,
        handler_class(),
        hook_class(),
        chain_class(),
        link_class(),
    ];
    all.extend(forwarding_classes());
    Ok(all)
}

pub fn dex(config: &LoaderConfig) -> Result<Vec<u8>, String> {
    dex::write(&classes(config)?)
}
