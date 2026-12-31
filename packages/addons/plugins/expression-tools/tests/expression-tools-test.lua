local inserts, patches, presses = {}, {}, {}
local copied, toasts, opened, offered, sheet_spec, sheet_handler = nil, {}, nil, nil, nil, nil
local offers_supported = true
local timers = {}
local sheet_changed
local shows_settings = false
local requests, last_press, refreshes = {}, nil, 0
local settings = { favorite_stickers = { sticker_ids = { "111", "222" } } }
local answer_settings
local fn run()
	local pending = timers
	timers = {}
	for _, func in ipairs(pending) do
		func()
	end
end
local fn later(task)
	timers[#timers + 1] = || -> assert(coroutine.resume(task))
end
local fn start(func, ...)
	coroutine.wrap(func)(...)
end
local fn wait_for(wanted)
	local check = type(wanted) == "function" and wanted or || -> shows_settings
	local task = coroutine.running()
	for _ = 1, 2 do
		local found = check()
		if found then
			return found
		end
		later(task)
		coroutine.yield()
	end
	return check()
end
astral = {
	async = start,
	sleep = fn()
		later(coroutine.running())
		coroutine.yield()
	end,
	Event = { SheetChange = "sheet.change" },
	events = {
		on = fn(_, func)
			sheet_changed = func
		end,
	},
	i18n = {
		t = |key| -> key,
		compare = |left, right| -> left:lower() < right:lower() and -1 or 1,
		fold = |text| -> text:lower(),
	},
	base64 = {
		decode = fn(text)
			if text:sub(1, 2) == "B:" then
				return text:sub(3)
			end
			return text == "UE5H" and "PNG" or nil
		end,
		encode = |text| -> $"B:{text}",
	},
	net = {
		request = fn(options, callback)
			assert(options.url:find("cdn.discordapp.com/emojis/42.png", 1, true) or options.url == "https://media.discordapp.net/stickers/333.png?size=320")
			callback({ status = 200, body = "", body_base64 = "UE5H" })
		end,
	},
	media = {
		offer_pick = fn(bytes, name)
			offered = { bytes = bytes, name = name }
			return offers_supported
		end,
	},
	json = {
		decode = |text| -> { settings = text, name = text, format_type = 1 },
	},
	log = fn() end,
	discord = {
		synced_settings = fn(_, callback)
			answer_settings = || -> callback(settings)
		end,
		change_synced_settings = fn(_, change, callback)
			change(settings)
			callback(settings)
		end,
		request = fn(options, callback)
			requests[#requests + 1] = { options = options, callback = callback }
		end,
		emoji = |id| -> id == "42" and { id = "42", name = "wave", animated = false } or nil,
		me = || -> "1",
		guilds = || -> { { id = "7", name = "Zed" }, { id = "8", name = "Alpha" }, { id = "9", name = "None" } },
		permissions = |guild| -> ({ ["7"] = 1073741824, ["8"] = 8, ["9"] = 0 })[guild],
	},
	ui = {
		last_press = || -> last_press,
		refresh = fn()
			refreshes += 1
		end,
		insert = fn(selector, build, press)
			inserts[selector] = { build = build, press = press }
		end,
		patch = fn(selector, func)
			patches[selector] = func
		end,
		copy = fn(text)
			copied = text
			return true
		end,
		toast = fn(_, text)
			toasts[#toasts + 1] = text
		end,
		sheet = fn(spec, handler)
			sheet_spec, sheet_handler = spec, handler
			return {
				close = fn() end,
				update = fn(_, updated)
					sheet_spec = updated
				end,
			}
		end,
		dismiss = || -> true,
		wait_for = wait_for,
		open = fn(url)
			opened = url
			return true
		end,
		press = fn(id)
			presses[#presses + 1] = id
			return true
		end,
	},
}
dofile(arg[1])

local image, menu = inserts["image:https://cdn.discordapp.com/emojis/"], inserts["Copy Emoji Image Link^"]
assert(menu.build({}) == nil)
assert(patches["Copy Emoji Image Link"]() == nil)
image.build({ key = "42.webp?size=48&animated=true" })
assert(menu.build({}) == nil)
image.build({ key = "42.webp?size=160&animated=true" })
local rows = menu.build({})
assert(#rows == 6 and rows[2].action == "url" and rows[4].action == "markup" and rows[6].action == "clone")
assert(patches["Copy Emoji Image Link"]().radius == 0)

menu.press({}, "url")
assert(copied == "https://cdn.discordapp.com/emojis/42.png?size=128&quality=lossless" and toasts[#toasts] == "URL_COPIED")

menu.press({}, "markup")
assert(copied == "<:wave:42>" and toasts[#toasts] == "MARKUP_COPIED")

menu.press({}, "clone")
local fn names()
	local found = {}
	for _, item in ipairs(sheet_spec.items) do
		if item.type == astral.SheetItemType.Row then
			found[#found + 1] = item.items[1].text
		end
	end
	return found
end
local listed = names()
assert(#listed == 2 and listed[1] == "Alpha" and listed[2] == "Zed")
assert(sheet_spec.items[2].action == "name" and sheet_spec.items[2].value == "wave")
assert(sheet_spec.items[3].action == "search")
sheet_handler("search", "ze")
listed = names()
assert(#listed == 1 and listed[1] == "Zed", "the search filters servers")
sheet_handler("search", "nothing")
assert(#names() == 0 and sheet_spec.items[5].text == "NO_SERVERS_MATCH")
sheet_handler("search", "")
sheet_handler("name", " hello there ")
sheet_changed({ state = "open", node = 5 })
sheet_handler("guild:8")
assert(offered.bytes == "PNG" and offered.name == "hello_there.png", offered.name)
assert(opened == nil, "waits until the sheet is closed")
sheet_changed({ state = "close", node = 5 })
run()
assert(opened == "discord://-/guilds/8/settings/emoji")
shows_settings = true
run()
assert(#presses == 0, "lets the settings slide in")
run()
assert(presses[1] == "Upload Emoji" and #timers == 0, "then presses the upload button")
local fn answer(index, body)
	requests[index].callback({ ok = true, status = 200, body = body })
end
local favorite = inserts["sticker-view-more^"]
assert(favorite.build({}) == nil)
last_press = "message.sticker:333"
assert(favorite.build({})[1].children[1].text == "FAVORITE")
local count = #requests
assert(requests[count].options.path == "/stickers/333")
answer(count, "Big Wave!")
answer_settings()
assert(refreshes == 2)
local buttons = favorite.build({})
assert(#buttons == 3 and buttons[2].action == "url" and buttons[3].action == "clone", "stickers get Copy URL and Clone")
local beside_discord = inserts["sticker-favorite^"]
local tools = beside_discord.build({})
assert(#tools == 2 and tools[1].action == "url" and tools[2].position == astral.InsertPosition.End, "the tools follow Discord's own Favorite button")
favorite.press({}, "url")
assert(copied == "https://media.discordapp.net/stickers/333.png?size=320")
favorite.press({}, "clone")
sheet_handler("guild:7")
assert(offered.name == "Big_Wave.png", "sticker names become safe file names")
assert(opened == "discord://-/guilds/7/settings/stickers")
run()
assert(presses[#presses] == "Create Sticker")
offers_supported = false
favorite.press({}, "clone")
sheet_handler("guild:7")
assert(toasts[#toasts] == "STICKER_UPLOADS_UNAVAILABLE", "a device without picker offers says cloning is unavailable")
offers_supported = true
favorite.press({}, "favorite")
local fn saved_stickers()
	return table.concat(settings.favorite_stickers.sticker_ids, " ")
end
assert(saved_stickers() == "333 111 222")
assert(toasts[#toasts] == "ADDED_TO_FAVORITES" and favorite.build({})[1].children[1].text == "UNFAVORITE")
favorite.press({}, "favorite")
assert(saved_stickers() == "111 222")
last_press = nil
assert(beside_discord.build({}) == nil, "no pressed sticker, no tools")
print("expression-tools ok")
