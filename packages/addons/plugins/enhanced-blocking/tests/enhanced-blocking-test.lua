local callbacks = {}
local values = {}
local timers, refreshes = {}, 0

astral = {
	i18n = {
		t = |key| -> key,
	},
	settings = {
		values = values,
		section = fn()
			return {
				text = fn(_, key, _, fallback)
					values[key] = fallback
				end,
				entities = fn(_, key)
					values[key] = ""
				end,
				switch = fn(_, key, _, fallback)
					values[key] = fallback
				end,
			}
		end,
	},
	events = {
		on = fn(event, callback, types)
			callbacks[event] = callback
			callbacks[$"{event}.types"] = types
			return 1
		end,
	},
	time = {
		after = fn(_, func)
			timers[#timers + 1] = func
		end,
	},
	net = {
		intercept = fn(spec)
			callbacks.intercept = spec
		end,
	},
	json = {
		decode = |value| -> value,
		encode = |value| -> value,
		array = || -> {},
	},
	ui = {
		patch = fn(selector, patcher)
			assert(selector == "message-row")
			callbacks.patch = patcher
		end,
		refresh = fn()
			refreshes += 1
		end,
	},
	discord = {
		relationship = |id| -> id == "345678901234567890" and "blocked" or nil,
		message = fn(_, message_id)
			if message_id == "m1" then
				return { author = { id = "234567890123456789" }, content = "loaded spoiler" }
			end
			if message_id == "m2" then
				return {
					author = { id = "234567890123456789" },
					content = "fine",
					reference = { channel_id = "c", message_id = "m3" },
				}
			end
			if message_id == "m3" then
				return { author = { id = "123456789012345678" }, content = "original" }
			end
			return { author = { id = "234567890123456789" }, content = "fine" }
		end,
	},
}

dofile(arg[1])

local filter = callbacks["message.filter"]
assert(filter)
values.users = " 123456789012345678\ninvalid\n"
values.keywords = "spoiler\nfree nitro"
assert(filter({ author_id = "123456789012345678", content = "hello" }))
assert(filter({ author_id = "234567890123456789", content = "A SPOILER ahead" }))
assert(filter({ author_id = "234567890123456789", content = "join free nitro now" }))
assert(not filter({ author_id = "234567890123456789", content = "ordinary message" }))
assert(filter({
	author_id = "234567890123456789",
	content = "ordinary message",
	referenced_author_id = "123456789012345678",
}))
values.replies = false
assert(not filter({
	author_id = "234567890123456789",
	content = "ordinary message",
	referenced_author_id = "123456789012345678",
}))
assert(not filter({ from_me = true, author_id = "123456789012345678", content = "spoiler" }))
assert(filter({ author_id = "345678901234567890", content = "hello" }))
values.blocked = false
assert(not filter({ author_id = "345678901234567890", content = "hello" }))
assert(filter({ author_id = "234567890123456789", content = "edited spoiler", edited = true }))

local patch = callbacks.patch
assert(patch)
assert(patch({ message_id = "m1", channel_id = "c" }).hidden)
assert(patch({ message_id = "m4", channel_id = "c", author_id = "123456789012345678" }).hidden)
assert(patch({ message_id = "m4", channel_id = "c" }) == nil)
assert(patch({ message_id = "m2", channel_id = "c" }) == nil)
values.replies = true
assert(patch({ message_id = "m2", channel_id = "c" }).hidden)
assert(patch({ channel_id = "c" }) == nil)

values.blocked = true
local fetched = callbacks.intercept.response({}, {
	status = 200,
	body = {
		{ id = "1", author = { id = "345678901234567890" }, content = "hi" },
		{ id = "2", author = { id = "111111111111111111" }, content = "kept" },
	},
})
assert(#fetched.body == 1 and fetched.body[1].id == "2")
assert(callbacks.intercept.response({}, { status = 500, body = {} }) == nil)

local gateway = callbacks["gateway"]
assert(gateway and callbacks["gateway.types"][1] == astral.DispatchType.Ready)
assert(gateway({ type = astral.DispatchType.Ready, data = {} }) == nil)
timers[1]()
assert(refreshes == 1)
print("enhanced-blocking ok")
