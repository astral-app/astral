use std::path::Path;
use std::time::Duration;

use astral_core::app::touch_area::{self, Area, Finger, Phase};
use astral_core::lua::host::nodes;
use astral_core::wire::insert::{AstralInsertNode, INSERT_CAPACITY};
use astral_core::wire::patch::AstralPatchTarget;

use super::support::{self, developer_settings, eval, start_host, stop_host, write};

const PLUGIN: &str = "astral.pad";

const MAIN: &str = "
seen = {}
calls = 0
astral.ui.insert('message.content:', fn()
	return { action = 'pad', touch = true, label = 'Pad', width = 100, height = 50 }
end, fn(node, action, touches)
	calls += 1
	if not touches then
		seen[#seen + 1] = $'{action} activated'
	end
	for _, touch in ipairs(touches or {}) do
		assert(touch.time >= 0)
		seen[#seen + 1] = $'{touch.finger} {touch.phase} {touch.x // 1 | 0},{touch.y // 1 | 0}'
	end
end)
";

fn start(work: &Path) {
    let folder = work.join("plugins").join(PLUGIN);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{PLUGIN}'\nname = 'Pad'\nversion = '1.0'\nmin_api_version = '0.36.0'\nmain = 'main.lua'\npermissions = ['ui.insert']\n"
        ),
    );
    write(&folder.join("main.lua"), MAIN);
    start_host(work, developer_settings(work), None);
}

fn identifier() -> String {
    let target = AstralPatchTarget {
        identifier: c"message.content:200000000000000014".as_ptr(),
        kind: c"view".as_ptr(),
        key: "message.content:".len(),
        message_id: 200_000_000_000_000_014,
        author_id: 0,
        channel_id: 0,
        parent: core::ptr::null(),
        node: 0,
        checked: -1,
        label: core::ptr::null(),
    };

    let mut inserted = vec![AstralInsertNode::empty(); INSERT_CAPACITY];
    let mut at_start = 0;

    let count = unsafe {
        nodes::astral_lua_insert_nodes(
            &raw const target,
            inserted.as_mut_ptr(),
            INSERT_CAPACITY,
            &raw mut at_start,
        )
    };

    assert_eq!(count, 1);

    unsafe { core::ffi::CStr::from_ptr(inserted[0].tap.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

fn finger(id: u64, phase: Phase, x: f64, y: f64) -> Finger {
    Finger { id, phase, x, y }
}

fn seen(wanted: &str) {
    let mut found = String::new();

    for _ in 0..300 {
        found = eval(PLUGIN, "return table.concat(seen, '; ')");

        if found == wanted {
            eval(PLUGIN, "seen = {}");
            return;
        }

        std::thread::sleep(Duration::from_millis(10));
    }

    panic!("expected {wanted}, got {found}");
}

#[test]
fn an_inserted_view_follows_the_fingers_that_land_on_it() {
    let work = support::work("touch-areas");
    start(&work);
    assert!(!touch_area::wanted());
    let identifier = identifier();
    assert!(identifier.starts_with(touch_area::PREFIX), "{identifier}");
    assert!(touch_area::wanted());

    let touch = |fingers: &[Finger]| {
        touch_area::touched(1, fingers, |landed| {
            (landed.y >= 20.0).then(|| Area {
                identifier: identifier.clone(),
                x: 10.0,
                y: 20.0,
                width: 100.0,
                height: 50.0,
            })
        })
    };

    assert!(!touch(&[finger(5, Phase::Down, 30.0, 5.0)]), "beside it");
    assert!(
        !touch(&[finger(5, Phase::Move, 30.0, 40.0)]),
        "slid onto it"
    );

    assert!(touch(&[finger(7, Phase::Down, 30.0, 40.0)]));
    seen("1 down 20,20");
    assert!(
        !touch_area::touched(2, &[finger(9, Phase::Down, 1.0, 1.0)], |_| None),
        "another window keeps its touches"
    );
    assert!(touch(&[
        finger(7, Phase::Move, 30.0, 40.0),
        finger(8, Phase::Down, 50.0, 60.0),
    ]));
    assert!(touch(&[
        finger(7, Phase::Move, 35.0, 41.0),
        finger(8, Phase::Move, 50.0, 60.0),
        finger(9, Phase::Down, 300.0, 300.0),
    ]));
    assert!(touch(&[
        finger(7, Phase::Up, 35.0, 41.0),
        finger(9, Phase::Up, 300.0, 300.0),
    ]));
    seen("2 down 40,40; 1 move 25,21; 1 up 25,21");

    touch_area::let_go();
    seen("2 up 40,40");
    assert!(!touch(&[finger(8, Phase::Up, 50.0, 60.0)]));

    assert!(astral_core::app::pressable::press(&identifier));
    seen("pad activated");
    stop_host();
}

#[test]
fn touches_that_come_while_the_addon_is_busy_arrive_in_one_call() {
    let work = support::work("touch-areas-busy");
    start(&work);
    let identifier = identifier();

    let area = Area {
        identifier,
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 50.0,
    };

    let held = astral_core::lua::host::lock();
    let mut area = Some(area);

    for (phase, x) in [
        (Phase::Down, 1.0),
        (Phase::Move, 2.0),
        (Phase::Move, 3.0),
        (Phase::Up, 3.0),
    ] {
        assert!(touch_area::touched(1, &[finger(1, phase, x, 5.0)], |_| {
            area.take()
        }));
    }

    std::thread::sleep(Duration::from_millis(50));
    drop(held);
    seen("1 down 1,5; 1 move 2,5; 1 move 3,5; 1 up 3,5");
    let calls: usize = eval(PLUGIN, "return calls").parse().expect("a number");
    assert!(calls <= 2, "{calls} calls");
    stop_host();
}
