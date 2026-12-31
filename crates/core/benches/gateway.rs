use astral_core::network::gateway_zstd::GatewayTranscoder;
use zstd::stream::raw::{Encoder, InBuffer, Operation, OutBuffer};

const FRAMES: usize = 200;
const MEMBERS_PER_CHUNK: usize = 400;
const SERVER_LEVEL: i32 = 3;
const REPACK_LEVEL: i32 = -5;
const WAYS: [Way; 3] = [Way::Pass, Way::Write, Way::Repack];

/// How a message reaches Discord: in the server's bytes, in plain blocks, or packed again as astral used to.
#[derive(Clone, Copy, Debug)]
enum Way {
    Pass,
    Write,
    Repack,
}

#[global_allocator]
static ALLOCATIONS: divan::AllocProfiler = divan::AllocProfiler::system();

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

fn pack(encoder: &mut Encoder<'static>, text: &str) -> Vec<u8> {
    let mut packed = vec![0; zstd::zstd_safe::compress_bound(text.len()) + 64];
    let mut input = InBuffer::around(text.as_bytes());
    let mut output = OutBuffer::around(&mut packed[..]);

    while input.pos() < text.len() {
        encoder.run(&mut input, &mut output).expect("pack");
    }

    assert_eq!(encoder.flush(&mut output).expect("flush"), 0);
    let length = output.pos();
    packed.truncate(length);
    packed
}

fn stream(frames: &[String]) -> Vec<Vec<u8>> {
    let mut server = Encoder::new(SERVER_LEVEL).expect("server");

    frames
        .iter()
        .map(|frame| pack(&mut server, frame))
        .collect()
}

fn hand_on_all(way: Way, frames: &[Vec<u8>]) -> usize {
    let mut proxy = GatewayTranscoder::new().expect("proxy");
    let mut packer = Encoder::new(REPACK_LEVEL).expect("packer");

    frames
        .iter()
        .map(|frame| {
            let text = proxy.decode(frame).expect("decode");

            match way {
                Way::Pass => {
                    assert!(proxy.passes(frame));
                    frame.len()
                }
                Way::Write => proxy.write(&text).len(),
                Way::Repack => pack(&mut packer, &text).len(),
            }
        })
        .sum()
}

#[divan::bench(args = WAYS)]
fn messages(bencher: divan::Bencher, way: Way) {
    let frames = stream(&(0..FRAMES).map(message).collect::<Vec<_>>());
    bencher.bench(|| hand_on_all(way, divan::black_box(&frames)));
}

#[divan::bench(args = WAYS)]
fn member_chunks(bencher: divan::Bencher, way: Way) {
    let frames = stream(&(0..4).map(member_chunk).collect::<Vec<_>>());
    bencher.bench(|| hand_on_all(way, divan::black_box(&frames)));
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

const MEBIBYTE: usize = 1 << 20;
const READY_MEBIBYTES: [usize; 3] = [1, 4, 8];

fn first_message(mebibytes: usize) -> String {
    let settings = "CgIYAQoCGAEKAhgB".repeat(750);
    let channel = r#"{"id":"709062739581992971","type":0,"name":"general","nsfw":false,"topic":"where everyone talks","position":3,"parent_id":"709062739581992969","permission_overwrites":[{"id":"709062739581992968","type":0,"allow":"0","deny":"1024"}]}"#;
    let server = format!(
        r#"{{"id":"709062739581992968","properties":{{"name":"A server","icon":null}},"channels":[{}]}}"#,
        vec![channel; 50].join(",")
    );
    let head = format!(
        r#"{{"t":"READY","s":1,"op":0,"d":{{"v":9,"user":{{"id":"123456789012345678","username":"someone"}},"user_settings_proto":"{settings}","connected_accounts":[],"guilds":["#
    );
    let servers = (mebibytes * MEBIBYTE - head.len() - 3) / (server.len() + 1);

    format!("{head}{}]}}}}", vec![server; servers].join(","))
}

#[divan::bench(args = READY_MEBIBYTES)]
fn unread_first_message(bencher: divan::Bencher, mebibytes: usize) {
    let frame = first_message(mebibytes);
    bencher.bench(|| {
        astral_core::lua::host::events::process_gateway_message(divan::black_box(frame.as_bytes()))
    });
}

#[divan::bench(args = READY_MEBIBYTES)]
fn overridden_first_message(bencher: divan::Bencher, mebibytes: usize) {
    use astral_core::discord::settings_override;

    let frame = first_message(mebibytes);
    settings_override::set("astral.bench", vec![6, 11, 1], 1).expect("override");
    bencher.bench(|| {
        astral_core::lua::host::events::process_gateway_message(divan::black_box(frame.as_bytes()))
            .expect("a changed setting")
    });
    settings_override::clear_plugin("astral.bench");
}

#[divan::bench(args = READY_MEBIBYTES)]
fn parsed_first_message(bencher: divan::Bencher, mebibytes: usize) {
    let frame = first_message(mebibytes);
    bencher.bench(|| {
        serde_json::from_slice::<serde_json::Value>(divan::black_box(frame.as_bytes()))
            .map(|value| value.is_object())
    });
}

#[divan::bench(args = READY_MEBIBYTES)]
fn rewritten_first_message(bencher: divan::Bencher, mebibytes: usize) {
    let frame = first_message(mebibytes);
    bencher.bench(|| {
        serde_json::from_slice::<serde_json::Value>(divan::black_box(frame.as_bytes()))
            .map(|value| value.to_string())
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
