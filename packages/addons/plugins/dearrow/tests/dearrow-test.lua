local receive
local intercepts = {}
local actions = {}
local dispatched = {}
local requests = {}
local values = {}
local retry
local section = {}
section.choice = fn() end
section.switch = fn() end
astral = {
	log = fn() end,
	settings = {
		get = fn(key, fallback)
			if values[key] == nil then
				return fallback
			end
			return values[key]
		end,
		section = || -> section,
		option = |value| -> value,
	},
	messages = {
		hook = fn(hooks)
			receive = hooks.receive
		end,
	},
	net = {
		intercept = fn(definition)
			intercepts[#intercepts + 1] = definition
		end,
		request = fn(options, done)
			requests[#requests + 1] = { options = options, done = done }
		end,
	},
	time = {
		after = fn(_, func)
			retry = func
		end,
	},
	gateway = {
		dispatch = fn(kind, data)
			dispatched[#dispatched + 1] = { kind = kind, data = data }
		end,
	},
	ui = {
		message_action = fn(label, func, options)
			actions[label] = { fn = func, when = options.when }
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
local fn show(message)
	return receive(message, { channel_id = "1" })
end
local fn message()
	return {
		id = "9",
		channel_id = "1",
		embeds = {
			{
				title = "YOU WON'T BELIEVE THIS",
				url = "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=1",
				provider = { name = "YouTube" },
				thumbnail = { url = "https://i.ytimg.com/vi/dQw4w9WgXcQ/hq.jpg" },
			},
		},
	}
end
assert(show(message()) == nil)
assert(#requests == 1 and requests[1].options.url:find("videoID=dQw4w9WgXcQ", 1, true))
requests[1].done({ status = 503 })
assert(#dispatched == 0 and #requests == 1)
retry()
assert(#requests == 2)
requests[2].done({
	status = 200,
	json = { titles = { { title = "A >calm title", votes = 2 } }, thumbnails = { { timestamp = 42.5, votes = 1 } } },
})
local update = dispatched[1]
assert(update.kind == astral.DispatchType.MessageUpdate and update.data.embeds[1].title == "A calm title")
assert(update.data.embeds[1].thumbnail.url:find("time=42.5", 1, true))
assert(show(update.data) == update.data and update.data.astral_dearrow == nil)
local live = message()
assert(show(live) == live and live.embeds[1].title == "A calm title")
assert(actions.SHOW_ORIGINAL_EMBED.when({ message_id = "9" }))
actions.SHOW_ORIGINAL_EMBED.fn({ message_id = "9" })
assert(dispatched[2].data.embeds[1].title == "YOU WON'T BELIEVE THIS")
assert(actions.DEARROW_EMBED.when({ message_id = "9" }))
values.replace = "titles"
actions.DEARROW_EMBED.fn({ message_id = "9" })
assert(
	dispatched[3].data.embeds[1].title == "A calm title"
		and dispatched[3].data.embeds[1].thumbnail.url:find("ytimg", 1, true)
)
print("dearrow ok")
