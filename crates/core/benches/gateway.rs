use astral_core::network::gateway_zstd::GatewayTranscoder;

const FRAMES: usize = 200;
const MEMBERS_PER_CHUNK: usize = 400;
const LEVELS: [i32; 5] = [-5, -3, -1, 1, 3];

fn main() {
    divan::main();
}

fn message(index: usize) -> String {
    format!(
        r#"{{"t":"MESSAGE_CREATE","s":{index},"op":0,"d":{{"type":0,"tts":false,"timestamp":"2026-12-07T10:{:02}:00.000000+00:00","pinned":false,"nonce":"{}","mentions":[],"mention_roles":[],"mention_everyone":false,"member":{{"roles":["1093847562839","1093847562840"],"premium_since":null,"pending":false,"nick":"member {index}","mute":false,"joined_at":"2023-04-01T12:00:00.000000+00:00","flags":0,"deaf":false,"avatar":null}},"id":"13127{index:08}","flags":0,"embeds":[],"edited_timestamp":null,"content":"message number {index} with some ordinary chat text in it","components":[],"channel_id":"709062739581992971","author":{{"username":"user{}","public_flags":0,"id":"2636899202105{:05}","global_name":"User {}","discriminator":"0","avatar":"a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6","avatar_decoration_data":null}},"attachments":[],"guild_id":"709062739581992968"}}}}"#,
        index % 60,
        index * 7919,
        index % 37,
        index % 37,
        index % 37
    )
}

fn member_chunk(index: usize) -> String {
    let members: Vec<String> = (0..MEMBERS_PER_CHUNK)
        .map(|member| {
            format!(
                r#"{{"user":{{"username":"member{member}","id":"5{index:03}{member:06}","global_name":null,"avatar":null,"discriminator":"0"}},"roles":[],"joined_at":"2024-01-01T00:00:00.000000+00:00","deaf":false,"mute":false,"flags":0}}"#
            )
        })
        .collect();

    format!(
        r#"{{"t":"GUILD_MEMBERS_CHUNK","s":{index},"op":0,"d":{{"guild_id":"709062739581992968","chunk_index":{index},"chunk_count":4,"members":[{}]}}}}"#,
        members.join(",")
    )
}

fn stream(frames: &[String]) -> Vec<Vec<u8>> {
    let mut server = GatewayTranscoder::new().expect("server");

    frames
        .iter()
        .map(|frame| server.encode(frame.as_bytes()).expect("encode"))
        .collect()
}

fn transcode_all(level: i32, frames: &[Vec<u8>]) -> usize {
    let mut proxy = GatewayTranscoder::with_level(level).expect("proxy");

    frames
        .iter()
        .map(|frame| {
            proxy
                .transcode(frame, |text| text)
                .expect("transcode")
                .len()
        })
        .sum()
}

#[divan::bench(args = LEVELS)]
fn messages(bencher: divan::Bencher, level: i32) {
    let frames = stream(&(0..FRAMES).map(message).collect::<Vec<_>>());
    bencher.bench(|| transcode_all(level, divan::black_box(&frames)));
}

#[divan::bench(args = LEVELS)]
fn member_chunks(bencher: divan::Bencher, level: i32) {
    let frames = stream(&(0..4).map(member_chunk).collect::<Vec<_>>());
    bencher.bench(|| transcode_all(level, divan::black_box(&frames)));
}

#[divan::bench]
fn unwanted_member_chunk(bencher: divan::Bencher) {
    let frame = member_chunk(0);
    bencher.bench(|| {
        astral_core::lua::host::events::process_gateway_message(divan::black_box(frame.as_bytes()))
    });
}

#[divan::bench]
fn parsed_member_chunk(bencher: divan::Bencher) {
    let frame = member_chunk(0);
    bencher.bench(|| {
        serde_json::from_slice::<serde_json::Value>(divan::black_box(frame.as_bytes()))
            .map(|value| value.is_object())
    });
}

#[divan::bench]
fn unhooked_messages(bencher: divan::Bencher) {
    let frames: Vec<String> = (0..FRAMES).map(message).collect();
    bencher.bench(|| {
        divan::black_box(&frames)
            .iter()
            .filter(|frame| {
                astral_core::lua::host::events::process_gateway_message(frame.as_bytes()).is_some()
            })
            .count()
    });
}
