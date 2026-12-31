local registered = {}
local lazy_payloads = { payload = { id = "1", name = "server", members = 3 } }
local lazy_reads = 0
local preview_send
astral = {
	hooks_every_send = || -> true,
	fail_held = fn() end,
	refusal_text = || -> "unsent",
	read_synced_settings = |_, packed| -> packed != "broken" and { pinned = packed } or nil,
	change_synced_settings = fn(group, packed, settings)
		if settings.pinned == packed then
			return nil
		end
		return { settings = $"{group}:{settings.pinned}", required_data_version = 4 }
	end,
	preview_send = fn(callback)
		preview_send = callback
	end,
	mark_task = fn() end,
	needs_discord_api = fn() end,
	enter_task = fn() end,
	leave_task = fn() end,
	lazy_field = fn(raw, key)
		lazy_reads += 1
		return lazy_payloads[raw][key]
	end,
	lazy_all = |raw| -> lazy_payloads[raw],
	register_lazy = fn(new, materialize, meta, response_meta)
		registered.lazy = { new = new, materialize = materialize, meta = meta }
		registered.response_meta = response_meta
	end,
	settings = {
		switch = |_, _, default| -> default,
		choice = |_, _, _, default| -> default,
		set = fn(key, value)
			registered.stored = { key, value }
		end,
	},
	ui = {
		text_width = |text, size| -> #text * size / 2,
		message_background = fn(decorator)
			registered.message_background = decorator
		end,
		decorate = fn(target, decorator)
			registered[target] = decorator
		end,
		relabel = fn(target, relabeler)
			registered[target] = relabeler
		end,
	},
	discord = {
		permission = { KICK_MEMBERS = 2, BAN_MEMBERS = 4, ADMINISTRATOR = 8 },
		message = |channel, message| -> { id = message, channel_id = channel, author = { bot = true } },
	},
}
rawset(astral, "cache", nil)
local route_hook, subscribed
astral.net = {
	intercept = fn(options)
		route_hook = options
		return 7
	end,
}
astral.events = {
	on = fn(event, callback, types)
		subscribed = { event = event, callback = callback, types = types }
		return 9
	end,
}
astral.closest = || -> ""
dofile(arg[1])
local net_pages, net_intercept, events_gateway, events_on = astral.net.pages, astral.net.intercept, astral.events.gateway, astral.events.on

local Color, Pill, Permission = astral.Color, astral.Pill, astral.Permission

assert(Permission.ADMINISTRATOR == 8)
assert(astral.discord.permission == nil)
assert(not pcall(|| -> Permission.MISSING))
assert(not pcall(fn()
	Permission.ADMINISTRATOR = 1
end))
assert(astral.permissions.any(4, Permission.KICK_MEMBERS, Permission.BAN_MEMBERS))
assert(not astral.permissions.all(4, Permission.KICK_MEMBERS, Permission.BAN_MEMBERS))
assert(astral.permissions.all(6, Permission.KICK_MEMBERS, Permission.BAN_MEMBERS))
assert(not astral.permissions.any(nil, Permission.ADMINISTRATOR))

assert(Color.hex("#5865F2").value == 0xFF5865F2)
assert(Color.hex("fff").value == 0xFFFFFFFF)
assert(Color.hex("#805865F2").value == 0x805865F2)
assert(not pcall(Color.hex, "nope"))
assert(Color.rgb(88, 101, 242) == Color.Blurple)
assert(Color.from(0x2D7FD0):opaque().value == 0xFF2D7FD0)
assert(Color.contrasting({ Color.White }) == Color.Black)
assert(Color.contrasting({ Color.Black }) == Color.White)
assert(tostring(Color.Blurple) == "Color(#FF5865F2)")

local single = Pill("Mod"):color("#4E7FFF"):build()
assert(single.text == "Mod" and single.color == 0xFF4E7FFF and single.shape == "pill" and single.colors == nil)
assert(single.text_color == 0xFF000000 or single.text_color == 0xFFFFFFFF)
local gradient = Pill("Holo", { colors = { 0xFFA9C9FF, 0xFFFFBBEC } }):shaped(astral.Shape.Op):build()
assert(gradient.shape == "op" and #gradient.colors == 2)
assert(Pill("Plain"):build().color == Color.Blurple.value)

local changed
astral.settings.on_change("enabled", fn(value)
	changed = value
end)
local section = astral.settings.section("General")
assert(section:switch("enabled", "Enabled", true) == true)
assert(astral.settings.values.enabled == true)
astral.on_setting("enabled", false)
assert(astral.settings.values.enabled == false and changed == false)
astral.settings.set("enabled", true)
assert(registered.stored[1] == "enabled" and registered.stored[2] == true)
assert(astral.settings.values.enabled == true and changed == true)

astral.ui.decorate(astral.Target.MessageAuthor, |node| -> { Pill(node:is_bot() and "Bot" or "User"), { text = "Raw", color = 0xFF000000 } })
local pills = registered["message.author"]({ channel_id = "c", message_id = "m", user_id = "u" })
assert(#pills == 2 and pills[1].text == "Bot" and pills[2].text_color == 0xFFFFFFFF)

astral.ui.message_background(fn(node)
	assert(node.message_id == "m" and node.author_id == "u" and node.channel_id == "c")
	return { color = "#805865F2", radius = 12 }
end)
local background = registered.message_background({ message_id = "m", author_id = "u", channel_id = "c" })
assert(background.color == 0x805865F2 and background.radius == 12)

local Animal = astral.class("Animal")
fn Animal:init(name)
	self.name = name
end
fn Animal:describe()
	return self.name
end
local Dog = astral.class("Dog", Animal)
local dog = Dog("Rex")
assert(Dog.is(dog) and Animal.is(dog) and tostring(dog) == "Dog(Rex)")

assert(type(astral.state) == "table" and next(astral.state) == nil)

local recent = astral.cache.lru(2)
recent:set("a", 1)
recent:set("b", 2)
assert(recent:get("a") == 1)
recent:set("c", 3)
assert(recent:size() == 2 and recent:has("a") and recent:has("c") and not recent:has("b"))
recent:set("a", nil)
assert(recent:size() == 1 and recent:peek("c") == 3)
recent:clear()
assert(recent:size() == 0 and recent:get("c") == nil)
assert(not pcall(astral.cache.lru, 0))

local later = {}
local clock = 0
astral.log = fn() end
astral.time = {
	now_ms = || -> clock,
	after = fn(delay, callback)
		later[#later + 1] = { delay = delay, run = callback }
	end,
}
local fn run_later()
	return table.remove(later, 1).run()
end
local loads, drawn = {}, {}
local names = astral.cache.lookup({
	batch = 2,
	keep_ms = 1000,
	load = fn(keys, done)
		loads[#loads + 1] = { keys = keys, done = done }
	end,
	ready = fn(keys, rows)
		drawn = { keys = keys, rows = rows }
	end,
})
assert(names:peek("a") == nil and #later == 0)
assert(names:get("a", "row 1") == nil and names:get("a", "row 2") == nil and names:get("b", "row 3") == nil)
assert(names:get("c") == nil and #later == 1 and later[1].delay == 50)
run_later()
assert(#loads == 1 and #loads[1].keys == 2 and loads[1].keys[1] == "a")
loads[1].done({ a = "Ann" })
loads[1].done(nil)
assert(names:get("a") == "Ann" and names:get("b") == false)
table.sort(drawn.rows)
assert(#drawn.keys == 1 and #drawn.rows == 2 and drawn.rows[2] == "row 2")
assert(#loads == 2 and loads[2].keys[1] == "c")
local waited = {}
assert(names:wait("a", fn() end) == false)
assert(names:wait("c", |value| -> table.insert(waited, tostring(value)), 1500))
loads[2].done(nil, { headers = { ["retry-after"] = "2" } })
assert(#waited == 1 and waited[1] == "nil" and names:peek("c") == nil)
assert(later[1].delay == 1500 and later[2].delay == 2000)
run_later()
assert(#waited == 1 and names:wait("c", fn() end) == false and names:get("c") == nil)
assert(#loads == 2)
run_later()
assert(#loads == 3)
loads[3].done(nil, { status = 500 })
assert(later[1].delay == 60000)
run_later()
loads[4].done({ c = "Cid" })
assert(names:get("c") == "Cid" and #later == 0)
clock = 1001
assert(names:get("a") == "Ann" and #later == 1)
run_later()
loads[5].done({ a = "Anna" })
assert(names:get("a") == "Anna")
local tries = 0
local refused = astral.cache.lookup({
	load = fn()
		tries += 1
		error("refused")
	end,
})
later = {}
refused:get("x")
while #later > 0 do
	run_later()
end
assert(tries == 5 and refused:peek("x") == nil)
refused:get("x")
assert(tries == 6)
assert(not pcall(astral.cache.lookup, {}))
later = {}

local asked, fetched, refreshed = {}, {}, 0
local kept = { discord = { raw_message = astral.discord.raw_message, stored = astral.discord.stored, request = astral.discord.request }, refresh = astral.ui.refresh }
astral.discord.raw_message = |channel, message| -> message == "11" and { id = "11", channel_id = channel } or nil
astral.discord.stored = |_, key| -> key == "21" and { id = "21" } or nil
astral.discord.request = fn(options, callback)
	asked[#asked + 1] = { path = options.path, answer = callback }
end
astral.ui.refresh = fn()
	refreshed += 1
end
local fn hear(record, problem)
	fetched[#fetched + 1] = record?.id or problem
end
local fn idle()
	while #later > 0 do
		run_later()
	end
end
assert(astral.discord.fetch("message", { channel_id = "1", message_id = "11" }, hear).id == "11")
assert(astral.discord.fetch("user", "21").id == "21" and fetched[1] == "11" and #asked == 0)
for _ = 1, 3 do
	assert(astral.discord.fetch("message", { channel_id = "1", message_id = "12" }, hear) == nil)
end
assert(#asked == 1 and asked[1].path == "/channels/1/messages?around=12&limit=1")
asked[1].answer({ ok = true, status = 200, json = { { id = "12" } } })
assert(#fetched == 4 and fetched[4] == "12" and refreshed == 0)
idle()
assert(astral.discord.fetch("message", { channel_id = "1", message_id = "12" }).id == "12" and #asked == 1)
astral.discord.fetch("message", { channel_id = "1", message_id = "11" }, hear, { fresh = true })
asked[2].answer({ ok = true, status = 200, json = { { id = "10" } } })
assert(fetched[5] == "missing")
idle()
assert(astral.discord.fetch("user", "22") == nil and asked[3].path == "/users/22")
asked[3].answer({ ok = false, status = 429, json = { retry_after = 2 } })
assert(later[1].delay == 2000 and #asked == 3)
idle()
assert(#asked == 4)
asked[4].answer({ ok = true, status = 200, json = { id = "22" } })
assert(refreshed == 1)
idle()
astral.discord.fetch("channel", "31", hear)
asked[5].answer({ ok = false, status = 404 })
assert(fetched[6] == "missing" and astral.discord.fetch("channel", "31") == false)
idle()
local private_channel = { id = "32", type = 1, recipient_ids = { "9" } }
astral.discord.stored = |_, key| -> key == "32" and private_channel or nil
assert(astral.discord.fetch("channel", "32") == nil and #asked == 6)
asked[6].answer({ ok = true, status = 200, json = { id = "32", recipients = { { id = "9" } } } })
idle()
astral.discord.fetch("events", "41", |list| -> do fetched[#fetched + 1] = list[1].name end)
assert(asked[7].path == "/guilds/41/scheduled-events?with_user_count=true")
asked[7].answer({ ok = true, status = 200, json = { { id = "42", name = "Movie night" } } })
assert(fetched[#fetched] == "Movie night" and astral.discord.fetch("events", "41")[1].id == "42")
idle()
for id = 100, 260 do
	astral.discord.fetch("user", tostring(id), hear)
end
assert(#asked == 9 and fetched[#fetched] == "busy")
assert(not pcall(astral.discord.fetch, "role", "1") and not pcall(astral.discord.fetch, "user", "me"))
astral.discord.raw_message, astral.discord.stored, astral.discord.request = kept.discord.raw_message, kept.discord.stored, kept.discord.request
astral.ui.refresh = kept.refresh
later = {}

asked, fetched = {}, {}
astral.discord.request = fn(options, callback)
	asked[#asked + 1] = { method = options.method, path = options.path, body = options.body, answer = callback }
end
local fn note_settings(settings, problem)
	fetched[#fetched + 1] = settings?.pinned or problem
end
astral.discord.synced_settings("preferences", note_settings)
astral.discord.synced_settings("frecency", note_settings)
assert(asked[1].path == "/users/@me/settings-proto/1" and asked[2].path == "/users/@me/settings-proto/2")
asked[1].answer({ ok = true, json = { settings = "one" } })
asked[2].answer({ ok = true, json = { settings = "broken" } })
assert(fetched[1] == "one" and fetched[2] == "failed")

local fn pin(value)
	return fn(settings)
		settings.pinned = value
	end
end
astral.discord.change_synced_settings("frecency", pin("two"), note_settings)
astral.discord.change_synced_settings("frecency", pin("three"), note_settings)
assert(#asked == 3, "saves wait for each other")
asked[3].answer({ ok = true, json = { settings = "one" } })
assert(asked[4].method == "PATCH" and asked[4].body.settings == "frecency:two" and asked[4].body.required_data_version == 4)
asked[4].answer({ ok = true, json = { settings = "two" } })
assert(fetched[3] == "two" and #asked == 5)
asked[5].answer({ ok = true, json = { settings = "two" } })
asked[6].answer({ ok = true, json = { settings = "other", out_of_date = true } })
assert(fetched[4] == "changed", "settings that changed meanwhile are not written over")
astral.discord.change_synced_settings("frecency", || -> false, note_settings)
asked[7].answer({ ok = true, json = { settings = "same" } })
assert(#asked == 7 and fetched[5] == "same", "nothing is sent without a change")
astral.discord.change_synced_settings("frecency", fn()
	error("addon mistake")
end, note_settings)
asked[8].answer({ ok = true, json = { settings = "same" } })
assert(#asked == 8 and fetched[6] == "failed")
assert(not pcall(astral.discord.synced_settings, "other", note_settings))
astral.discord.request = kept.discord.request

local cdn = "https://cdn.discordapp.com"
assert(astral.discord.avatar_url({ id = "175928847299117063", avatar = "abc" }) == $"{cdn}/avatars/175928847299117063/abc.webp?size=128")
assert(astral.discord.avatar_url({ id = "1", avatar = "a_abc" }, { size = 64, animated = true }) == $"{cdn}/avatars/1/a_abc.gif?size=64")
assert(astral.discord.avatar_url({ id = "175928847299117063" }) == $"{cdn}/embed/avatars/{(175928847299117063 >> 22) % 6}.png")
assert(astral.discord.avatar_url({ id = "1", discriminator = "0007" }) == $"{cdn}/embed/avatars/2.png")
assert(astral.discord.avatar_url({ id = "1", avatar = "abc" }, { guild = "9", member = { avatar = "def" } }) == $"{cdn}/guilds/9/users/1/avatars/def.webp?size=128")
assert(astral.discord.avatar_url(nil) == nil)

assert(astral.snowflake.timestamp("175928847299117063") == 1462015105796)
assert(astral.snowflake.timestamp("nope") == nil)
assert(astral.snowflake.from_time(1462015105796) == "175928847298985984")
assert(astral.snowflake.from_time(0) == nil)
assert(astral.snowflake.is_valid("175928847299117063") and not astral.snowflake.is_valid("17x"))
assert(astral.snowflake.compare("2", "10") == -1 and astral.snowflake.compare("10", "10") == 0)
assert(astral.snowflake.compare("a", "1") == nil)

assert(astral.base64.encode("hi!?") == "aGkhPw==")
assert(astral.base64.decode("eyJsb2NhdGlvbiI6ImdpZl9yZXBseSJ9") == '{"location":"gif_reply"}')
assert(astral.base64.decode(astral.base64.encode("\0\255ab")) == "\0\255ab")
assert(astral.base64.decode("**") == nil)

local pending = {}
astral.time = astral.time or {}
astral.time.after = fn(_, callback)
	pending[#pending + 1] = callback
end
local order = {}
local task = astral.async(fn(label)
	order[#order + 1] = label
	local immediate = astral.await(fn(value, done)
		done(value * 2)
	end, 21)
	order[#order + 1] = immediate
	astral.sleep(10)
	order[#order + 1] = "slept"
	local first, second = astral.await(fn(done)
		pending[#pending + 1] = fn()
			done("a", "b")
		end
	end)
	order[#order + 1] = first .. second
end, "start")
assert(#order == 2 and order[1] == "start" and order[2] == 42)
pending[1]()
assert(order[3] == "slept")
pending[2]()
assert(order[4] == "ab" and coroutine.status(task) == "dead")
assert(not pcall(astral.await, fn() end))

native = native or {}
local opened
astral.ui.sheet = fn(spec, handler)
	opened = { spec = spec, handler = handler, updates = {} }
	return {
		update = fn(_, next_spec)
			opened.updates[#opened.updates + 1] = next_spec
		end,
		close = fn()
			opened.closed = true
		end,
	}
end
local b = astral.ui.build
local counter = astral.ui.mount(fn(state)
	local rows = {}
	for index = 1, state.count do
		rows[#rows + 1] = b.text($"item {index}")
	end
	return {
		title = $"Count {state.count}",
		items = { b.heading("Items"), rows, state.count > 1 and b.divider(), b.row({ b.text("a"), { b.text("b") } }) },
		footer = { b.button("Add", "add"), b.input("rename", { placeholder = "Name" }) },
	}
end, { count = 1 }, {
	add = |state| -> { count = state.count + 1 },
	pick = fn(_, _, argument, view)
		view.picked = argument
	end,
	rename = |_, value| -> { name = value },
})
assert(opened.spec.title == "Count 1" and #opened.spec.items == 3)
assert(opened.spec.items[2].type == "text" and opened.spec.items[3].type == "row")
assert(#opened.spec.items[3].items == 2 and opened.spec.footer[1].buttons[1].action == "add")
opened.handler("add", "")
assert(opened.updates[1].title == "Count 2" and #opened.updates[1].items == 5)
opened.handler("pick:7", "")
assert(counter.picked == "7")
opened.handler("rename", "Hi")
assert(counter.state.name == "Hi")
counter.close()
assert(opened.closed)

local unread = astral.signal(2)
local heard = {}
local stop_hearing = unread:subscribe(|value| -> table.insert(heard, value))
astral.ui.mount(|| -> { title = $"Unread {unread:get()}", items = {} })
assert(opened.spec.title == "Unread 2")
unread:set(5)
assert(opened.updates[1].title == "Unread 5" and heard[1] == 5)
unread:set(5)
assert(#opened.updates == 1)
unread:update(|value| -> value + 1)
assert(opened.updates[2].title == "Unread 6")
stop_hearing()
opened.handler("closed", "")
unread:set(7)
assert(#opened.updates == 2 and #heard == 2)

local felt, timers = {}, {}
astral.ui.haptic = fn(strength)
	felt[#felt + 1] = strength
end
astral.time.after = fn(delay, callback)
	timers[#timers + 1] = { delay = delay, run = callback }
end
astral.ui.haptic_pattern({ "light", 80, "medium", 40, "heavy" })
assert(#felt == 1 and felt[1] == "light")
assert(#timers == 2 and timers[1].delay == 80 and timers[2].delay == 120)
timers[1].run()
timers[2].run()
assert(felt[2] == "medium" and felt[3] == "heavy")


local group_timers, cancelled_timers, net_cancelled = {}, {}, {}
astral.time.after = fn(_, callback)
	group_timers[#group_timers + 1] = callback
	return #group_timers
end
astral.time.every = astral.time.after
astral.time.cancel = fn(timer)
	cancelled_timers[#cancelled_timers + 1] = timer
	return true
end
astral.net = {
	request = fn(_, callback)
		group_timers[#group_timers + 1] = callback
		return 100 + #group_timers
	end,
	cancel = fn(request)
		net_cancelled[#net_cancelled + 1] = request
		return true
	end,
}
local fired = 0
local group = astral.task.group()
local first = group:after(10, fn() fired += 1 end)
local second = group:every(10, fn() fired += 1 end)
local request = group:request({ url = "https://example.com" }, fn() fired += 1 end)
local third = group:after(20, fn() fired += 1 end)
group_timers[first]()
assert(fired == 1, "callbacks run before the group is cancelled")
group:cancel()
assert(group.cancelled)
assert(#cancelled_timers == 2 and cancelled_timers[1] == third and cancelled_timers[2] == second, "every timer left is cancelled, newest first")
assert(net_cancelled[1] == request, "requests are cancelled")
group_timers[second]()
assert(fired == 1, "callbacks after cancel are skipped")
local late = false
group:add(fn() late = true end)
assert(late, "adding to a cancelled group cancels at once")

local listeners, switched_off = {}, {}
astral.events = {
	on = fn(_, callback)
		listeners[#listeners + 1] = callback
		return #listeners
	end,
	off = fn(subscription)
		switched_off[#switched_off + 1] = "event " .. subscription
	end,
}
astral.bus = {
	on = fn(_, callback)
		listeners[#listeners + 1] = callback
		return #listeners
	end,
	off = fn(subscription)
		switched_off[#switched_off + 1] = "bus " .. subscription
	end,
}
group_timers = {}
local scoped_heard, resumed, child = 0, 0, nil
local scope = astral.task.scope(fn(outer, step)
	outer:on("message", fn() scoped_heard += step end)
	child = outer:scope(fn(inner)
		inner:listen("topic", fn() scoped_heard += step end)
	end)
	astral.await(|done| -> outer:after(5, done))
	resumed += 1
end, 1)
listeners[1]()
listeners[2]()
assert(scoped_heard == 2, "scoped listeners run while the scope is alive")
scope:cancel()
assert(child.cancelled, "child scopes are cancelled with their parent")
assert(switched_off[1] == "bus 2" and switched_off[2] == "event 1", "the child goes first, then the parent's subscriptions")
listeners[1]()
group_timers[1]()
assert(scoped_heard == 2 and resumed == 0, "callbacks and awaits never run after the scope is cancelled")
local failed_ok, failure = pcall(astral.task.scope, fn(failing)
	failing:on("message", fn() end)
	error("broken")
end)
assert(not failed_ok and failure:find("broken"), "errors propagate")
assert(switched_off[3] == "event 3", "a failing scope cancels what it started")

local cleaned, steps = 0, {}
local fn cleaning(outer, wait)
	defer cleaned += 1 end
	steps[#steps + 1] = "started"
	wait(outer)
	steps[#steps + 1] = "went on"
end
local fn run_timers()
	local due = group_timers
	group_timers = {}
	for _, callback in ipairs(due) do
		callback()
	end
end
for name, wait in pairs({
	sleep = || -> astral.sleep(5),
	yield = fn()
		while true do
			astral.task.yield()
		end
	end,
	pause = || -> coroutine.yield(),
	timer = |outer| -> astral.await(|done| -> outer:after(5, done)),
}) do
	cleaned, steps, group_timers = 0, {}, {}
	local waiting = astral.task.scope(cleaning, wait)
	assert(cleaned == 0, name)
	waiting:cancel()
	assert(cleaned == 1, $"{name}: cancelling cleans up at once")
	run_timers()
	run_timers()
	assert(cleaned == 1 and #steps == 1, $"{name}: nothing runs after the cancel")
end

cleaned, steps, group_timers = 0, {}, {}
local started_late = false
astral.task.scope(cleaning, fn(outer)
	outer:cancel()
	steps[#steps + 1] = "still here"
	astral.await(fn() started_late = true end)
end)
assert(steps[2] == "still here" and #steps == 2 and cleaned == 1, "a task that cancels itself stops at its next wait")
assert(not started_late, "a cancelled task starts nothing new")

cleaned, steps, group_timers = 0, {}, {}
local failing_scope = astral.task.scope(fn(outer)
	outer:async(cleaning, outer, || -> astral.await(fn() end))
	astral.sleep(5)
	error("too late")
end)
assert(cleaned == 0)
local late_ok, late_problem = pcall(run_timers)
assert(not late_ok and late_problem:find("too late"), late_problem)
assert(failing_scope.cancelled and cleaned == 1, "an error after a wait cancels the rest of the scope")

cleaned, steps, group_timers = 0, {}, {}
local lasting = astral.task.group()
lasting:async(cleaning, lasting, || -> astral.await(fn() end))
lasting:async(fn()
	astral.sleep(5)
	error("on its own")
end)
assert(not pcall(run_timers) and not lasting.cancelled and cleaned == 0, "a group outlives one failing task")
lasting:cancel()
assert(cleaned == 1)

local removals = 0
local owning = astral.task.group()
local registration = owning:own({ remove = fn() removals += 1 end })
assert(removals == 0 and registration.remove, "owning gives the registration back")
owning:cancel()
owning:own(registration)
assert(removals == 2, "a cancelled group removes what it is given at once")

group_timers, cancelled_timers = {}, {}
local long_lived = astral.task.group()
long_lived:after(5, fn() end)
long_lived:after(5, fn() end)
group_timers[1]()
long_lived:cancel()
assert(#cancelled_timers == 1 and cancelled_timers[1] == 2, "a group forgets timers that ran")

local shrunk_ok, shrunk_problem = pcall(property.check, "small numbers", { property.integer(0, 1000) }, |number| -> number < 10)
assert(not shrunk_ok and shrunk_problem:find("for %(10%)"), shrunk_problem)
local text_ok, text_problem = pcall(property.check, "no x", { property.text({ alphabet = "abx", min = 1, max = 30 }) }, |text| -> not text:find("x"))
assert(not text_ok and text_problem:find('for %("x"%)'), text_problem)
property.check("reverse twice", { property.list(property.integer(-5, 5)) }, fn(list)
	local back = {}
	for index = #list, 1, -1 do
		back[#back + 1] = list[index]
	end
	return #back == #list
end)


local label = astral.ui.measure({ type = "text", text = "abcd", size = 10 })
assert(label.width == 20 and label.height == 12.5)
local two_lines = astral.ui.measure({ type = "text", text = "ab\nabcd", size = 10, line_height = 14 })
assert(two_lines.width == 20 and two_lines.height == 28)
local chip = astral.ui.measure({
	type = "view",
	row = true,
	padding = 4,
	margin = { 1, 2, 3, 4 },
	children = {
		{ type = "image", icon = "res://x" },
		{ type = "text", text = "ab", size = 10 },
		{ type = "view", absolute = true, width = 500, height = 500 },
	},
})
assert(chip.width == 24 + 10 + 8 + 1 + 3, chip.width)
assert(chip.height == 24 + 8 + 2 + 4, chip.height)
local stacked = astral.ui.measure({ type = "view", width = 100, fill_height = true, children = { { type = "view", height = 10 }, { type = "view", height = 6 } } })
assert(stacked.width == 100 and stacked.height == 16 and stacked.fills_height)
assert(not pcall(astral.ui.measure, "text"))

local lazy = registered.lazy.new("payload")
assert(lazy.name == "server" and lazy.name == "server" and lazy_reads == 1, "reads a field once")
lazy.name = nil
lazy.extra = true
assert(lazy.name == nil, "a removed field stays removed")
local keys = {}
for key in pairs(lazy) do
	keys[#keys + 1] = key
end
table.sort(keys)
assert(table.concat(keys, ",") == "extra,id,members", table.concat(keys, ","))
local full = registered.lazy.materialize(lazy)
assert(full.members == 3 and full.extra == true and full.name == nil, "materialises edits over the payload")

astral.json = { decode = |text| -> text, encode = |value| -> value, array = || -> {} }
astral.time.iso = || -> "now"
astral.time.after = fn(delay, callback)
	later[#later + 1] = { delay = delay, run = callback }
end
local hooked, listening, posted, removed = {}, nil, {}, 0
astral.Event = { Gateway = "gateway" }
astral.DispatchType = { MessageCreate = "MESSAGE_CREATE", MessageUpdate = "MESSAGE_UPDATE" }
astral.net = {
	HOLD = "hold",
	intercept = fn(options)
		local method = options.method or "any"
		hooked[method] = hooked[method] or options
	end,
	release = fn(id, changes)
		posted[#posted + 1] = { id = id, body = changes.body }
	end,
	respond = fn(id, response)
		posted[#posted + 1] = { id = id, status = response.status, body = response.body }
	end,
}
astral.events = {
	on = fn(_, callback)
		listening = callback
	end,
}
astral.discord.me = || -> "5"
astral.messages.delete_local = fn(channel, id)
	assert(channel == "3" and id == "7")
	removed += 1
end
local verdict, held
astral.messages.hook({
	required = true,
	send = fn(message, context)
		held = context
		return verdict == "message" and message or verdict
	end,
	receive = |message| -> message.answer == "message" and message or message.answer,
})
local fn send(answer)
	verdict = answer
	later = {}
	return hooked.POST.request({ id = "9", path = "/api/v9/channels/3/messages", body = { content = "hi", nonce = 7 } })
end
assert(hooked.POST.required and send(nil) == nil and send("message").body.content == "hi")
assert(held.channel_id == "3" and held.nonce == "7" and held.content == "hi")
local unsent = send(false)
assert(unsent.status == 200 and unsent.body.id == "7" and unsent.body.author.id == "5" and #later == 3)
run_later()
assert(removed == 1)
assert(send("hold") == "hold" and #posted == 0)
held:release({ content = "changed" })
held:cancel()
assert(#posted == 1 and posted[1].id == "9" and posted[1].body.content == "changed" and #later == 0)
assert(send("hold") == "hold")
held:cancel()
assert(#posted == 2 and posted[2].status == 200 and #later == 3)
assert(hooked.POST.request({ path = "/api/v9/channels/3/messages", body = "not a message" }) == nil)
local edit = { id = "9", path = "/api/v9/channels/3/messages/7", body = { content = "hi" } }
verdict = "message"
assert(hooked.PATCH.required and hooked.PATCH.request(edit).body.content == "hi")
assert(held.operation == "edit" and held.message_id == "7" and not held.preview)
verdict = false
local unedited = hooked.PATCH.request(edit)
assert(unedited.status >= 400 and unedited.body.message == "unsent")
assert(preview_send("hi", "3") == false)
verdict = "message"
assert(preview_send("hi", "3") == "hi" and held.preview and held.channel_id == "3")
assert(listening({ type = "MESSAGE_CREATE", data = { answer = false } }) == false)
assert(listening({ type = "MESSAGE_CREATE", data = {} }) == nil)
local fn load(messages, status)
	return hooked.GET.response({ path = "/api/v9/channels/3/messages" }, { status = status or 200, body = messages })
end
local message = |id, answer| -> { id = id, content = "", answer = answer }
assert(load({ message("a") }) == nil and load({ message("a", false) }, 500) == nil)
local shown = load({ message("c", false), message("a"), message("d", false), message("b", "message") }).body
assert(#shown == 2 and shown[1].id == "a" and shown[2].id == "b")
assert(not pcall(astral.messages.hook, {}))
later = {}
local flags = astral.flags
assert(flags.any(8193, 8192) and not flags.any(nil, 8192) and not flags.all(8192, 8192, 4))
assert(flags.without(1 << 40 | 8192, 8192) == 1 << 40 and flags.with(1 << 40, 4) == 1 << 40 | 4)
local picture = astral.discord.image_url
assert(picture("emoji", { id = "5", animated = true }) == "https://cdn.discordapp.com/emojis/5.gif?size=96")
assert(picture("emoji", "5", { format = "png", size = 32 }) == "https://cdn.discordapp.com/emojis/5.png?size=32")
assert(picture("server_icon", { id = "5" }) == nil and picture("banner", { id = "5", banner = "" }) == nil)
assert(picture("server_icon", { id = "5", icon = "a_x" }, { animated = true }):find("/icons/5/a_x.gif", 1, true))
assert(picture("sticker", { id = "5", format_type = 3 }) == "https://cdn.discordapp.com/stickers/5.json")
assert(
	picture("banner", { id = "5", banner = "u" }, { guild = "9", member = { banner = "g" } }):find(
		"/guilds/9/users/5/banners/g.webp",
		1,
		true
	)
)
assert(not pcall(picture, "nonsense", "5"))
local fn walk_pages(answers)
	local pauses, items, cursors, ended = {}, {}, {}, nil
	local time_after = astral.time.after
	astral.time.after = fn(delay, callback)
		pauses[#pauses + 1] = delay
		callback()
	end
	net_pages({
		send = fn(wanted, callback)
			cursors[#cursors + 1] = wanted
			callback(table.remove(answers, 1))
		end,
		request = |cursor| -> cursor or "start",
		page = fn(response)
			for _, item in response.items do
				items[#items + 1] = item
			end
		end,
		next = |response| -> response.cursor,
		done = fn(problem)
			ended = problem or "complete"
		end,
	})
	astral.time.after = time_after
	return { items = table.concat(items), asked = table.concat(cursors, " "), ended = ended, pauses = pauses }
end
local walked = walk_pages({ { ok = true, items = { "a", "b" }, cursor = "2" }, { ok = true, items = {} } })
assert(walked.items == "ab" and walked.asked == "start 2" and walked.ended == "complete", "an empty last page ends it")
walked = walk_pages({ { ok = true, items = {}, cursor = "2" }, { ok = true, items = { "a" }, cursor = "2" } })
assert(walked.asked == "start 2" and walked.ended == "repeated", "a repeated cursor ends it")
walked = walk_pages({ { ok = false, status = 429 }, { ok = true, items = { "a" } } })
assert(walked.asked == "start start" and walked.items == "a" and #walked.pauses == 1, "a rate limit is waited out")
walked = walk_pages({ { ok = false, status = 404 } })
assert(walked.asked == "start" and walked.ended == "failed")
rawset(astral, "names", nil)
local name = astral.names.make("vote", "a:b%", 3, "123456789012345678", "#1")
assert(name == "vote:a%3Ab%25:#3:123456789012345678:%231", name)
local text, number, snowflake, hash = astral.names.read(name, "vote")
assert(text == "a:b%" and number == 3 and snowflake == "123456789012345678" and hash == "#1", "every part comes back as it was")
assert(astral.names.read(name, "vot") == nil and astral.names.read("vote", "vote") == true and astral.names.read(nil, "vote") == nil)
assert(astral.names.kind(name) == "vote" and astral.names.read(astral.names.make("note", ""), "note") == "")
assert(not pcall(astral.names.make, "a:b", 1) and not pcall(astral.names.make, "a", nil) and not pcall(astral.names.make, "a", 1.5))

astral.events = { on = events_on }
local told
assert(events_gateway({
	TYPING_START = fn(data, event)
		told = { data.user_id, event.seq }
		return false
	end,
	READY = fn() end,
}) == 9)
assert(subscribed.event == astral.Event.Gateway and table.concat(subscribed.types, " ") == "READY TYPING_START")
assert(subscribed.callback({ type = "TYPING_START", seq = 3, data = { user_id = "5" } }) == false and told[1] == "5" and told[2] == 3)
local _, unknown_event = pcall(events_gateway, { TYPING_BEGIN = fn() end })
assert(unknown_event:find("no event is called 'TYPING_BEGIN'", 1, true), unknown_event)
assert(not pcall(events_gateway, {}) and not pcall(events_gateway, { READY = true }))

local seen_route
assert(net_intercept({
	route = astral.Route.EditMessage,
	request = fn(sent_request)
		seen_route = $"{sent_request.channel_id} {sent_request.message_id}"
	end,
	failed = |sent_request, reason| -> $"{sent_request.message_id} {reason}",
	expired = |sent_request| -> sent_request.message_id,
}).handles[1] == 7)
assert(route_hook.method == "PATCH" and route_hook.response == nil and ("/api/v9/channels/1/messages/2"):find(route_hook.path))
assert(not ("/api/v9/channels/1/messages/2/ack"):find(route_hook.path) and not ("/channels/1/messages/2"):find(route_hook.path))
route_hook.request({ path = "/api/v9/channels/1/messages/2" })
assert(seen_route == "1 2" and route_hook.failed({ path = "/api/v9/channels/1/messages/2" }, "offline") == "2 offline")
assert(route_hook.expired({ path = "/api/v9/channels/1/messages/2" }) == "2")
net_intercept({ route = "GET /soundboard-default.sounds/{name}" })
assert(("/api/v10/soundboard-default.sounds/a b"):find(route_hook.path) and not ("/api/v10/soundboard-defaultXsounds/a"):find(route_hook.path))
assert(not pcall(net_intercept, { route = "messages" }) and not pcall(net_intercept, { route = "GET /a", path = "b" }))
local plain = { path = "x" }
assert(net_intercept(plain).handles[1] == 7 and route_hook.path == "x" and route_hook.request == nil)

astral.discord.me = || -> "1"
astral.discord.member = |guild, user| -> guild == "8" and user == "1" and { roles = { "70" } } or nil
astral.discord.guild = |guild| -> guild == "8" and { roles = { ["70"] = { name = "mods" } } } or nil
astral.discord.stored = |table_name, key| -> table_name == "channels" and key == "8:55" and { name = "general" } or nil
astral.i18n = { date = |milliseconds| -> $"day {milliseconds}" }
local mentions_me = astral.discord.mentions_me
assert(mentions_me({ mentions = { { id = "1" } } }) and not mentions_me({ mentions = { { id = "2" } } }))
assert(mentions_me({ guild_id = "8", mention_roles = { "70" } }) and mentions_me({ mention_roles = { "70" } }, { guild_id = "8" }))
assert(not mentions_me({ mention_roles = { "70" } }) and not mentions_me({ mention_everyone = true }))
assert(mentions_me({ mention_everyone = true }, { everyone = true }) and mentions_me({ mentioned = false, role_mentioned = true }))
assert(not mentions_me({ mentioned = false, role_mentioned = false, everyone = true }))
local readable_text = astral.discord.readable({
	guild_id = "8",
	content = "<@!2> <@3> <@&70> <@&71> <#55> <#56> <a:wave:9> </roll:4> <t:60:R>",
	mentions = { { id = "2", username = "sol", member = { nick = "Sunny" } } },
}, { user = "someone" })
assert(readable_text == "@Sunny @someone @mods @unknown-role #general #unknown :wave: /roll day 60000", readable_text)

local reads, stored_ids = 0, "11, 12\n11"
astral.settings.get = fn()
	reads += 1
	return stored_ids
end
local people = astral.settings.list("people")
assert(#people == 2 and people:contains("12") and people:contains(11) and not people:contains(nil) and not people:contains("1"))
for attempt = 1, 10 do
	assert(astral.settings.list("people"):contains("11"), attempt)
end
assert(reads == 1, "the text is read once")
stored_ids = "13"
astral.on_setting("people", stored_ids)
assert(astral.settings.list("people"):contains("13") and not astral.settings.list("people"):contains("11") and reads == 2)
print("prelude ok")
