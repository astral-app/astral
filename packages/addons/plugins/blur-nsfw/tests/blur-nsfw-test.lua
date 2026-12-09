local gateway
local intercepts = {}
local values = {}
local section = {}
section.switch = fn() end
astral = {
	log = fn() end,
	Event = { Gateway = "gateway" },
	settings = {
		get = fn(key, fallback)
			if values[key] == nil then
				return fallback
			end
			return values[key]
		end,
		section = || -> section,
	},
	events = {
		on = fn(_, func)
			gateway = func
		end,
	},
	net = {
		intercept = fn(definition)
			intercepts[#intercepts + 1] = definition
		end,
	},
	json = {
		decode = |text| -> load($"return {text}")(),
		encode = |value| -> value,
	},
	i18n = {
		t = |key| -> key,
	},
}
dofile(arg[1])
gateway({
	type = astral.DispatchType.GuildCreate,
	data = { channels = { { id = "1", nsfw = true }, { id = "2" } }, threads = { { id = "3", parent_id = "1" } } },
})
local message = { channel_id = "1", attachments = { { filename = "cat.png", flags = 2 } } }
assert(gateway({ type = astral.DispatchType.MessageCreate, data = message }) == message)
assert(message.attachments[1].flags == 10 and message.attachments[1].filename == "SPOILER_cat.png")
assert(gateway({ type = astral.DispatchType.MessageCreate, data = message }) == nil)
assert(
	gateway({ type = astral.DispatchType.MessageCreate, data = { channel_id = "2", attachments = { { filename = "a.png" } } } }) == nil
)
local thread = { channel_id = "3", attachments = { { filename = "b.png" } } }
assert(gateway({ type = astral.DispatchType.MessageCreate, data = thread }) == thread)
local history = intercepts[2].response(
	{ path = "/api/v9/channels/1/messages" },
	{ status = 200, body = '{{attachments = {{filename = "x.gif"}}}}' }
)
assert(history.body[1].attachments[1].filename == "SPOILER_x.gif")
gateway({ type = astral.DispatchType.ChannelUpdate, data = { id = "1", nsfw = false } })
assert(
	gateway({ type = astral.DispatchType.MessageCreate, data = { channel_id = "1", attachments = { { filename = "c.png" } } } }) == nil
)
values.attachments = false
gateway({ type = astral.DispatchType.ChannelUpdate, data = { id = "1", nsfw = true } })
assert(
	gateway({ type = astral.DispatchType.MessageCreate, data = { channel_id = "1", attachments = { { filename = "d.png" } } } }) == nil
)
local linked = {
	channel_id = "1",
	content = "look https://a.example/cat and https://b.example/text",
	embeds = { { url = "https://a.example/cat", image = { url = "x" } }, { url = "https://b.example/text" } },
}
assert(gateway({ type = astral.DispatchType.MessageCreate, data = linked }) == linked, "media embeds are blurred with attachments off")
assert(linked.content == "look ||https://a.example/cat|| and https://b.example/text", "only embeds with media are spoiled")
assert(gateway({ type = astral.DispatchType.MessageCreate, data = linked }) == nil, "an already spoiled link stays as it is")
local forwarded = {
	channel_id = "1",
	message_snapshots = { { message = { content = "https://c.example", embeds = { { url = "https://c.example", video = {} } } } } },
}
assert(gateway({ type = astral.DispatchType.MessageCreate, data = forwarded }) == forwarded)
assert(forwarded.message_snapshots[1].message.content == "||https://c.example||", "forwarded embeds are blurred")
values.embeds = false
local plain = { channel_id = "1", content = "https://d.example", embeds = { { url = "https://d.example", thumbnail = {} } } }
assert(gateway({ type = astral.DispatchType.MessageCreate, data = plain }) == nil and plain.content == "https://d.example")
print("blur-nsfw ok")
