local events, calls, timers = {}, {}, {}
local transform, button, patch
local now = 1000000

local fn record(name)
	return fn(...)
		calls[#calls + 1] = { name, ... }
		return true
	end
end

local fn names()
	local found = {}
	for calls as call do
		found[#found + 1] = call[1]
	end
	return table.concat(found, " ")
end

local addons = {
	{ id = "a", wish = "buzz", kind = "incoming", actions = { "vibrate", "notify" }, person = "mario" },
	{ id = "b", wish = "hide", kind = "incoming", actions = { "hide" }, words = { "golf" }, channel = "Off Topic" },
	{ id = "c", wish = "ping", kind = "incoming", actions = { "banner" }, place = "mentions_me" },
	{ id = "d", wish = "brb", kind = "outgoing", actions = { "replace" }, find = "brb", text = "be right back" },
	{ id = "e", wish = "cat", kind = "outgoing", actions = { "add_after" }, text = "🐱" },
	{ id = "f", wish = "copy", kind = "button", actions = { "copy" }, text = "{name}: {message}", label = "Copy" },
	{ id = "g", wish = "water", kind = "every_day", actions = { "notify", "chime" }, text = "Drink", time = "21:00" },
	{ id = "h", wish = "hi", kind = "app_opens", actions = { "read_aloud" }, text = "Good morning" },
}

astral = {
	state = {},
	Event = { MessageFilter = "filter", AppForeground = "foreground", AppBackground = "background" },
	i18n = { t = |key| -> key == "IN_CHANNEL" and "{name} in #{channel}" or key, fold = |text| -> text:lower() },
	text = { lower = |text| -> text:lower(), upper = |text| -> text:upper() },
	client = {
		local_addons = || -> addons,
		channel_name = |id| -> id == "9" and "off-topic" or (id == "8" and "general" or nil),
	},
	discord = {
		me = || -> "1",
		user = |id| -> id == "2" and { username = "mario64", global_name = "Mario K" } or { username = "other" },
		nickname = || -> nil,
		channel_guild = |id| -> id != "7" and "5" or nil,
		message = |_channel, id| -> id == "50" and { content = "golf?", author = { id = "3" } } or { content = "hello", author = { id = "2" } },
	},
	events = {
		on = fn(event, func)
			events[event] = func
		end,
	},
	messages = {
		transform = fn(func)
			transform = func
		end,
	},
	audio = { notes = record("chime"), speak = record("speak") },
	ui = {
		notify = record("notify"),
		dismiss_notifications = record("dismiss"),
		toast = record("toast"),
		haptic = record("haptic"),
		copy = record("copy"),
		message_action = fn(label, func)
			button = { label = label, press = func }
		end,
		patch = fn(_target, func)
			patch = func
		end,
	},
	time = {
		now_ms = || -> now,
		after = fn(delay, func)
			timers[#timers + 1] = { delay = delay, run = func }
		end,
		parts = || -> { year = 2027, month = 1, day = 2 },
		from_parts = |parts| -> now + (parts.hour == 21 and 3600000 or -1),
		add = |at, amount| -> at + (amount.days ?? 0) * 86400000,
	},
}

dofile(arg[1])
assert(names() == "dismiss", names())
assert(timers[1].delay > 0, "the greeting waits for a screen")
timers[1].run()
assert(names() == "dismiss speak", names())
assert(calls[2][2] == "Good morning")

calls = {}
local fn arrives(changes)
	local message = { author_id = "3", channel_id = "8", message_id = "40", content = "hi", direct = false, from_me = false }
	for key, value in pairs(changes) do
		message[key] = value
	end
	return events.filter(message)
end

assert(not arrives({ author_id = "2" }))
assert(names() == "haptic notify")
assert(calls[2][2] == "Mario K in #general" and calls[2][3] == "hi" and calls[2][4].message_id == "40")
calls = {}
assert(not arrives({ author_id = "2", from_me = true }) and #calls == 0)
assert(not arrives({ author_id = "2", edited = true }) and #calls == 0)
assert(arrives({ content = "Golf today", channel_id = "9" }))
assert(not arrives({ content = "golf today", channel_id = "8" }))
assert(not arrives({ content = "golfing today", channel_id = "9" }))
assert(not arrives({ content = "hey <@1>" }) and names() == "toast")
assert(patch({ channel_id = "9", message_id = "50" }).hidden)
assert(patch({ channel_id = "9", message_id = "51" }) == nil)

assert(transform("Brb, brbs", { operation = "create" }) == "be right back, brbs 🐱")
assert(transform("brb", { operation = "edit" }) == nil)

calls = {}
button.press({ channel_id = "8", message_id = "51" })
assert(button.label == "Copy" and calls[1][2] == "Mario K: hello")

calls = {}
timers[2].run()
assert(#calls == 7 and calls[1][4].delay == 3600 and calls[1][4].id == "g-0" and calls[7][4].id == "g-6")
assert(timers[3].delay == 3600000)
calls = {}
timers[3].run()
assert(names() == "chime" and #timers == 4)

calls = {}
events.foreground()
assert(#calls == 0, "opening again at once stays quiet")
now += 600000
events.foreground()
timers[5].run()
assert(names() == "speak")
print("local addons ok")
