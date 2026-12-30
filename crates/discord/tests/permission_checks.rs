use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use astral_base::sqlite_api::{self as sqlite, Database};
use astral_discord::cache;
use serde_json::{Value, json};

const GUILD: &str = "100000000000000001";
const OWNER: &str = "200000000000000001";
const USER: &str = "200000000000000002";
const FIRST_ROLE: u64 = 300_000_000_000_000_000;
const FIRST_EMOJI: u64 = 600_000_000_000_000_000;
const ROLES: u64 = 250;
const EMOJI: u64 = 500;
const MANAGE_MESSAGES: u64 = 1 << 13;
const VIEW_CHANNEL: u64 = 1 << 10;

struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn allocations<T>(work: impl FnOnce() -> T) -> (T, usize) {
    let before = ALLOCATIONS.get();
    let result = work();

    (result, ALLOCATIONS.get() - before)
}

fn padded(id: &str) -> String {
    format!("{id:0>20}")
}

fn insert(database: &Database, table: &str, key: &str, value: &Value) {
    let text = value.to_string();
    let mut statement = database.prepare(
        &format!("INSERT INTO {table} (k, v) VALUES (?, ?)"),
        &[key.as_bytes(), text.as_bytes()],
    );
    assert_eq!(statement.step(), sqlite::DONE);
}

fn large_server() -> Value {
    let everyone =
        json!({ "id": GUILD, "name": "@everyone", "permissions": VIEW_CHANNEL.to_string() });
    let roles = (0..ROLES).map(|index| {
        json!({
            "id": (FIRST_ROLE + index).to_string(),
            "name": format!("Role {index}"),
            "permissions": MANAGE_MESSAGES.to_string(),
            "position": index + 1,
        })
    });
    let emojis: Vec<Value> = (0..EMOJI)
        .map(|index| json!({ "id": (FIRST_EMOJI + index).to_string(), "name": format!("emoji_{index}") }))
        .collect();

    json!({
        "properties": { "name": "Large", "owner_id": OWNER },
        "roles": std::iter::once(everyone).chain(roles).collect::<Vec<_>>(),
        "emojis": emojis,
    })
}

fn build_store() {
    let directory = std::env::temp_dir().join(format!("astral-permissions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let account = directory.join("store").join(OWNER);
    std::fs::create_dir_all(&account).expect("account");
    let database = Database::open(
        &account.join("cache.sqlite").to_string_lossy(),
        sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE,
    )
    .expect("store");

    for table in ["guilds", "members", "guild_emojis", "guild_stickers"] {
        assert!(database.execute(&format!(
            "CREATE TABLE {table} (k TEXT PRIMARY KEY, v BLOB)"
        )));
    }

    insert(&database, "guilds", &padded(GUILD), &large_server());
    insert(
        &database,
        "members",
        &format!("{}:{}", padded(GUILD), padded(USER)),
        &json!({ "roles": [FIRST_ROLE.to_string()] }),
    );
    cache::set_data_directory(&directory.to_string_lossy());
    cache::set_current_user(OWNER);
}

#[test]
fn a_permission_check_does_not_copy_the_server() {
    build_store();
    let expected = Some(VIEW_CHANNEL | MANAGE_MESSAGES);
    assert_eq!(cache::permissions(GUILD, USER, None), expected);

    let server = cache::guild(GUILD).expect("server");
    let (_, whole_copy) = allocations(|| Value::clone(&server));
    let (granted, needed) = allocations(|| cache::permissions(GUILD, USER, None));

    println!("a copy of the server takes {whole_copy} allocations, a check {needed}");
    assert_eq!(granted, expected);
    assert!(whole_copy > 5000, "{whole_copy}");
    assert!(needed <= 8, "{needed}");

    let (again, shared) = allocations(|| cache::guild(GUILD));
    assert!(std::sync::Arc::ptr_eq(&server, &again.expect("server")));
    assert!(shared <= 2, "{shared}");
}
