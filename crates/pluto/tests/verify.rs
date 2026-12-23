const SOURCE: &[u8] = b"local t = {}\nfor i = 1, 10 do t[i] = i * 2 end\nfor k, v in pairs(t) do if v > 4 then print(k) end end\nlocal function f(x) return function() return x + t[1] end end\nreturn f(3)()";

fn compiled() -> Vec<u8> {
    astral_pluto::compile(SOURCE, "=verify").unwrap()
}

#[test]
fn accepts_compiled_chunks() {
    assert_eq!(astral_pluto::verify(&compiled()), Ok(()));
}

#[test]
fn rejects_truncated_chunks() {
    let bytecode = compiled();
    for length in 0..bytecode.len() {
        assert!(
            astral_pluto::verify(&bytecode[..length]).is_err(),
            "accepted {length} bytes"
        );
    }
}

#[test]
fn rejects_trailing_bytes() {
    let mut bytecode = compiled();
    bytecode.push(0);
    assert!(astral_pluto::verify(&bytecode).is_err());
}

#[test]
fn survives_every_single_byte_corruption() {
    let bytecode = compiled();
    for at in 0..bytecode.len() {
        for value in [0u8, 1, 0x7f, 0x80, 0xff, bytecode[at] ^ 0x55] {
            let mut corrupted = bytecode.clone();
            corrupted[at] = value;
            let _ = astral_pluto::verify(&corrupted);
        }
    }
}

#[test]
fn rejects_out_of_range_constants() {
    let bytecode = astral_pluto::compile(b"return 'a'", "=verify").unwrap();
    let loadk = bytecode
        .windows(4)
        .position(|window| {
            u32::from_le_bytes([window[0], window[1], window[2], window[3]]) & 0x7f == 3
        })
        .unwrap();
    let mut corrupted = bytecode.clone();
    corrupted[loadk + 3] = 0x40;
    assert!(astral_pluto::verify(&corrupted).is_err());
}

#[test]
fn rejects_skips_past_the_end() {
    let bytecode = astral_pluto::compile(b"return 'a'", "=verify").unwrap();
    let loadk = bytecode
        .windows(4)
        .position(|window| {
            u32::from_le_bytes([window[0], window[1], window[2], window[3]]) & 0x7f == 3
        })
        .unwrap();
    let mut corrupted = bytecode.clone();
    corrupted[loadk + 4..loadk + 8].copy_from_slice(&6u32.to_le_bytes());
    assert!(astral_pluto::verify(&corrupted).is_err());
}

#[test]
fn empty_chunk_compiles() {
    let bytecode = astral_pluto::compile(b"", "=empty").unwrap();
    assert_eq!(astral_pluto::verify(&bytecode), Ok(()));
}

#[test]
fn unterminated_alias_call_is_an_error() {
    assert!(astral_pluto::compile(b"$alias add(a, b) = a + b\nreturn add(1", "=alias").is_err());
}

#[test]
fn accepts_a_script_that_ends_with_a_list_or_a_piped_method() {
    for source in [
        "local t = { 1, 2, 3, 4, 5, 6, 7, 8, 9 }",
        "local box = { set = |self, value| -> value } ;(42) |> box:set",
    ] {
        let bytecode = astral_pluto::compile(source.as_bytes(), "=x").unwrap();
        assert_eq!(astral_pluto::verify(&bytecode), Ok(()), "{source}");
    }
}

#[test]
fn a_broken_try_is_rejected() {
    const TRYCALL: u32 = 87;
    const TRYTEST: u32 = 88;
    const JMP: u32 = 56;

    let bytecode =
        astral_pluto::compile(b"local f = print local v = try f(1) return v", "=x").unwrap();
    let place = |wanted: u32| {
        bytecode
            .windows(4)
            .position(|window| {
                u32::from_le_bytes([window[0], window[1], window[2], window[3]]) & 0x7f == wanted
                    && window[3] == if wanted == TRYCALL { 3 } else { 0 }
            })
            .unwrap()
    };

    let mut one_result = bytecode.clone();
    one_result[place(TRYCALL) + 3] = 2;
    assert!(astral_pluto::verify(&one_result).is_err());

    let mut no_return = bytecode.clone();
    let after = place(TRYTEST) + 4;
    no_return[after..after + 4].copy_from_slice(&JMP.to_le_bytes());
    assert!(astral_pluto::verify(&no_return).is_err());

    assert_eq!(astral_pluto::verify(&bytecode), Ok(()));
}
