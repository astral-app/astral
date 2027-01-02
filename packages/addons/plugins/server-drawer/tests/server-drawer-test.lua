local settings, listeners, timers, requests = {}, {}, {}, {}
local stored, kept = {}, {}
local sent, moves, toasts, opened, patches, dispatched = {}, {}, {}, {}, {}, {}
local tree, press, updates, menu
local clock = 1000
local changes = 0
local is_refused = false
local rail = {}

local guilds = {
	{ id = "1", name = "Anna's place" },
	{ id = "2", name = "Birds", icon = "a_moving" },
	{ id = "3", name = "Cats" },
	{ id = "4", name = "Dogs" },
	{ id = "5", name = "New one" },
}
local messages = {
	{ id = "70", type = 1, recipient_ids = { "9" } },
	{ id = "80", type = 3, name = "Trip", recipient_ids = {} },
	{ id = "90", type = 1, recipient_ids = { "8" }, is_spam = true },
}
local states = {
	["11"] = { unread = true, mention_count = 120, last_message_id = "500" },
	["21"] = { unread = true, mention_count = 0, last_message_id = "501" },
	["70"] = { unread = false, mention_count = 0, last_message_id = "400" },
	["80"] = { unread = true, mention_count = 2, last_message_id = "1000" },
}
local synced = {
	guild_folders = {
		folders = {
			{ guild_ids = { "1" } },
			{ id = { value = 42 }, name = { value = "Pets" }, guild_ids = { "3", "4" } },
			{ guild_ids = { "2" } },
		},
	},
}

local fn section()
	return {
		switch = fn(_, key, _title, default)
			settings[key] = default
		end,
	}
end

local fn live(rows)
	return {
		all = || -> rows,
		get = fn(_, id)
			for rows as row do
				if row.id == id then
					return row
				end
			end
			return nil
		end,
	}
end

local fn find(node, test)
	if test(node) then
		return node
	end
	for _, child in node.children or {} do
		local found = find(child, test)
		if found then
			return found
		end
	end
	return nil
end

local fn keyed(key)
	return find(tree, |node| -> node.key == key)
end

local fn says(text)
	return find(tree, |node| -> node.text == text) != nil
end

local fn run_timers()
	for _ = 1, 20 do
		local due = timers
		timers = {}
		if #due == 0 then
			return
		end
		for due as timer do
			if not timer.is_cancelled then
				clock += timer.delay
				timer.run()
			end
		end
	end
end

local region = {
	update = fn(_, drawn)
		tree = drawn
		updates += 1
	end,
	node = |_, key| -> keyed(key) and key or nil,
}

astral = {
	i18n = {
		t = |key, values| -> values?.count and $"{key} {values.count}" or key,
		fold = string.lower,
	},
	InsertNodeType = { View = "view", Text = "text", Image = "image", Input = "input", Native = "native" },
	LiveSource = { Servers = "guilds", PrivateChannels = "private_channels" },
	Justify = { Center = "center" },
	Align = { Center = "center", Start = "start" },
	PatchNodeType = { View = "view" },
	Event = { Gateway = "gateway", AppearanceChange = "appearance", MessagesVisible = "visible", ScreenChange = "screen" },
	DispatchType = { MessageCreate = "message", MessageAck = "ack", UserSettingsProtoUpdate = "PROTO", Ready = "signed in" },
	settings = { values = settings, section = section, on_change = fn() end },
	storage = {
		get = fn(key, default)
			if stored[key] == nil then
				return default
			end
			return stored[key]
		end,
		set = fn(key, value)
			stored[key] = value
		end,
		account = {
			get = |key| -> kept[key],
			set = fn(key, value)
				kept[key] = value
			end,
		},
	},
	live = |options| -> live(options.from == astral.LiveSource.Servers and guilds or messages),
	names = {
		make = |...| -> table.concat({ ... }, "|"),
		read = fn(action, name)
			local parts = action:split("|")
			if parts[1] != name then
				return nil
			end
			return parts[2], parts[3]
		end,
	},
	text = { truncate = |text, count| -> text:sub(1, count) },
	time = {
		now_ms = || -> clock,
		after = fn(delay, callback)
			local timer = { delay = delay, run = callback }
			timers[#timers + 1] = timer
			return timer
		end,
		cancel = fn(timer)
			timer.is_cancelled = true
		end,
	},
	task = { yield = fn() end },
	sleep = fn() end,
	async = |work| -> work(),
	await = fn(work, ...)
		local answer
		work(..., fn(response)
			answer = response
		end)
		return answer
	end,
	gateway = {
		dispatch = fn(kind, data)
			dispatched[#dispatched + 1] = { kind = kind, data = data }
		end,
	},
	toasts = {
		error = fn(text)
			toasts[#toasts + 1] = text
		end,
	},
	events = {
		on = fn(event, callback, kinds)
			for kinds or { event } as kind do
				listeners[kind] = callback
			end
		end,
	},
	discord = {
		image_url = |_, picture| -> picture.icon and $"https://cdn/{picture.icon}" or nil,
		avatar_url = |user| -> $"https://cdn/{user.id}",
		user = |id| -> id == "9" and { id = id, username = "zoe", global_name = "Zoe" } or nil,
		nickname = |id| -> id == "9" and "Zed" or nil,
		read_state = |id| -> states[id],
		muted = || -> false,
		channel_guild = |id| -> ({ ["11"] = "1", ["21"] = "2" })[id],
		stored = || -> nil,
		stored_scan = fn(_, id)
			return ({
				["1"] = { { key = "1:11", value = { id = "11", type = 0, position = 1 } } },
				["2"] = { { key = "2:21", value = { id = "21", type = 0, position = 1 } } },
			})[id] or {}
		end,
		request = fn(options, callback)
			requests[#requests + 1] = options
			callback({ ok = true, json = {} })
		end,
		synced_settings = |_, callback| -> callback(synced),
		change_synced_settings = fn(_, change, callback)
			if is_refused then
				return callback(nil, "refused")
			end
			if change(synced) then
				changes += 1
			end
			callback(synced)
		end,
	},
	ui = {
		screen = || -> { width = 402, height = 874, insets = { top = 62, bottom = 34 } },
		theme = || -> { scheme = "dark", tokens = setmetatable({}, { __index = || -> 0xFF112233 }) },
		haptic = fn() end,
		patch = fn(selector, patcher)
			local key = type(selector) == "table" and $"{selector.id} {selector.path}" or selector
			patches[key] = patcher
			return {
				remove = fn()
					patches[key] = nil
				end,
			}
		end,
		region = fn(anchor, drawn, options)
			if anchor == "main-screen" then
				menu = drawn
				return {
					node = || -> "focus",
					remove = fn()
						menu = nil
					end,
				}
			end
			tree, press, updates = drawn, options.on_press, 0
			return region
		end,
		animate = fn(node, values)
			moves[node] = values
			return true
		end,
		order_rows = fn() end,
		node = |id| -> rail[id],
		send_event = fn(target, event, payload)
			sent[#sent + 1] = { target = target, event = event, payload = payload }
			return true
		end,
		open_channel = fn(id)
			opened[#opened + 1] = id
			return true
		end,
		press = || -> true,
		wait_for = || -> nil,
	},
}

rail = {
	row = { id = "row", parent = "list" },
	list = { id = "list", children = { "row", "one", "two", "add" } },
	one = { id = "one", identifier = "navigation.server:1" },
	two = { id = "two", identifier = "navigation.server:2" },
	add = { id = "add", identifier = "navigation.add_server" },
}

dofile(arg[1])
patches["navigation.messages"]({ node = "row" })
patches["home-shell"]({ node = "home" })
run_timers()

-- The dock has the first servers, those without a place on top, and what waits in them.
assert(keyed("dock:5") and keyed("dock:1") and keyed("dock:42") and keyed("dock:2"))
assert(keyed("dock:5").margin[1] < keyed("dock:1").margin[1] and keyed("dock:42").margin[1] < keyed("dock:2").margin[1])
assert(says("99+"))
assert(keyed("dock:1").label == "Anna's place, MENTIONS 120")
assert(moves.panel.translate_y == 0 and moves.dock.opacity == 1 and moves.drawer.opacity == 0)
assert(patches["navigation.messages ^^^^"].hidden)

-- DMs have the newest first, take nicknames and leave spam out.
assert(says("Zed") and says("Trip") and not keyed("dms:90"))
assert(keyed("dms:80").margin[1] < keyed("dms:70").margin[1])

-- Opening fades the dock out, and keeps Discord's own swipe away meanwhile.
press("expand")
assert(moves.panel.translate_y < 0 and moves.dock.opacity == 0 and moves.drawer.opacity == 1)

-- A server opens through Discord's own row, and the drawer closes.
press("open|guild|2")
assert(sent[#sent].target == "list" and sent[#sent].event == "rowPress" and sent[#sent].payload.index == 2)
assert(moves.panel.translate_y == 0)

-- Holding a server blurs the rest and offers what Discord's own menu does.
local fn offers(key)
	return find(menu, |node| -> node.text == key) != nil
end
press("menu|guild|1")
assert(find(menu, |node| -> node.props?.blur != nil) and offers("Anna's place"))
assert(offers("MARK_READ") and offers("NOTIFICATIONS") and offers("MORE_OPTIONS") and not offers("FOLDER_SETTINGS"))
press("unfocus")
run_timers()
assert(menu == nil)
press("menu|guild|1")
press("act|mark-as-read|1")
run_timers()
assert(sent[#sent].target == "navigation.server:1" and sent[#sent].event == "accessibilityAction")
assert(menu == nil)

-- Searching looks into folders, and unread servers can be shown alone.
press("expand")
press("search", "CAT")
assert(keyed("servers:3") and not keyed("servers:1") and not keyed("servers:42"))
press("search", "nothing")
assert(says("NO_MATCHES"))
press("search", "")
press("filter|unread")
assert(keyed("servers:1") and keyed("servers:2") and not keyed("servers:5"))
press("filter|all")

-- A swipe turns the page, and does not open what the finger lifts from.
local fn swipe(from, to)
	press("pages", { { finger = 1, phase = "down", x = from, y = 200, time = 0 } })
	press("pages", { { finger = 1, phase = "move", x = to, y = 202, time = 200 }, { finger = 1, phase = "up", x = to, y = 202, time = 210 } })
	local width = keyed("pager").width
	press("turned", { offset = to < from and width * 0.6 or 0, viewport = width, content = width * 2, done = false })
	press("turned", { offset = to < from and width - 1 or 1, viewport = width, content = width * 2, done = false })
	press("turned", { offset = to < from and width or 0, viewport = width, content = width * 2, done = false })
end
local fn shows(name)
	return keyed($"page:{name}").props.reveal != nil
end
assert(shows("servers") and not shows("dms"))
local seen_turn = keyed("page:servers").props.reveal.seq
swipe(320, 80)
assert(shows("dms") and not shows("servers") and stored.session.view == "dms")
assert(keyed("page:dms").props.reveal.seq == seen_turn)
press("open|dm|80")
assert(#opened == 0)
clock += 1000
press("open|dm|80")
assert(opened[1] == "80")

-- A finger going down from the top of a list closes the drawer and opens nothing. Further down, it scrolls.
local fn pull_list(down)
	press("pages", { { finger = 1, phase = "down", x = 100, y = 200, time = 0 } })
	press("pages", { { finger = 1, phase = "move", x = 100, y = 200 + down / 10, time = 50 } })
	press("pages", { { finger = 1, phase = "move", x = 100, y = 200 + down, time = 400 } })
	local panel, is_locked = moves.panel.translate_y, keyed("list:dms:grid").props.scrollLocked
	press("pages", { { finger = 1, phase = "up", x = 100, y = 200 + down, time = 600 } })
	return panel, is_locked
end
press("expand")
local open_at = moves.panel.translate_y
local panel, is_locked = pull_list(100)
assert(panel > open_at and panel < 0 and is_locked)
assert(moves.panel.translate_y == open_at and not keyed("list:dms:grid").props.scrollLocked)
press("open|dm|80")
assert(#opened == 1)
pull_list(500)
assert(moves.panel.translate_y == 0)
press("expand")
press("scrolled|dms", { offset = 120, viewport = 500, content = 900, done = true })
assert(stored.session.offsets.dms == 120)
panel, is_locked = pull_list(500)
assert(panel == open_at and not is_locked and moves.panel.translate_y == open_at)

-- A list is put back where it was left, as far as it goes that low, but not where a search left it.
press("search", "zed")
press("scrolled|dms", { offset = 7, viewport = 500, content = 900, done = true })
assert(stored.session.offsets.dms == 120)
press("search", "")
for id = 100, 160 do
	messages[#messages + 1] = { id = tostring(id), type = 3, name = tostring(id), recipient_ids = {} }
end
press("grip")
local seen_before = keyed("left_at").props.reveal.seq
press("expand")
local fn left_at()
	return find(keyed("list:dms:grid"), |node| -> node.key == "left_at")
end
assert(left_at().margin[2] == 120 and left_at().props.reveal.seq > seen_before)
while #messages > 3 do
	table.remove(messages)
end
press("scrolled|dms", { offset = 0, viewport = 500, content = 900, done = true })
press("grip")
press("expand")
assert(left_at().margin[2] == 0)
press("grip")
clock += 1000

-- The layout of DMs is their own.
press("expand")
press("layout")
assert(stored.dmLayout == "list" and stored.layout == nil)
press("layout")
swipe(80, 320)
assert(shows("servers") and stored.session.view == "servers")
press("view|dms")
assert(shows("dms") and keyed("page:dms").props.reveal.seq > seen_turn and keyed("page:dms").props.reveal.animated)
press("turned", { offset = 300, viewport = 370, content = 740, done = false })
press("turned", { offset = 370, viewport = 370, content = 740, done = false })
press("view|servers")
press("turned", { offset = 369, viewport = 370, content = 740, done = false })
assert(shows("servers"), "the page it leaves does not come back")
press("turned", { offset = 0, viewport = 370, content = 740, done = false })

-- Holding an item and moving it.
local fn drag_by(scope, id, across, down, waits)
	local name = $"drag|{scope}|{id}"
	local start = keyed($"{scope}:{id}").margin
	local fn finger(is_done)
		return { x = 16 + start[1] + 32 + across, y = 300 + start[2] + down, across = across, offset = down, done = is_done }
	end
	press(name, { done = false })
	press(name, finger(false))
	assert(keyed("preview"))
	if waits then
		run_timers()
	end
	press(name, finger(true))
	run_timers()
	assert(not keyed("preview"))
end
local step = keyed("servers:1").margin[1] - keyed("servers:5").margin[1]

local fn order()
	local found = {}
	for synced.guild_folders.folders as entry do
		found[#found + 1] = (entry.id and "+" or "") .. table.concat(entry.guild_ids, ",")
	end
	return table.concat(found, " ")
end

-- Past the middle of the next one: they change places. Discord gets the server it had no place for too.
drag_by("servers", "5", step + 30, 0)
assert(order() == "1 5 +3,4 2", order())
assert(changes == 1)

-- Resting on a folder puts the server in it, and on a server makes a folder.
drag_by("servers", "5", step, 0, true)
assert(order() == "1 +3,4,5 2", order())
drag_by("servers", "1", step * 2, 0, true)
assert(order() == "+3,4,5 +2,1", order())

-- In a folder: its name, and a way out.
press("open|folder|42")
assert(keyed("42:3") and not keyed("servers:42") and says("Pets"))
press("renaming")
press("rename", "  Animals ")
run_timers()
assert(synced.guild_folders.folders[1].name == "Animals")
press("drag|42|5", { done = false })
press("drag|42|5", { x = 201, y = 728, across = 40, offset = 300, done = false })
assert(keyed("exit"))
press("drag|42|5", { x = 201, y = 728, across = 40, offset = 300, done = true })
run_timers()
assert(order() == "+3,4 5 +2,1", order())
press("back")
assert(keyed("servers:42") and stored.session.folder == nil)

-- When Discord refuses, everything goes back.
is_refused = true
drag_by("servers", "42", step + 30, 0)
assert(toasts[#toasts] == "MOVE_FAILED" and order() == "+3,4 5 +2,1")
assert(keyed("servers:42").margin[1] < keyed("servers:5").margin[1])
is_refused = false

-- DMs keep the order they are given, on this account.
press("view|dms")
drag_by("dms", "80", step + 30, 0)
assert(table.concat(kept.dmOrder, " ") == "70 80")

-- Fingers on the dock: a pull up opens, a pull down marks as read once it is turned on.
press("grip")
local fn pull(down)
	press("dock", { { finger = 1, phase = "down", x = 100, y = 20, time = 0 } })
	press("dock", { { finger = 1, phase = "move", x = 100, y = 20 + down / 10, time = 50 } })
	press("dock", { { finger = 1, phase = "move", x = 100, y = 20 + down, time = 400 } })
	press("dock", { { finger = 1, phase = "up", x = 100, y = 20 + down, time = 600 } })
end
pull(-500)
assert(moves.panel.translate_y < 0)
press("grip")
local asked = #requests
pull(200)
assert(#requests == asked and moves.panel.translate_y == 0)
settings.pullToMarkRead = true
pull(200)
assert(requests[#requests].path == "/read-states/ack-bulk" and #requests[#requests].body.read_states == 3)
assert(#dispatched == 3)

-- More servers than the dock has room for come round.
for { "6", "7", "8" } as id do
	guilds[#guilds + 1] = { id = id, name = id }
end
settings.carousel = true
listeners.appearance()
run_timers()
press("dock", { { finger = 1, phase = "down", x = 200, y = 40, time = 0 } })
press("dock", { { finger = 1, phase = "move", x = 180, y = 40, time = 50 } })
press("dock", { { finger = 1, phase = "up", x = 180, y = 40, time = 600 } })
assert(moves["dock:7"].translate_x != 0)
settings.carousel = false
listeners.appearance()
run_timers()
assert(moves["dock:7"].translate_x == 0 and moves["dock:7"].opacity == 1)

print("server drawer: ok")
