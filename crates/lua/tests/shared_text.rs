use astral_lua::sandbox::Sandbox;
use astral_lua::shared_text::SharedText;

fn sandbox() -> Sandbox {
    Sandbox::new(8 << 20, 40, 5000)
}

#[test]
fn every_state_reads_the_same_text() {
    let content = "a message long enough to skip Lua's short string table: ".repeat(4);
    let shared = SharedText::new(&content);
    let mut sandboxes = [sandbox(), sandbox(), sandbox()];

    for sandbox in &mut sandboxes {
        shared.push(sandbox.lua());
        assert_eq!(sandbox.lua().bytes(-1), Some(content.as_bytes()));
    }
}

#[test]
fn text_counts_against_the_sandbox_until_collected() {
    let mut sandbox = sandbox();
    let before = sandbox.memory();

    sandbox.lua().push_bytes(&vec![b'x'; 1 << 20]);
    assert_eq!(sandbox.lua().raw_len(-1), 1 << 20);
    assert!(sandbox.memory() >= before + (1 << 20));

    sandbox.lua().set_top(0);
    sandbox.lua().collect_garbage();
    assert!(sandbox.memory() < before + (1 << 10));
}
