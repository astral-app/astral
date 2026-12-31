local handlers, intercepts
local values = {}
local stored = {}
local toasts = {}
local opened
local notifications = {}
local sheet_spec, sheet_handler, sheet_closed
local button
local now = 1000
local current_me = "me"
local views = {}
local row_count = 0
-- How many more toasts astral lets this plugin open, when set: astral keeps at most 8 open.
local toast_room = nil

local STRINGS = {
	FRIEND_REMOVED = "{name} removed you as a friend",
	REQUEST_CANCELLED = "{name} cancelled their friend request",
	REQUEST_DECLINED = "{name} declined your friend request",
	GUILD_REMOVED = "You're no longer in {name}",
	GROUP_REMOVED = "You're no longer in {name}",
	OFFLINE_SUFFIX = "(away)",
	UNKNOWN_USER = "Someone",
}

local fn deep_copy(value)
	if type(value) != "table" then
		return value
	end
	local copy = {}
	for key, inner in pairs(value) do
		copy[key] = deep_copy(inner)
	end
	return copy
end

astral = {
	log = fn() end,
	Event = { Gateway = "gateway", AppBackground = "app.background", AppForeground = "app.foreground" },
	SheetItemType = { Heading = "heading", Text = "text", Buttons = "buttons" },
	ButtonStyle = { Primary = "primary", Danger = "danger" },
	i18n = {
		t = fn(key, params)
			local text = STRINGS[key] or key
			return (text:gsub("{(%w+)}", |slot| -> params and tostring(params[slot]) or ""))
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
			return { switch = fn() end }
		end,
		button = fn(_, _, func)
			button = func
		end,
	},
	storage = {
		get = |key| -> deep_copy(stored[key]),
		set = fn(key, value)
			stored[key] = deep_copy(value)
		end,
	},
	time = {
		now_ms = || -> now,
		iso = || -> "2026-12-04 12:00",
	},
	events = {
		on = fn(event, func)
			handlers[event] = func
		end,
	},
	net = {
		intercept = fn(spec)
			intercepts[#intercepts + 1] = spec
		end,
	},
	discord = {
		avatar_url = fn(user, options)
			local cdn, format = "https://cdn.discordapp.com", options.format or "webp"
			local member = options.guild and astral.discord.member(options.guild, user.id)
			if member?.avatar then
				return $"{cdn}/guilds/{options.guild}/users/{user.id}/avatars/{member.avatar}.{format}?size={options.size}"
			end
			if user.avatar then
				return $"{cdn}/avatars/{user.id}/{user.avatar}.{format}?size={options.size}"
			end
			return $"{cdn}/embed/avatars/{((math.tointeger(tonumber(user.id)) or 0) >> 22) % 6}.png"
		end,
		me = || -> current_me,
		user = |id| -> ({ u5 = { username = "cached5" }, u1 = { username = "alice", avatar = "hash1" } })[id],
		guild = |id| -> ({ g9 = { name = "Cached Guild" } })[id],
	},
	live = fn(options)
		views[options.from] = options
		return { count = || -> row_count }
	end,
	toasts = {
		show = fn(options)
			if toast_room then
				if toast_room == 0 then
					error("astral.toasts.show: at most 8 toasts per plugin")
				end
				toast_room -= 1
			end
			toasts[#toasts + 1] = options
		end,
	},
	ui = {
		open = fn(url)
			opened = url
		end,
		notify = fn(title, body)
			notifications[#notifications + 1] = { title = title, body = body }
			return true
		end,
		sheet = fn(spec, func)
			sheet_spec, sheet_handler, sheet_closed = spec, func, false
			return {
				close = fn()
					sheet_closed = true
				end,
			}
		end,
	},
}

local fn launch()
	handlers, intercepts = {}, {}
	dofile(arg[1])
end

local fn request(method, path)
	for _, spec in ipairs(intercepts) do
		if spec.method == method and path:match(spec.path) then
			assert(spec.request({ method = method, path = path }) == nil)
		end
	end
end

local fn last_toast()
	return toasts[#toasts] and toasts[#toasts].content
end

launch()

local friends, servers, groups = views.relationships, views.servers, views.private_channels
assert(friends.remember == "friends" and servers.remember == "servers" and groups.remember == nil)
assert(friends.where({ type = "friend" }) and friends.where({ type = "incoming" }) and not friends.where({ type = "blocked" }))
assert(groups.where({ type = 3 }) and not groups.where({ type = 1 }))

local fn removed(view, rows, away)
	view.on_change({ added = {}, changed = {}, removed = rows, away = away == true, fresh = false })
end

-- A friend removing you.
removed(friends, { { id = "u1", type = "friend", user = { id = "u1", global_name = "Alice", username = "alice" } } })
assert(last_toast() == "Alice removed you as a friend")
local removal = toasts[#toasts]
assert(removal.icon == "https://cdn.discordapp.com/avatars/u1/hash1.png?size=64" and removal.tinted_icon == false)
assert(removal.duration == 8000)
local closed = false
removal.buttons[1].on_press({ close = fn() closed = true end })
assert(closed and opened == "discord://-/users/u1")

-- Unfriending someone yourself stays quiet, until the mark expires.
request("DELETE", "/api/v9/users/@me/relationships/u2")
local count = #toasts
removed(friends, { { id = "u2", type = "friend" } })
assert(#toasts == count)
now += 60000
removed(friends, { { id = "u2", type = "friend", user = { username = "bob" } } })
assert(last_toast() == "bob removed you as a friend")

-- Requests: cancelled by them, declined by them, and blocking someone is neither.
removed(friends, { { id = "u3", type = "incoming", user = { username = "carol" } } })
assert(last_toast() == "carol cancelled their friend request")
removed(friends, { { id = "u4", type = "outgoing", user = { username = "dave" } } })
assert(last_toast() == "dave declined your friend request")
count = #toasts
removed(friends, { { id = "u6", type = "blocked" } })
assert(#toasts == count)

values.notices = true
removed(friends, { { id = "u5", type = "friend" } })
assert(last_toast() == "cached5 removed you as a friend" and toasts[#toasts].duration == 0)
values.notices = nil

-- Servers and groups.
removed(servers, { { id = "g1", name = "Guild One" } })
assert(last_toast() == "You're no longer in Guild One")
request("DELETE", "/api/v9/users/@me/guilds/g2")
count = #toasts
removed(servers, { { id = "g2", name = "Guild Two" } })
assert(#toasts == count)
removed(groups, { { id = "c1", type = 3, name = "Squad" } })
assert(last_toast() == "You're no longer in Squad")
removed(groups, { { id = "c2", type = 3, recipient_ids = { "u5", "u1" } } })
assert(last_toast() == "You're no longer in cached5, alice")
request("DELETE", "/api/v9/channels/c3")
count = #toasts
removed(groups, { { id = "c3", type = 3, name = "Left" } })
removed(groups, { { id = "c4", type = 3, name = "Left elsewhere" } }, true)
assert(#toasts == count, "leaving a group yourself is quiet, on this device or another")

-- In the background, a system notification instead of a toast.
handlers["app.background"]()
removed(servers, { { id = "g9", name = "Night Shift" } })
assert(#toasts == count and notifications[1].body == "You're no longer in Night Shift")
values.system = false
removed(servers, { { id = "g9", name = "Night Shift" } })
assert(#notifications == 1 and last_toast() == "You're no longer in Night Shift")
values.system = nil
handlers["app.foreground"]()

-- Turning a kind off silences it.
values.guilds = false
count = #toasts
removed(servers, { { id = "g9" } })
assert(#toasts == count)
values.guilds = nil

-- While you were away: told apart, and quiet when that is turned off or looks like missing data.
row_count = 20
removed(servers, { { id = "g3", name = "Guild Three" } }, true)
assert(last_toast() == "You're no longer in Guild Three (away)")
values.offline = false
count = #toasts
removed(servers, { { id = "g4", name = "Guild Four" } }, true)
assert(#toasts == count)
values.offline = nil
row_count = 2
local many = {}
for index = 1, 10 do
	many[index] = { id = $"big{index}", name = $"Big {index}" }
end
removed(servers, many, true)
assert(#toasts == count, "most of the list gone at once looks like missing data")

-- More removals than astral lets one plugin show toasts for are all in the history.
row_count = 30
toast_room = 8
removed(servers, many, true)
toast_room = nil
assert(#toasts == count + 8, "the toasts astral allows")
for index = 1, 10 do
	assert(stored.history_me[index].kind == "guild" and stored.history_me[index].offline, "all ten in the history")
end

-- Each account has its own history: newest first, then cleared.
current_me = "other"
button()
assert(sheet_spec.items[2].text == "HISTORY_EMPTY", "the other account's removals stay with it")
stored.history_other = stored.history_me
button()
assert(sheet_spec.items[2].text == "GUILD_REMOVED_TITLE")
assert(sheet_spec.items[3].text:find("(away)", 1, true))
local buttons = sheet_spec.items[#sheet_spec.items].buttons
assert(buttons[1].action == "clear" and buttons[2].action == "close")
sheet_handler("clear")
assert(sheet_closed and #stored.history_other == 0)
button()
assert(sheet_spec.items[2].text == "HISTORY_EMPTY" and #sheet_spec.items[3].buttons == 1)

-- History keeps at most fifty entries.
for index = 1, 60 do
	removed(groups, { { id = $"bulk{index}", type = 3, name = $"Bulk {index}" } })
end
assert(#stored.history_other == 50 and stored.history_other[1].name == "Bulk 60")

print("relationship-notifier ok")
