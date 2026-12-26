package.path = arg[1]:match("^(.*)/[^/]+$") .. "/?.lua;" .. package.path
local gateway, transform, row_patch, row_insert
local sheets = {}
local values, stored, dispatched, actions = {}, {}, {}, {}
local cache = {
	["1"] = { id = "1", content = "hello", author = { id = "a" } },
	["2"] = { id = "2", content = "bot", author = { id = "b", bot = true } },
	["3"] = { id = "3", content = "first", author = { id = "a" } },
}
local strings = {
	MESSAGE_DELETED = "This message was deleted",
	EDITED_SUFFIX = " (edited)",
	DISMISS_MESSAGE = "Dismiss message",
	DELETED_ATTACHMENT_PREFIX = "(deleted) ",
}
local timers = {}
local saves, redraws = 0, {}
local rows, row_order, history, changes = {}, {}, nil, {}
local buttons = {}
astral = {
	log = fn() end,
	i18n = {
		t = |key| -> strings[key] or key,
	},
	time = {
		now_ms = || -> 1000,
		iso = || -> "now",
		after = fn(_, func)
			timers[#timers + 1] = func
		end,
	},
	settings = {
		get = fn(key, fallback)
			if values[key] == nil then
				return fallback
			end
			return values[key]
		end,
		section = fn()
			local section = {}
			for _, name in ipairs({ "switch", "text", "color" }) do
				section[name] = fn() end
			end
			fn section.button(_, key, _, press)
				buttons[key] = press
			end
			return section
		end,
		set = fn(key, value)
			values[key] = value
		end,
		on_change = fn(key, func)
			changes[key] = func
		end,
	},
	storage = {
		get = |key| -> stored[key],
		set = fn(key, value)
			stored[key] = value
		end,
	},
	json = {
		array = |list| -> list ?? {},
		encode = |value| -> value,
		decode = |value| -> value,
	},
	db = {
		exec = fn(sql, params)
			if sql:find("INSERT", 1, true) then
				saves += 1
				for _, row in ipairs(params[1]) do
					if not rows[row[1]] then
						row_order[#row_order + 1] = row[1]
					end
					rows[row[1]] = row[2]
				end
			elseif params then
				for _, id in ipairs(params[1]) do
					rows[id] = nil
				end
			elseif sql:find("DELETE", 1, true) then
				rows, row_order = {}, {}
			end
			return 1
		end,
		query = fn()
			local found = {}
			for _, id in ipairs(row_order) do
				found[#found + 1] = rows[id] and { id = id, entry = rows[id] } or nil
			end
			return found
		end,
	},
	net = {
		intercept = fn(spec)
			history = spec.response
		end,
	},
	events = {
		on = fn(_, func)
			gateway = func
		end,
	},
	discord = {
		me = || -> "me",
		message = |_, id| -> cache[id],
		channel_guild = || -> "g",
		raw_message = fn(_, id)
			local message = cache[id]
			return message and { id = message.id, content = message.content, author = message.author, flags = 4 } or nil
		end,
	},
	gateway = {
		dispatch = fn(kind, data)
			dispatched[#dispatched + 1] = { kind = kind, data = data }
			return true
		end,
	},
	ui = {
		text_transform = fn(func)
			transform = func
		end,
		refresh = fn(target)
			redraws[#redraws + 1] = target?.message or "everything"
		end,
		patch = fn(_, func)
			row_patch = func
		end,
		insert = fn(_, func)
			row_insert = func
		end,
		sheet = fn(spec, handler)
			local handle = { spec = spec, handler = handler }
			fn handle.update(_, next_spec)
				handle.spec = next_spec
			end
			fn handle.close() end
			sheets[#sheets + 1] = handle
			return handle
		end,
		message_action = fn(label, func, options)
			actions[#actions + 1] = { label = label, fn = func, when = options.when }
		end,
	},
}
astral.discord.guilds = || -> { { id = "201", name = "Guild One" } }
astral.discord.guild = |id| -> id == "201" and { name = "Guild One" } or nil
astral.discord.user = |id| -> id == "101" and { global_name = "Friend" } or nil
astral.discord.stored_scan = fn(name, prefix)
	if name == "relationships" then
		return { { key = "101", value = { id = "101", type = 1 } }, { key = "102", value = { id = "102", type = 2 } } }
	end
	if name == "channels" and prefix == "201" then
		return { { key = "201:301", value = { id = "301", name = "general", type = 0, position = 0 } } }
	end
	return {}
end
astral.discord.stored = fn() return nil end
astral.SheetItemType = { Row = "row", Text = "text", Column = "column", Buttons = "buttons" }
astral.ButtonStyle = { Danger = "danger" }
astral.SheetColor = { Muted = "muted" }
astral.InsertNodeType = { View = "view" }
astral.InsertPosition = { Start = "start" }
stored.log = { deleted = {}, edits = { ["40"] = { { text = "older", at = 1 } } }, attachments = {}, order = { "40" } }
dofile(arg[1])
assert(stored.log == nil and rows["40"].edits[1].text == "older", "the log of an older version moves over")
assert(gateway({ type = astral.DispatchType.MessageDelete, data = { channel_id = "c", id = "1" } }) == false)
assert(gateway({ type = astral.DispatchType.MessageDelete, data = { channel_id = "c", id = "2" } }) == nil)
local deleted = transform({ { text = "hello" } }, { message_id = "1" })
assert(deleted[1].color == 0xFFF23F43 and deleted[2].text == "\nThis message was deleted")
assert(#dispatched == 0)
gateway({ type = astral.DispatchType.MessageUpdate, data = { channel_id = "c", id = "3", content = "second" } })
local edited = transform({ { text = "second" } }, { message_id = "3" })
assert(
	edited[1].text == "first" and edited[1].strike and edited[2].text == " (edited)\n" and edited[3].text == "second"
)
values.editedText = "changed"
assert(transform({ { text = "second" } }, { message_id = "3" })[2].text == " changed\n")
values.editedText = nil
local bulk = gateway({ type = astral.DispatchType.MessageDeleteBulk, data = { channel_id = "c", ids = { "2", "3" } } })
assert(bulk.ids[1] == "2" and #bulk.ids == 1)
assert(redraws[#redraws] == "3")
assert(rows["1"].deleted and rows["1"].message.content == "hello")
assert(transform({ { text = "x" } }, { message_id = "9" }) == nil)
local dismiss = actions[1]
assert(
	dismiss.label == "Dismiss message" and dismiss.when({ message_id = "1" }) and not dismiss.when({ message_id = "9" })
)
assert(row_patch({ message_id = "1" }) == nil)
values.deletedHighlight = true
assert(row_patch({ message_id = "1" }).background == "#26F23F43")
assert(row_insert({ message_id = "1" }).background == "#F23F43" and row_insert({ message_id = "1" }).absolute)
values.deletedHighlight = nil
dismiss.fn({ message_id = "1", channel_id = "c" })
assert(dispatched[1].kind == astral.DispatchType.MessageDelete and dispatched[1].data.id == "1")
assert(gateway({ type = astral.DispatchType.MessageDelete, data = { channel_id = "c", id = "1" } }) == nil)
assert(transform({ { text = "hello" } }, { message_id = "1" }) == nil)
gateway({ type = astral.DispatchType.MessageCreate, data = { id = "50", channel_id = "c", content = "fresh", author = { id = "u" } } })
assert(gateway({ type = astral.DispatchType.MessageDelete, data = { channel_id = "c", id = "50" } }) == false)
assert(transform({ { text = "fresh" } }, { message_id = "50" })[1].color == 0xFFF23F43)
cache["60"] = {
	id = "60",
	content = "files",
	author = { id = "u" },
	attachments = {
		{ id = "f1", filename = "a.png", url = "https://cdn.discordapp.com/attachments/c/f1/a.png" },
		{ id = "f2", filename = "b.png" },
		{ id = "f3", filename = "clip.m4a", url = "https://audio-ssl.itunes.apple.com/clip.m4a" },
	},
}
gateway({
	type = astral.DispatchType.MessageUpdate,
	data = { channel_id = "c", id = "60", attachments = { { id = "f2", filename = "b.png" } } },
})
local files = transform({ { text = "files" } }, { message_id = "60" })
assert(files[2].text == "\n(deleted) a.png" and files[3] == nil)
values.ignoreUsers = "77"
gateway({ type = astral.DispatchType.MessageCreate, data = { id = "70", channel_id = "c", content = "skip", author = { id = "77" } } })
assert(gateway({ type = astral.DispatchType.MessageDelete, data = { channel_id = "c", id = "70" } }) == nil)
values.ignoreUsers = nil
gateway({ type = astral.DispatchType.ThreadDelete, data = { id = "t1", guild_id = "g", parent_id = "p", type = 11, name = "talk" } })
assert(stored.deleted_channels[1].name == "talk" and stored.deleted_channels[1].thread)
cache["80"] = { id = "80", content = "- first\n- second", author = { id = "u" } }
gateway({ type = astral.DispatchType.MessageUpdate, data = { channel_id = "c", id = "80", content = "- first\n- third" } })
assert(transform({ { text = "first" } }, { channel_id = "c", message_id = "80" }) == nil)
assert(rows["80"].edits[1].text == "- first\n- second")
values.ignoreUsers, values.ignoreGuilds, values.ignoreChannels = nil, nil, nil
local pickers = require("lib.ignore-pickers")
pickers.open_users()
local users = sheets[#sheets]
assert(#users.spec.items == 2 and users.spec.items[2].items[1].text == "Friend")
users.handler("toggle:#1")
assert(values.ignoreUsers == "101" and users.spec.items[2].items[2].text == "✓")
users.handler("toggle:#1")
assert(values.ignoreUsers == "")
pickers.open_guilds()
sheets[#sheets].handler("toggle:#1")
assert(values.ignoreGuilds == "201")
pickers.open_channels()
sheets[#sheets].handler("guild:#1")
local channels = sheets[#sheets]
assert(channels.spec.title == "Guild One" and channels.spec.items[1].items[1].text == "#general")
channels.handler("toggle:#1")
assert(values.ignoreChannels == "301")
for _, run in ipairs(timers) do
	run()
end
local before = #timers
for index = 1, 100 do
	gateway({ type = astral.DispatchType.MessageUpdate, data = { channel_id = "c", id = "3", content = "burst " .. index } })
end
assert(#timers - before == 1)
timers[#timers]()
gateway({ type = astral.DispatchType.MessageUpdate, data = { channel_id = "c", id = "3", content = "after" } })
assert(#timers - before == 2)
timers[#timers]()
saves, redraws = 0, {}
local waiting = #timers
for _, update in ipairs({
	{ channel_id = "c", id = "2", content = "a bot edits itself" },
	{ channel_id = "c", id = "3", embeds = { {} } },
	{ channel_id = "c", id = "3", content = "first" },
}) do
	gateway({ type = astral.DispatchType.MessageUpdate, data = update })
end
gateway({ type = astral.DispatchType.MessageDeleteBulk, data = { channel_id = "c", ids = { "2" } } })
assert(saves == 0 and #redraws == 0 and #timers == waiting)
gateway({ type = astral.DispatchType.MessageUpdate, data = { channel_id = "c", id = "3", content = "last" } })
timers[#timers]()
assert(saves == 1 and #redraws == 2 and redraws[1] == "3" and redraws[2] == "3")

local fn epoch(index)
	return tostring(1 << 40 | index)
end
local fn send(index, message)
	message.id, message.channel_id = epoch(index), "77"
	message.author ??= { id = "u", username = "sam", email = "hidden" }
	gateway({ type = astral.DispatchType.MessageCreate, data = message })
	gateway({ type = astral.DispatchType.MessageDelete, data = { channel_id = "77", id = message.id } })
end
send(15, { content = "gone", mentions = { { id = "5" } }, flags = 1 << 15 })
send(16, { content = "", attachments = { { id = "f", filename = "cat.png" } } })
send(17, { content = "only for you", flags = 1 << 6 })
send(5, { content = "long ago" })

local fn load_page(query, ...)
	local page = {}
	for _, index in ipairs({ ... }) do
		page[#page + 1] = { id = epoch(index) }
	end
	local answer = history(
		{ path = "/api/v9/channels/77/messages", url = $"https://discord.com/api/v9/channels/77/messages{query}" },
		{ status = 200, body = page }
	)
	local ids = {}
	for _, message in ipairs(answer?.body or {}) do
		ids[#ids + 1] = tostring(tonumber(message.id) - (1 << 40))
	end
	return table.concat(ids, " "), answer?.body
end
local ids, page = load_page("?limit=3", 20, 14, 10)
assert(ids == "20 16 15 14 10", ids)
assert(page[3].content == "gone" and page[3].flags == 0 and page[3].mentions[1].id == "5")
assert(page[3].author.username == "sam" and page[3].author.email == nil)
assert(page[2].content == "(deleted) cat.png" and #page[2].attachments == 0)
assert(page[2].timestamp:find("T") or page[2].timestamp == "now")
assert(load_page("?limit=50", 20, 14, 10) == "20 16 15 14 10 5", "a page that is not full reaches the start")
assert(load_page($"?limit=2&before={epoch(15)}", 14, 10) == "", "nothing was deleted between these")
assert(load_page($"?limit=2&before={epoch(10)}", 4) == "5 4")
assert(load_page($"?limit=2&after={epoch(14)}", 19, 18) == "19 18 16 15")
assert(load_page($"?limit=2&after={epoch(15)}") == "16")
assert(load_page($"?limit=50&around={epoch(12)}", 14, 10) == "")
assert(load_page("?limit=50", 16, 15, 14, 5) == "", "messages Discord still has are not doubled")

buttons.deletedMessages()
local listed = sheets[#sheets].spec.items
assert(listed[1].items[1].text == "sam" and listed[1].items[3].text == "long ago", "newest deletion first")
assert(listed[2].items[3].text == "(deleted) cat.png" and listed[3].items[3].text == "gone")

values.persistLog = false
changes.persistLog()
assert(next(rows) == nil, "turning the saved log off removes the saved texts")
assert(load_page("?limit=50", 14) == "16 15 14 5", "the open session still shows them")
values.persistLog = true
changes.persistLog()
assert(rows[epoch(15)].message.content == "gone")
dofile(arg[1])
assert(load_page("?limit=50", 14) == "16 15 14 5", "a restart keeps them")
astral.ui.toast = fn() end
sheets[#sheets].close = fn() end
buttons.clearLog()
assert(next(rows) == nil and load_page("?limit=50", 14) == "")
print("message-logger ok")
