use std::fs;
use std::path::Path;

use astral_pluto_vm::{Interner, Kind, Value, Vm, dump, load};

#[test]
fn a_loaded_chunk_dumps_to_the_same_bytes() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scripts");

    for entry in fs::read_dir(directory).expect("scripts directory") {
        let path = entry.expect("script entry").path();

        if path
            .extension()
            .is_none_or(|extension| extension != "pluto")
        {
            continue;
        }

        let source = fs::read(&path).expect("readable script");
        let bytecode = astral_pluto::compile(&source, "@script").expect("compiles");
        let proto = load(&bytecode, &mut Interner::default()).expect("loads");
        assert!(dump(&proto, false) == bytecode, "{}", path.display());
        let stripped = dump(&proto, true);
        assert!(stripped.len() < bytecode.len());
        let again = load(&stripped, &mut Interner::default()).expect("a stripped chunk loads");
        assert!(dump(&again, true) == stripped, "{}", path.display());
    }
}

fn nested(vm: &mut Vm, strip: bool) -> Value {
    let source = br#"local seen = 3
        return function(n)
            local function double(x) return x * 2 end
            return double(n) + 0.5, "a string that is longer than forty characters, twice", seen, math.type(n)
        end"#;
    let function = vm
        .run(source, "@nested")
        .ok()
        .and_then(|results| results.into_iter().next())
        .expect("a function");
    let Kind::Lua(closure) = function.kind() else {
        panic!("not a Lua function");
    };
    let bytecode = dump(&closure.proto, strip);
    vm.load_bytecode(&bytecode).ok().expect("loads")
}

#[test]
fn a_nested_function_survives_a_dump() {
    for strip in [false, true] {
        let mut vm = Vm::new();
        let copy = nested(&mut vm, strip);
        let Kind::Lua(closure) = copy.kind() else {
            panic!("not a Lua function");
        };
        assert_eq!(closure.proto.line(0).is_none(), strip);
        assert_eq!(closure.proto.source.is_empty(), strip);
        assert_eq!(closure.upvalues.len(), 2);
    }
}
