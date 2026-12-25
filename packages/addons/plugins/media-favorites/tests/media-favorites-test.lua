local requests, toasts, inserts, messages = {}, {}, {}, {}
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
		request = fn(options, callback)
			requests[#requests + 1] = { options = options, callback = callback }
		end,
	},
	json = {
		decode = |value| -> value,
	},
	base64 = {
		decode = |value| -> value,
		encode = |value| -> value,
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

assert(inserts.build() == nil and #requests == 0)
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
assert(requests[1].options.path == "/users/@me/settings-proto/2")
requests[1].callback({ ok = true, body = { settings = "OLD" } })
local patch = requests[2].options
assert(patch.method == "PATCH" and patch.body.settings:sub(1, 3) == "OLD")
local appended = patch.body.settings:sub(4)
local expected_favorite = "\8\1" .. "\18\15https://p/x.png" .. "\24\2" .. "\32\3" .. "\40\172\2"
local expected_entry = $"\10\15https://a/x.png\18{string.char(#expected_favorite)}{expected_favorite}"
local expected = $"\18{string.char(#expected_entry + 2)}\10{string.char(#expected_entry)}{expected_entry}"
assert(appended == expected)
requests[2].callback({ ok = true })
assert(toasts[1] == "ADDED")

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
