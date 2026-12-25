use astral_core::network::gateway_zstd::GatewayTranscoder;
use zstd::stream::raw::{CParameter, Encoder, InBuffer, Operation, OutBuffer};

const HELLO: &str = r#"{"op":10,"d":{"heartbeat_interval":41250}}"#;
const FIRST: &str = r#"{"op":0,"t":"MESSAGE_CREATE","d":{"content":"hello"}}"#;
const SECOND: &str = r#"{"op":0,"t":"MESSAGE_CREATE","d":{"content":"hello again"}}"#;
const LOCAL: &str = r#"{"op":0,"t":"ASTRAL","d":{}}"#;

struct Server(Encoder<'static>);

impl Server {
    fn new() -> Server {
        Server(Encoder::new(3).expect("server"))
    }

    fn with_window(log: u32) -> Server {
        let mut server = Server::new();
        server
            .0
            .set_parameter(CParameter::WindowLog(log))
            .expect("a window");
        server
    }

    fn pack(&mut self, text: &str, end: bool) -> Vec<u8> {
        let mut packed = vec![0; text.len() * 2 + 1024];
        let mut input = InBuffer::around(text.as_bytes());
        let mut output = OutBuffer::around(&mut packed[..]);

        while input.pos() < text.len() {
            self.0.run(&mut input, &mut output).expect("pack");
        }

        let left = if end {
            self.0.finish(&mut output, true)
        } else {
            self.0.flush(&mut output)
        };

        assert_eq!(left.expect("flush"), 0);
        let length = output.pos();
        packed.truncate(length);
        packed
    }

    fn send(&mut self, text: &str) -> Vec<u8> {
        self.pack(text, false)
    }
}

struct Phone {
    astral: GatewayTranscoder,
    discord: GatewayTranscoder,
}

impl Phone {
    fn new() -> Phone {
        Phone {
            astral: GatewayTranscoder::new().expect("astral"),
            discord: GatewayTranscoder::new().expect("discord"),
        }
    }

    fn receives(&mut self, frame: &[u8]) -> (String, bool) {
        let text = self.astral.decode(frame).expect("astral reads it");

        if self.astral.passes(frame) {
            return (self.discord.decode(frame).expect("discord reads it"), true);
        }

        (self.gets(&text), false)
    }

    fn gets(&mut self, text: &str) -> String {
        let written = self.astral.write(text);

        self.discord.decode(&written).expect("discord reads it")
    }
}

#[test]
fn unchanged_messages_reach_discord_in_the_servers_own_bytes() {
    let mut server = Server::new();
    let mut phone = Phone::new();

    for text in [HELLO, FIRST, SECOND] {
        assert_eq!(phone.receives(&server.send(text)), (text.to_owned(), true));
    }
}

#[test]
fn messages_stay_readable_after_a_changed_one() {
    let mut server = Server::new();
    let mut phone = Phone::new();
    phone.receives(&server.send(HELLO));

    let frame = server.send(FIRST);
    phone.astral.decode(&frame).expect("astral reads it");
    assert_eq!(phone.gets("changed"), "changed");

    assert_eq!(
        phone.receives(&server.send(SECOND)),
        (SECOND.to_owned(), false)
    );
    assert_eq!(phone.gets(LOCAL), LOCAL);
}

#[test]
fn a_local_event_may_come_before_the_first_message() {
    let mut server = Server::new();
    let mut phone = Phone::new();
    assert_eq!(phone.gets(LOCAL), LOCAL);
    assert_eq!(
        phone.receives(&server.send(HELLO)),
        (HELLO.to_owned(), false)
    );
}

#[test]
fn large_changes_fit_the_streams_small_window() {
    let large = "x".repeat(300_000);
    let mut server = Server::with_window(12);
    let mut phone = Phone::new();
    assert!(phone.receives(&server.send(&large)).1);
    assert_eq!(phone.gets(&large), large);
    assert_eq!(phone.receives(&server.send(&large)), (large, false));
}

#[test]
fn a_stream_that_ends_goes_on_with_a_new_one() {
    let mut phone = Phone::new();
    let ended = Server::new().pack(FIRST, true);
    assert_eq!(phone.receives(&ended), (FIRST.to_owned(), true));
    let next = Server::new().send(SECOND);
    assert_eq!(phone.receives(&next), (SECOND.to_owned(), true));

    let mut phone = Phone::new();
    phone.receives(&ended);
    assert_eq!(phone.gets(LOCAL), LOCAL);
}
