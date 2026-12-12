use astral_dex::code::{Assembler, Invoke};
use astral_dex::{Class, Field, Method, MethodRef, field, method, parameter_words, proto, shorty};

pub const CLASS: &str = "AstralHook_";
pub const HOOKER_FIELD: &str = "hooker";
pub const HOOK_METHOD: &str = "hook";
pub const BACKUP_METHOD: &str = "backup";

const DESCRIPTOR: &str = "LAstralHook_;";
const OBJECT: &str = "Ljava/lang/Object;";
const OBJECTS: &str = "[Ljava/lang/Object;";
const PUBLIC_STATIC: u32 = 0x9;

const INDEX: u8 = 0;
const ARGUMENTS: u8 = 1;
const VALUE: u8 = 2;
const LOCALS: u16 = 3;

struct Boxed {
    class: &'static str,
    unbox: &'static str,
}

fn boxed(primitive: &str) -> Option<Boxed> {
    let (class, unbox) = match primitive {
        "Z" => ("Ljava/lang/Boolean;", "booleanValue"),
        "B" => ("Ljava/lang/Byte;", "byteValue"),
        "C" => ("Ljava/lang/Character;", "charValue"),
        "S" => ("Ljava/lang/Short;", "shortValue"),
        "I" => ("Ljava/lang/Integer;", "intValue"),
        "J" => ("Ljava/lang/Long;", "longValue"),
        "F" => ("Ljava/lang/Float;", "floatValue"),
        "D" => ("Ljava/lang/Double;", "doubleValue"),
        _ => return None,
    };
    Some(Boxed { class, unbox })
}

fn wide(descriptor: &str) -> bool {
    matches!(descriptor, "J" | "D")
}

fn erased(kind: char) -> String {
    if kind == 'L' {
        OBJECT.to_owned()
    } else {
        kind.to_string()
    }
}

pub struct Signature {
    pub returns: String,
    pub parameters: Vec<String>,
}

impl Signature {
    pub fn new(target: &str, is_static: bool) -> Option<Self> {
        let mut kinds = target.chars();
        let returns = erased(kinds.next()?);
        let receiver = (!is_static).then(|| OBJECT.to_owned());
        Some(Self {
            returns,
            parameters: receiver.into_iter().chain(kinds.map(erased)).collect(),
        })
    }

    fn proto(&self) -> astral_dex::Proto {
        let parameters: Vec<&str> = self.parameters.iter().map(String::as_str).collect();
        proto(&self.returns, &parameters)
    }

    pub fn descriptor(&self) -> String {
        format!("({}){}", self.parameters.concat(), self.returns)
    }
}

fn box_argument(code: &mut Assembler, descriptor: &str, register: u16) -> u8 {
    let Some(boxed) = boxed(descriptor) else {
        return register as u8;
    };
    code.invoke_static_range(
        method(boxed.class, "valueOf", proto(boxed.class, &[descriptor])),
        register,
    )
    .move_result_object(VALUE);
    VALUE
}

fn return_result(code: &mut Assembler, returns: &str) {
    if returns == "V" {
        code.return_void();
        return;
    }

    code.move_result_object(VALUE);

    let Some(boxed) = boxed(returns) else {
        code.return_object(VALUE);
        return;
    };

    code.check_cast(VALUE, boxed.class).invoke(
        Invoke::Virtual,
        method(boxed.class, boxed.unbox, proto(returns, &[])),
        &[VALUE],
    );

    if wide(returns) {
        code.move_result_wide(ARGUMENTS).return_wide(ARGUMENTS);
    } else {
        code.move_result(VALUE).return_value(VALUE);
    }
}

fn hook_method(signature: &Signature, hooker: &str, callback: MethodRef) -> Method {
    let proto = signature.proto();
    let mut code = Assembler::new(LOCALS + parameter_words(&proto));
    code.const16(INDEX, signature.parameters.len() as i16)
        .new_array(ARGUMENTS, INDEX, OBJECTS);
    let mut register = LOCALS;

    for (index, descriptor) in signature.parameters.iter().enumerate() {
        let value = box_argument(&mut code, descriptor, register);
        code.const16(INDEX, index as i16)
            .aput_object(value, ARGUMENTS, INDEX);
        register += if wide(descriptor) { 2 } else { 1 };
    }

    code.sget_object(VALUE, field(DESCRIPTOR, HOOKER_FIELD, hooker))
        .invoke(Invoke::Virtual, callback, &[VALUE, ARGUMENTS]);
    return_result(&mut code, &signature.returns);

    Method {
        name: HOOK_METHOD.to_owned(),
        proto,
        access: PUBLIC_STATIC,
        code: Some(code.finish()),
    }
}

fn backup_method(signature: &Signature) -> Method {
    let proto = signature.proto();
    let mut code = Assembler::new(1 + parameter_words(&proto));
    code.const4(0, 0).throw(0);
    Method {
        name: BACKUP_METHOD.to_owned(),
        proto,
        access: PUBLIC_STATIC,
        code: Some(code.finish()),
    }
}

pub fn hooker_descriptor(class_name: &str) -> String {
    format!("L{};", class_name.replace('.', "/"))
}

pub fn build(signature: &Signature, hooker: &str, callback: &str) -> Result<Vec<u8>, String> {
    let callback = method(hooker, callback, proto(OBJECT, &[OBJECTS]));
    let class = Class {
        descriptor: DESCRIPTOR.to_owned(),
        access: 1,
        superclass: OBJECT.to_owned(),
        interfaces: Vec::new(),
        fields: vec![Field {
            name: HOOKER_FIELD.to_owned(),
            descriptor: hooker.to_owned(),
            access: PUBLIC_STATIC,
        }],
        methods: vec![
            backup_method(signature),
            hook_method(signature, hooker, callback),
        ],
    };
    astral_dex::write(&[class])
}

pub fn signature_shorty(signature: &Signature) -> String {
    shorty(&signature.proto())
}
