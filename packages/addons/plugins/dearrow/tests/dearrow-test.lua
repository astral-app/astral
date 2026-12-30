local draw
local redrawn = {}
local changes = {}
local actions = {}
local requests = {}
local values = {}
local retry
local HASHES = { dQw4w9WgXcQ = "5ca1ab1e", otherVideo1 = "5ca1ff00", nothingHere = "deadbeef" }
local section = {}
section.choice = fn() end
section.switch = fn() end
astral = {
	log = fn() end,
	crypto = {
		sha256 = |id| -> HASHES[id],
	},
	settings = {
		get = fn(key, fallback)
			if values[key] == nil then
				return fallback
			end
			return values[key]
		end,
		section = || -> section,
		option = |value| -> value,
		on_change = fn(key, func)
			changes[key] = func
		end,
	},
	messages = {
		layer = fn(func)
			draw = func
			return {
				redraw = fn(_, messages)
					redrawn[#redrawn + 1] = messages or "all"
				end,
			}
		end,
	},
	net = {
		request = fn(options, done)
			requests[#requests + 1] = { options = options, done = done }
		end,
	},
	time = {
		after = fn(_, func)
			retry = func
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
	return draw(message, { channel_id = "1" })
end
local fn message(video)
	return {
		id = "9",
		channel_id = "1",
		embeds = {
			{
				title = "YOU WON'T BELIEVE THIS",
				url = "https://www.youtube.com/watch?v=" .. (video or "dQw4w9WgXcQ") .. "&t=1",
				provider = { name = "YouTube" },
				thumbnail = { url = "https://i.ytimg.com/vi/dQw4w9WgXcQ/hq.jpg" },
			},
		},
	}
end
assert(show(message()) == nil)
assert(#requests == 1 and requests[1].options.url:match("/api/branding/5ca1$"), "only the start of the hash is sent")
assert(not requests[1].options.url:find("dQw4w9WgXcQ", 1, true))
requests[1].done({ status = 503 })
assert(#redrawn == 0 and #requests == 1)
retry()
assert(#requests == 2)
requests[2].done({
	status = 200,
	json = {
		unknownClip = { titles = { { title = "Someone else's title", votes = 9 } }, thumbnails = {} },
		dQw4w9WgXcQ = {
			titles = { { title = "A >calm title", votes = 2 } },
			thumbnails = { { timestamp = 42.5, votes = 1 } },
		},
		otherVideo1 = { titles = { { title = "Another title", votes = 1 } }, thumbnails = {} },
	},
})
assert(#redrawn == 1 and redrawn[1][1] == "9")
local live = message()
assert(show(live) == live and live.embeds[1].title == "A calm title")
assert(live.embeds[1].thumbnail.url:find("time=42.5", 1, true))
assert(actions.SHOW_ORIGINAL_EMBED.when({ message_id = "9" }))
actions.SHOW_ORIGINAL_EMBED.fn({ message_id = "9" })
assert(redrawn[2] == "9" and show(message()) == nil)
assert(actions.DEARROW_EMBED.when({ message_id = "9" }))
assert(not actions.DEARROW_EMBED.when({ message_id = "8" }))
actions.DEARROW_EMBED.fn({ message_id = "9" })
values.replace = "titles"
changes.replace()
assert(redrawn[4] == "all")
local titled = show(message())
assert(titled.embeds[1].title == "A calm title" and titled.embeds[1].thumbnail.url:find("ytimg", 1, true))
assert(show(message("otherVideo1")).embeds[1].title == "Another title" and #requests == 2, "one answer covers its other videos")
assert(show(message("nothingHere")) == nil and requests[3].options.url:match("/dead$"))
requests[3].done({ status = 404 })
assert(show(message("nothingHere")) == nil and #requests == 3, "an empty answer is remembered")
print("dearrow ok")
