fn run(source: &str) -> String {
    astral_pluto_vm::run_to_string(source.as_bytes(), "=pack")
}

const HEX: &str = r#"
local function hex(text)
  return (text:gsub(".", function(byte) return string.format("%02x", byte:byte()) end))
end
"#;

#[test]
fn packs_integers_in_either_byte_order() {
    let output = run(&format!(
        "{HEX}print(hex(string.pack('<i8', -2)), hex(string.pack('>I3', 0x010203)), hex(string.pack('<I4I2', 1, 2)))"
    ));
    assert_eq!(output, "feffffffffffffff\t010203\t010000000200\n");
}

#[test]
fn unpacks_values_and_the_next_position() {
    let output = run(
        "print(string.unpack('<I2', '\\1\\2'))\nprint(string.unpack('<i2', '\\255\\255'))\nprint(string.unpack('<i8', string.pack('<i8', -123456789)))",
    );
    assert_eq!(output, "513\t3\n-1\t3\n-123456789\t9\n");
}

#[test]
fn packs_strings_and_floats() {
    let output = run(&format!(
        "{HEX}print(hex(string.pack('z', 'ab')), hex(string.pack('s1', 'ab')), string.unpack('<d', string.pack('<d', 1.5)), string.unpack('s1', '\\2abX'))"
    ));
    assert_eq!(output, "616200\t026162\t1.5\tab\t4\n");
}

#[test]
fn measures_fixed_formats_with_alignment() {
    let output = run(
        "print(string.packsize('<I4I2'), string.packsize('!4 I2 I4'), pcall(string.packsize, 'z'))",
    );
    assert!(output.starts_with("6\t8\tfalse\t"), "{output}");
}

#[test]
fn rejects_values_that_overflow_their_size() {
    let output = run("print(pcall(string.pack, 'B', 256))");
    assert!(
        output.starts_with("false\t") && output.contains("overflow"),
        "{output}"
    );
}

#[test]
fn reads_varints_with_repeat_until_locals() {
    let output = run(r#"
local function read_varint(bytes, at)
    local value, shift = 0, 0
    repeat
        local byte = bytes:byte(at)
        if not byte or shift > 63 then
            return nil, at
        end
        value = value | ((byte & 0x7F) << shift)
        shift += 7
        at += 1
    until byte < 0x80
    return value, at
end
local function varint(value)
    local out = ""
    repeat
        local byte = value & 0x7F
        value = value >> 7
        out ..= string.char(value > 0 and (byte | 0x80) or byte)
    until value == 0
    return out
end
print(read_varint("\x96\x01", 1))
print(read_varint(varint(300) .. "x", 1))
"#);
    assert_eq!(output, "150\t3\n300\t3\n");
}

#[test]
fn keeps_binary_strings_through_tostring_and_interpolation() {
    let output = run(
        "local raw = '\\172\\2\\222'\nprint(#tostring(raw), #(\"B:\" .. raw), #$\"B:{raw}\", #string.format('%s', raw))",
    );
    assert_eq!(output, "3\t5\t5\t3\n");
}
