local settings, toasts, inserts, messages = {}, {}, {}, {}
local saved = true
local last = { channel_id = "10", message_id = "20" }

astral = {
	i18n = {
		t = |key| -> key,
	},
	ui = {
		last_message = || -> last,
		insert = fn(_, build, press)
			inserts.build, inserts.press = build, press
		end,
	},
	discord = {
		fetch = |_, target| -> messages[target.message_id],
		change_synced_settings = fn(group, change, callback)
			assert(group == "frecency")
			change(settings)
			callback(saved and settings or nil, not saved and "changed" or nil)
		end,
	},
	toasts = {
		success = fn(text)
			toasts[#toasts + 1] = text
		end,
		error = fn(text)
			toasts[#toasts + 1] = text
		end,
	},
	time = {
		now_ms = || -> 1000 * 300,
	},
	InsertNodeType = { View = "view", Image = "image" },
	InsertPosition = { Start = "start" },
}
dofile(arg[1])

assert(inserts.build() == nil)
messages["20"] = {
	id = "20",
	attachments = {
		{
			content_type = "image/png",
			url = "https://a/x.png",
			proxy_url = "https://p/x.png",
			width = 2,
			height = 3,
		},
	},
}
local star = inserts.build()
assert(star and star.action == "favorite")

inserts.press()
local added = settings.favorite_gifs.gifs["https://a/x.png"]
assert(added.format == 1 and added.src == "https://p/x.png" and added.width == 2 and added.height == 3 and added.order == 300)
assert(toasts[1] == "ADDED")
saved = false
inserts.press()
assert(toasts[2] == "FAILED")

last = { channel_id = "10", message_id = "21" }
messages["21"] = { id = "21", embeds = { { type = "gifv" } } }
assert(inserts.build() == nil)

last = { channel_id = "10", message_id = "22" }
messages["22"] = { id = "22", embeds = { { type = "rich", image = { url = "https://m/x.gif?ex=1" } } } }
assert(inserts.build() == nil)

last = { channel_id = "10", message_id = "23" }
messages["23"] = false
assert(inserts.build() == nil)
print("media-favorites ok")
