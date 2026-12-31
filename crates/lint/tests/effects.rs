use astral_lint::effects::{
    MESSAGE_TEXT, NETWORK, REDRAW, Reach, SENDING, STORAGE, Use, reach_at, slow_draws,
    waiting_hooks,
};

fn no_modules(_: &str) -> Option<String> {
    None
}

fn at(source: &str, name: &str) -> Reach {
    let offset = source.find(name).expect("the name is in the source");
    reach_at(source, offset, &no_modules).expect("a function")
}

fn effects(uses: &[Use]) -> Vec<&str> {
    uses.iter().map(|found| found.effect.as_str()).collect()
}

fn unknown(reach: &Reach) -> Vec<&str> {
    reach.unknown.iter().map(String::as_str).collect()
}

#[test]
fn follows_calls_through_locals_tables_aliases_and_methods() {
    let source = "local api = astral.discord
local fn post(body)
	api.request({ body = body }, fn() end)
end
local app = { save = fn(value) astral.storage.set('x', value) end }
fn app.send(body)
	post(body)
end
fn app:close()
	self.save(1)
	self:redraw()
end
app.redraw = || -> astral.ui.refresh()
local fn press()
	app.send('hi')
	app:close()
end
";
    let found = at(source, "press");

    assert_eq!(effects(&found.now), [NETWORK, SENDING, STORAGE, REDRAW]);
    assert_eq!(found.later, []);
    assert_eq!(unknown(&found), Vec::<&str>::new());
    let sending = &found.now[1];
    assert_eq!(sending.call, "astral.discord.request");
    assert_eq!(sending.line, 3);
    assert_eq!(sending.through, ["app.send", "post"]);
}

#[test]
fn work_that_starts_later_is_kept_apart() {
    let source = "local fn later(work)
	astral.time.after(5, work)
end
local fn press()
	later(fn() astral.gateway.send({}) end)
	astral.async(fn() astral.storage.get('x') end)
	astral.net.request({ url = 'x' }, fn(response) astral.ui.refresh() end)
end
";
    let found = at(source, "press");

    assert_eq!(effects(&found.now), [NETWORK, STORAGE]);
    assert_eq!(effects(&found.later), [SENDING, REDRAW]);
    assert_eq!(unknown(&found), Vec::<&str>::new());
}

#[test]
fn what_cannot_be_followed_is_unknown_and_not_safe() {
    let source = "local handlers = {}
local fn run(name, extra)
	handlers[name](extra)
end
local fn each(visit)
	visit(1)
end
local fn known()
	each(fn() astral.secrets.get('x') end)
end
local fn passed(callback)
	each(callback)
end
local fn stored()
	astral.state.handler()
	missing()
end
local fn plain(text)
	return text:upper() .. string.rep('x', 2)
end
";

    assert_eq!(unknown(&at(source, "run")), ["handlers[name]"]);
    assert_eq!(unknown(&at(source, "each")), ["visit"]);
    assert_eq!(unknown(&at(source, "known")), Vec::<&str>::new());
    assert_eq!(effects(&at(source, "known").now), [STORAGE]);
    assert_eq!(unknown(&at(source, "passed")), ["callback"]);
    assert_eq!(
        unknown(&at(source, "stored")),
        ["astral.state.handler", "missing"]
    );
    assert_eq!(at(source, "plain"), Reach::default());
}

#[test]
fn a_replaced_function_counts_with_every_value_it_can_have() {
    let source = "local send = astral.messages.send_local
local pick = astral.platform == 'ios' and send or fn() astral.storage.get('x') end
if astral.platform == 'ios' then
	pick = fn() astral.haptics.pattern({}) end
end
local fn press()
	pick()
end
";

    assert_eq!(
        effects(&at(source, "press").now),
        [MESSAGE_TEXT, REDRAW, STORAGE, "`ui.haptics`"]
    );
}

#[test]
fn modules_are_followed_and_missing_ones_are_unknown() {
    let source = "local hosts = require('lib.hosts')
local other = require('lib.other')
local fn press()
	hosts.upload('x')
	other.run()
end
";

    let modules = |name: &str| {
        (name == "lib.hosts").then(|| {
            "local M = {}\nfn M.upload(url)\n\treturn astral.net.request({ url = url }, fn() end)\nend\nreturn M\n".to_owned()
        })
    };

    let offset = source.find("press").expect("press");
    let found = reach_at(source, offset, &modules).expect("a function");

    assert_eq!(effects(&found.now), [NETWORK]);
    assert_eq!(found.now[0].module.as_deref(), Some("lib.hosts"));
    assert_eq!(found.now[0].line, 3);
    assert_eq!(unknown(&found), ["other.run"]);

    let used = source.rfind("upload").expect("upload");
    let same = reach_at(source, used, &modules).expect("a function");
    assert_eq!(effects(&same.now), [NETWORK]);
}

#[test]
fn only_names_of_functions_have_a_reach() {
    let source = "local count = 1\nlocal fn press() end\n";

    assert!(reach_at(source, source.find("count").unwrap(), &no_modules).is_none());
    assert!(reach_at(source, source.find("fn press").unwrap(), &no_modules).is_some());
}

#[test]
fn a_slow_call_below_a_draw_callback_is_found_through_helpers() {
    let source = "local fn load(id)
	return astral.storage.get(id)
end
local fn name_of(node)
	return load(node.author_id)
end
astral.ui.insert({ id = 'x' }, fn(node)
	return { text = name_of(node) }
end, fn(node)
	astral.storage.set('pressed', node.id)
end)
";
    let found = slow_draws(source, &no_modules);

    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].line, found[0].call.as_str()),
        (2, "astral.storage.get")
    );
    assert_eq!(found[0].through, ["name_of", "load"]);
}

#[test]
fn marks_the_hooks_that_keep_a_message_waiting() {
    let source = "local fn ask(done) astral.ui.confirm({}, done) end
local fn accepted() return astral.await(ask) end
local fn hold_send(message) return accepted() and message end
astral.messages.hook({ send = hold_send, receive = fn() accepted() end })
astral.net.intercept({ path = 'a', request = fn() pcall(accepted) end })
astral.net.intercept({ path = 'b', request = fn() astral.async(accepted) end })
astral.net.intercept({ path = 'c', request = fn() return astral.net.HOLD end })
";
    let lines: Vec<usize> = waiting_hooks(source, &no_modules)
        .iter()
        .map(|span| source[..span.start].matches('\n').count() + 1)
        .collect();

    assert_eq!(lines, [3, 5]);
}
