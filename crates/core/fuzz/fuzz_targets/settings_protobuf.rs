#![no_main]

use libfuzzer_sys::fuzz_target;

const MAX_PATH: usize = 4;

fuzz_target!(|data: &[u8]| {
    let Some((&length, rest)) = data.split_first() else {
        return;
    };
    let length = usize::from(length) % MAX_PATH + 1;
    let Some((path, proto)) = rest.split_at_checked(length) else {
        return;
    };
    let path: Vec<u32> = path.iter().map(|&number| u32::from(number)).collect();

    let _ = astral_discord::protobuf::varint_at_path(proto, &path);
    let _ = astral_discord::protobuf::set_bool_path_bytes(proto, &path);
    let _ = astral_discord::protobuf::set_varint_path_created(proto, &path, u64::MAX);
});
