local handlers = {}
local now = 1000
local values = {}
astral = {
	Event = { MessageCreate = "message.create", Gateway = "gateway", SoundPlay = "sound.play" },
	DispatchType = { MessageCreate = "MESSAGE_CREATE", MessageAck = "MESSAGE_ACK" },
	i18n = { t = |key| -> key },
	settings = {
		get = fn(key, fallback)
			if values[key] == nil then
				return fallback
			end
			return values[key]
		end,
		option = |value, title| -> { value = value, title = title },
		section = fn()
			return { switch = fn() end, choice = fn() end }
		end,
	},
	time = { now_ms = || -> now },
	events = {
		on = fn(name, func)
			handlers[name] = func
		end,
	},
}
dofile(arg[1])

local fn dm(id, channel, extra)
	local message = { message_id = id, channel_id = channel or "dm", direct = true }
	for key, value in pairs(extra or {}) do
		message[key] = value
	end
	handlers["message.create"](message)
end

local fn plays(sound)
	return handlers["sound.play"]({ sound = sound or "message1" }) ~= false
end

local fn gateway(kind, data)
	handlers.gateway({ type = kind, data = data })
end

dm("100")
assert(plays(), "the first unread DM message pings")
dm("101")
assert(not plays(), "later unread messages stay silent")
assert(plays("call_ringing"), "other sounds are untouched")

gateway("MESSAGE_ACK", { channel_id = "dm", message_id = "101" })
dm("102")
assert(plays(), "reading the DM lets the next message ping")

dm("103")
assert(not plays())
dm("104", "dm", { from_me = true })
dm("105")
assert(plays(), "replying counts as reading")

dm("106", "other", { open = true })
assert(plays(), "a message in the open DM never waits")

values.allow_mentions = true
dm("107")
dm("108", "dm", { mentioned = true })
assert(plays(), "allowed mentions always ping")
values.allow_mentions = false

values.channel_to_affect = "user_dm"
gateway("MESSAGE_CREATE", { channel_id = "group", channel_type = 3 })
dm("200", "group")
dm("201", "group")
assert(plays(), "group DMs are left alone when only user DMs are affected")
values.channel_to_affect = "both_dms"
dm("202", "group")
assert(not plays())

values.allow_everyone = true
dm("203", "group", { everyone = true })
assert(plays(), "allowed @everyone pings")

dm("300", "late")
now = now + 20000
dm("301", "late")
now = now + 20000
assert(plays(), "a sound long after the last message is not limited")

handlers["message.create"]({ message_id = "400", channel_id = "server", direct = false })
assert(plays())

print("one-ping-per-dm tests passed")
