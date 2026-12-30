local command, intercept, gateway_handler, style_handler
local callbacks = {}
local dispatches = {}
local users = {}
local raw_messages = {}
local sent = nil

local id1 = "957164619061932045"
local id2 = "123456789012345678"
local id3 = "223456789012345678"
local id4 = "1530563547090653194"
local context = { channel_id = "10" }

astral = {
	plugin = { id = "astral.valid-user" },
	OptionType = { String = 3 },
	Event = { Gateway = "gateway" },
	time = { now_ms = fn() return 1700000000000 end, after = fn(_delay, callback) callback() end },
	TextKind = { Mention = "mention" },
	i18n = { t = fn(key, data) return data and data.name .. " @" .. data.username or key end },
	settings = {
		switch = fn() end,
		get = |_, fallback| -> fallback,
		while_on = fn(key, func)
			assert(key == "autoResolve")
			func({
				own = |_, registration| -> registration,
				on = |_, event, callback| -> astral.events.on(event, callback),
				after = |_, delay, callback| -> astral.time.after(delay, callback),
			})
		end,
	},
	commands = {
		register = fn(spec) command = spec end,
	},
	net = {
		intercept = fn(spec) intercept = spec end,
	},
	events = {
		on = fn(_ev, func) gateway_handler = func end,
	},
	ui = {
		style_text = fn(func) style_handler = func end,
		patch = fn() end,
	},
	gateway = {
		dispatch = fn(kind, data)
			dispatches[#dispatches + 1] = { kind = kind, data = data }
			return true
		end,
	},
	discord = {
		user = fn(requested) return users[requested] end,
		raw_message = fn(_ch, msg_id) return raw_messages[msg_id] end,
		request = fn(options, done)
			callbacks[#callbacks + 1] = { path = options.path, done = done }
		end,
	},
	json = {
		decode = fn(body) return body end,
		encode = fn(value) return value end,
	},
	messages = {
		send_local = fn(channel, message)
			assert(channel == "10")
			sent = message
		end,
	},
}

dofile(arg[1])

assert(command.name == "resolveuser" and command.options[1].type == 3)
assert(command.execute({ id = "12/34" }, context) == "INVALID" and #callbacks == 0)

users[id1] = { id = id1, username = "sample", global_name = "Display" }
assert(command.execute({ id = " " .. id1 }, context) == "Display @sample" and #callbacks == 0)

dispatches = {}
gateway_handler({
	type = astral.DispatchType.MessageCreate,
	data = {
		id = "500",
		channel_id = "10",
		content = "hello <@" .. id1 .. "> and <@!" .. id2 .. ">!",
		mentions = {},
	},
})
assert(#dispatches == 1 and dispatches[1].kind == astral.DispatchType.MessageUpdate)
assert(dispatches[1].data.content == "hello <@" .. id1 .. "> and <@!" .. id2 .. ">!")
assert(#dispatches[1].data.mentions == 1 and dispatches[1].data.mentions[1].username == "sample")
assert(#callbacks == 1 and callbacks[1].path == "/users/" .. id2)

gateway_handler({ type = astral.DispatchType.MessageUpdate, sender = "astral.valid-user", data = dispatches[1].data })
assert(#dispatches == 1 and #callbacks == 1)

callbacks[1].done({ ok = true, body = { id = id2, username = "second", global_name = "Second" } })
assert(#dispatches == 3)
assert(dispatches[2].kind == astral.DispatchType.UserUpdate and dispatches[2].data.id == id2)
assert(dispatches[3].kind == astral.DispatchType.MessageUpdate and dispatches[3].data.id == "500")
assert(#dispatches[3].data.mentions == 2 and dispatches[3].data.mentions[2].username == "second")

raw_messages["600"] = {
	id = "600",
	channel_id = "20",
	content = "",
	embeds = {
		{ title = "Profile Update", fields = { { name = "Changed by", value = "<@" .. id4 .. ">" } } },
	},
	mentions = {},
}
dispatches = {}
style_handler({
	kind = astral.TextKind.Mention,
	text = "@unknown-user",
	message = fn() return { id = "600", channel_id = "20" } end,
})
assert(#callbacks == 2 and callbacks[2].path == "/users/" .. id4)
callbacks[2].done({ ok = true, body = { id = id4, username = "ilefnat", global_name = "ILEFNAT" } })
assert(#dispatches == 2)
assert(dispatches[1].kind == astral.DispatchType.UserUpdate and dispatches[1].data.username == "ilefnat")
assert(dispatches[2].kind == astral.DispatchType.MessageUpdate and dispatches[2].data.id == "600")
assert(dispatches[2].data.embeds == nil)
assert(dispatches[2].data.mentions[1].username == "ilefnat")

dispatches = {}
local hist_body = {
	{ id = "501", channel_id = "10", content = "hi <@" .. id2 .. ">", mentions = {} },
}
astral.json.decode = fn() return hist_body end
local patched = intercept.response({}, { status = 200, body = "[<@>]" })
assert(intercept.response({}, { status = 200, body = "[]" }) == nil)
assert(patched == nil)
assert(#dispatches == 1 and dispatches[1].kind == astral.DispatchType.MessageUpdate and dispatches[1].data.id == "501")
assert(#dispatches[1].data.mentions == 1 and dispatches[1].data.mentions[1].username == "second")
astral.json.decode = fn(body) return body end

command.execute({ id = id3 }, context)
assert(#callbacks == 3 and callbacks[3].path == "/users/" .. id3)
callbacks[3].done({ status = 404 })
assert(sent == "FAILED")

command.execute({ id = id3 }, context)
assert(#callbacks == 4)
callbacks[4].done({ status = 429, body = { retry_after = 30 } })
assert(sent == "COOLDOWN" and command.execute({ id = id3 }, context) == "COOLDOWN")
