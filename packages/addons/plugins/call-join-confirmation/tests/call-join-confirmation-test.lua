local filter
local confirmations = {}
local sent = {}
local values = {}
local channels = {
	["10"] = { name = "Lounge" },
	["20"] = { recipients = { { global_name = "Ada" }, { username = "bob" } } },
}
astral = {
	Event = { GatewaySend = "gateway.send" },
	i18n = { t = |key, args| -> args and $"{key}:{args.name}" or key },
	json = { decode = |value| -> value },
	settings = {
		switch = fn() end,
		get = fn(key, fallback)
			if values[key] == nil then
				return fallback
			end
			return values[key]
		end,
	},
	discord = {
		request = fn(request, done)
			local id = request.path:match("/channels/(%d+)")
			done({ ok = channels[id] != nil, body = channels[id] })
		end,
	},
	ui = {
		confirm = fn(spec, done)
			confirmations[#confirmations + 1] = { spec = spec, done = done }
		end,
	},
	gateway = {
		send = fn(op, data)
			sent[#sent + 1] = { op = op, data = data }
			return true
		end,
	},
	events = {
		on = fn(_, func, types)
			assert(types[1] == "4")
			filter = func
		end,
	},
}
dofile(arg[1])

local join = { guild_id = "1", channel_id = "10", self_mute = false }
assert(filter({ op = 4, data = join }) == false, "a voice join is held")
assert(confirmations[1].spec.title == "JOIN_TITLE:Lounge" and confirmations[1].spec.confirm == "JOIN")
confirmations[1].done(true)
assert(sent[1].op == 4 and sent[1].data == join, "accepting sends the join")
assert(filter({ op = 4, data = { guild_id = "1", channel_id = "10", self_mute = true } }) == nil, "muting in the same channel passes")
assert(filter({ op = 4, data = { guild_id = "1" } }) == nil, "leaving passes")

assert(filter({ op = 4, data = { channel_id = "20", self_video = true } }) == false, "a call is held")
assert(confirmations[2].spec.title == "CALL_VIDEO_TITLE:Ada, bob" and confirmations[2].spec.confirm == "CALL")
confirmations[2].done(false)
assert(#sent == 1, "declining sends nothing")

values.calls = false
assert(filter({ op = 4, data = { channel_id = "20" } }) == nil, "calls pass when switched off")
values.voiceChannels = false
assert(filter({ op = 4, data = { guild_id = "1", channel_id = "30" } }) == nil, "voice joins pass when switched off")
print("call-join-confirmation ok")
