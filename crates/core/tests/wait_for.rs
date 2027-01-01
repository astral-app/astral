use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use astral_core::lua::host::nodes;
use astral_core::wire::out::AstralWireBuffer;
use astral_core::wire::patch::astral_wire_set_node_patcher;
use astral_core::wire::properties;
use astral_core::wire::rewrite::{astral_settings_rewrite, astral_wire_buffer_free};

use super::support::batch::Batch;
use super::support::{self, developer_settings, eval, start_host, stop_host, write};

const PLUGIN: &str = "astral.patient";
const POLL: Duration = Duration::from_millis(10);
const ATTEMPTS: usize = 300;
const REMOVE: u8 = 4;
const FIRST: i32 = 7100;
const SECOND: i32 = 7101;

static ONE_HOST: Mutex<()> = Mutex::new(());

const MAIN: &str = "
found = nil
fn look(wanted, within)
	found = nil
	return astral.task.scope(fn()
		found = astral.ui.wait_for(wanted, { within = within }) or 'nothing'
	end)
end
fn shown() return type(found) == 'table' and found.identifier or tostring(found) end
";

fn start(name: &str) -> MutexGuard<'static, ()> {
    let turn = ONE_HOST.lock().unwrap_or_else(PoisonError::into_inner);
    let root = support::work(name);
    let folder = root.join("plugins").join(PLUGIN);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{PLUGIN}'\nname = 'Patient'\nversion = '1.0'\nmin_api_version = '0.37.0'\nmain = 'main.lua'\npermissions = ['ui.patch', 'ui.insert']\n"
        ),
    );
    write(&folder.join("main.lua"), MAIN);
    start_host(&root, developer_settings(&root), None);
    astral_wire_set_node_patcher(Some(nodes::astral_lua_patch_node));

    turn
}

fn draw(batch: &Batch) {
    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    unsafe {
        astral_settings_rewrite(batch.0.as_ptr(), batch.0.len(), &raw mut buffer);
        astral_wire_buffer_free(&raw mut buffer);
    }
}

fn show(node: i32, identifier: &str) {
    let mut batch = Batch::default();
    batch.byte(1);
    batch.create(node, "view", 1);
    batch.string(properties::current().accessibility_id, identifier);
    draw(&batch);
}

fn remove(node: i32) {
    let mut batch = Batch::default();
    batch.byte(1);
    batch.byte(REMOVE);
    batch.int(1);
    batch.int(node);
    draw(&batch);
}

fn eventually(wanted: &str) {
    for _ in 0..ATTEMPTS {
        if eval(PLUGIN, "return shown()") == wanted {
            return;
        }

        std::thread::sleep(POLL);
    }

    panic!("{wanted} was not found: {}", eval(PLUGIN, "return shown()"));
}

fn draws_within_ten_seconds() {
    let (drawn, seen) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        show(FIRST, "patient.first");
        let _ = drawn.send(());
    });

    assert!(seen.recv_timeout(Duration::from_secs(10)).is_ok());
}

#[test]
fn an_element_is_found_at_once_later_or_not_at_all() {
    let _turn = start("wait-for-element");
    show(FIRST, "patient.first");
    eval(PLUGIN, "look('patient.first', 5000)");
    assert_eq!(eval(PLUGIN, "return shown()"), "patient.first");

    eval(PLUGIN, "look({ id = 'patient.second' }, 5000)");
    assert_eq!(eval(PLUGIN, "return shown()"), "nil");
    show(SECOND, "patient.second");
    eventually("patient.second");

    remove(SECOND);
    eval(PLUGIN, "look('patient.second', 40)");
    eventually("nothing");
    remove(FIRST);
    stop_host();
}

#[test]
fn a_condition_is_asked_until_it_holds() {
    let _turn = start("wait-for-condition");
    eval(PLUGIN, "look(|| -> ready, 5000)");
    assert_eq!(eval(PLUGIN, "return shown()"), "nil");
    eval(PLUGIN, "ready = 'open'");
    eventually("open");
    eval(PLUGIN, "look(|| -> false, 0)");
    eventually("nothing");
    stop_host();
}

#[test]
fn waits_are_counted_and_stop_with_their_task() {
    let _turn = start("wait-for-limit");
    let one_more = "return tostring(select(2, pcall(look, 'patient.never', 60000)))";
    eval(
        PLUGIN,
        "open = {} for index = 1, 8 do open[index] = look('patient.never', 60000) end",
    );
    assert!(eval(PLUGIN, one_more).contains("at most 8 waits"));
    eval(PLUGIN, "open[1]:cancel()");
    assert!(!eval(PLUGIN, one_more).contains("at most 8 waits"));
    assert!(
        eval(
            PLUGIN,
            "return tostring(select(2, pcall(astral.ui.wait_for, 'patient.never')))"
        )
        .contains("inside astral.async")
    );
    stop_host();
}

#[test]
fn a_wait_that_starts_while_its_element_is_drawn_does_not_stop_the_drawing() {
    let _turn = start("wait-while-drawn");
    eval(
        PLUGIN,
        "astral.ui.patch('patient.first', fn()
			if not begun then
				begun = true
				look('patient.first', 5000)
			end
		end)",
    );

    draws_within_ten_seconds();

    eventually("patient.first");
    remove(FIRST);
    stop_host();
}

#[test]
fn an_addon_may_register_more_while_its_element_is_drawn() {
    let _turn = start("register-while-drawn");
    eval(
        PLUGIN,
        "astral.ui.patch('patient.first', fn()
			if not begun then
				begun = true
				astral.ui.patch('patient.second', fn() found = 'patched' end)
				astral.ui.insert('patient.second', || -> { type = 'text', text = 'more' })
			end
		end)
		astral.ui.insert('patient.first', fn()
			if not inserted then
				inserted = true
				astral.ui.patch('patient.third', || -> nil)
				astral.ui.insert('patient.third', || -> { type = 'text', text = 'more' })
			end
			return { type = 'text', text = 'one' }
		end)",
    );
    draws_within_ten_seconds();

    show(SECOND, "patient.second");
    assert_eq!(eval(PLUGIN, "return shown()"), "patched");
    remove(FIRST);
    remove(SECOND);
    stop_host();
}
