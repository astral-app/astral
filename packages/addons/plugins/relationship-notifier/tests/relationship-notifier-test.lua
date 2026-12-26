local handlers, gateway_types, intercepts, timers
local values = {}
local stored = {}
local toasts = {}
local opened
local notifications = {}
local requests = {}
local sheet_spec, sheet_handler, sheet_closed
local button
local now = 1000
local current_me = nil
local guild_list = {}
local relationships_ok = true
local api_ready = true
-- The servers Discord's API lists for the account: what the cache shows unless set.
local api_guilds = nil
local guilds_ok = true
local guilds_raise = false
local guild_requests = {}
-- How many more toasts astral lets this plugin open, when set: astral keeps at most 8 open.
local toast_room = nil
local decoded = {}
local decode_error = false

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
	json = {
		decode = fn(text)
			if decode_error then
				error("instruction budget exceeded")
			end
			return deep_copy(decoded[text])
		end,
	},
	time = {
		now_ms = || -> now,
		after = fn(_, func)
			timers[#timers + 1] = func
			return #timers
		end,
		cancel = fn(id)
			timers[id] = false
		end,
		iso = || -> "2026-12-04 12:00",
	},
	events = {
		on = fn(event, func, types)
			handlers[event] = func
			if event == "gateway" then
				gateway_types = types
			end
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
		guilds = || -> deep_copy(guild_list),
		user = |id| -> ({ u5 = { username = "cached5" }, u1 = { username = "alice", avatar = "hash1" } })[id],
		guild = |id| -> ({ g9 = { name = "Cached Guild" } })[id],
		relationship = || -> nil,
		request = fn(options, callback)
			if options.path:find("^/users/@me/guilds%?") then
				assert(options.method == "GET", options.method)
				guild_requests[#guild_requests + 1] = options.path
				if guilds_raise then
					error("astral.discord.request: the discord.api permission is turned off")
				end
				if not api_ready or not guilds_ok then
					callback({ ok = false, status = guilds_ok and 0 or 500 })
					return
				end
				local after = options.path:match("[?&]after=(%w+)")
				local limit = tonumber(options.path:match("[?&]limit=(%d+)")) or 200
				local list = deep_copy(api_guilds or guild_list)
				table.sort(list, |a, b| -> a.id < b.id)
				local page = {}
				for _, guild in ipairs(list) do
					if (not after or guild.id > after) and #page < limit then
						page[#page + 1] = guild
					end
				end
				local body = "guilds" .. (after or "")
				decoded[body] = page
				callback({ ok = true, status = 200, body = body })
				return
			end
			requests[#requests + 1] = options
			assert(options.method == "GET" and options.path == "/users/@me/relationships", options.path)
			if not api_ready then
				callback({ ok = false, status = 0, error = "Discord has not called its API yet" })
				return
			end
			callback(relationships_ok and { ok = true, status = 200, body = "relationships" } or { ok = false, status = 500 })
		end,
	},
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

-- Starts the plugin as a fresh Discord launch would, keeping storage.
local fn launch()
	handlers, gateway_types, intercepts, timers = {}, nil, {}, {}
	dofile(arg[1])
end

local fn gateway(type_, data)
	return handlers.gateway({ type = type_, data = data })
end

local fn flush()
	local pending = timers
	timers = {}
	for _, func in ipairs(pending) do
		if func then
			func()
		end
	end
end

-- Runs timers until things settle: retries, the post-connect delay, then the save.
local fn settle()
	for _ = 1, 6 do
		flush()
	end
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

local fn new_toasts(since)
	local found = {}
	for index = since + 1, #toasts do
		found[toasts[index].content] = true
	end
	return found
end

local fn set_relationships(list)
	decoded.relationships = list
end

launch()

-- astral copies each subscribed event into the plugin's 8 MB Lua heap before calling it, outside any
-- error handling: an event too big for that heap aborts Discord. Never subscribe to the big ones.
local BIG = { READY = true, READY_SUPPLEMENTAL = true, GUILD_CREATE = true, GUILD_UPDATE = true, GUILD_MEMBERS_CHUNK = true }
assert(type(gateway_types) == "table" and #gateway_types > 0, "subscribe to an explicit list, never to everything")
for _, name in ipairs(gateway_types) do
	assert(not BIG[name], "subscribes to " .. name)
end

-- Every handler passes gateway events through untouched.
assert(gateway(astral.DispatchType.TypingStart, {}) == nil)

-- Until Discord has connected (no account, no servers cached) it waits and asks nothing.
flush()
assert(#requests == 0 and #timers == 1, "retries later")
current_me = "me"
flush()
assert(#requests == 0 and #timers == 1, "still no servers cached")

-- An early removal before the snapshot is loaded must not overwrite the saved one.
gateway(astral.DispatchType.GuildDelete, { id = "g9" })
local pending_retry = timers[1]
timers = {}
pending_retry()
assert(stored["snapshot:me"] == nil)
toasts = {}

-- Once connected: one relationships request; the first run only learns. Until Discord has called
-- its API the request fails, and the server list is still the stale copy from disk.
guild_list = { { id = "g1", name = "Guild One" }, { id = "g2", name = "Guild Two" }, { id = "stale", name = "Stale" } }
api_ready = false
set_relationships({
	{ id = "u1", type = 1, user = { id = "u1", global_name = "Alice", username = "alice" } },
	{ id = "u2", type = 1, user = { id = "u2", username = "bob" } },
	{ id = "u3", type = 3, user = { id = "u3", username = "carol" } },
	{ id = "u4", type = 4, user = { id = "u4", username = "dave" } },
	{ id = "u6", type = 2, user = { id = "u6", username = "blocked" } },
})
flush()
assert(#requests == 1 and #toasts == 0 and #timers == 1 and stored["snapshot:me"] == nil, "retries")
api_ready = true
flush()
assert(#requests == 2 and stored["snapshot:me"] == nil, "waits for READY to settle")
guild_list = { { id = "g1", name = "Guild One" }, { id = "g2", name = "Guild Two" } }
settle()
local snapshot = stored["snapshot:me"]
assert(snapshot.guilds.stale == nil, "read the server list after READY, not the disk copy")
assert(snapshot.friends.u1.name == "Alice" and snapshot.friends.u2.name == "bob")
assert(snapshot.friends.u3.type == "incoming" and snapshot.friends.u4.type == "outgoing")
assert(snapshot.friends.u6 == nil, "blocked users are not tracked")
assert(snapshot.guilds.g1 == "Guild One" and snapshot.guilds.g2 == "Guild Two")

-- A friend removing you.
gateway(astral.DispatchType.RelationshipRemove, { id = "u1", type = 1 })
assert(last_toast() == "Alice removed you as a friend")
local removal = toasts[#toasts]
assert(removal.icon == "https://cdn.discordapp.com/avatars/u1/hash1.png?size=64" and removal.tinted_icon == false)
assert(removal.duration == 8000)
local closed = false
removal.buttons[1].on_press({ close = fn() closed = true end })
assert(closed and opened == "discord://-/users/u1")

-- Unfriending someone yourself stays quiet.
request("DELETE", "/api/v9/users/@me/relationships/u2")
local count = #toasts
gateway(astral.DispatchType.RelationshipRemove, { id = "u2", type = 1 })
assert(#toasts == count)

-- Requests: cancelled by them, declined by them.
gateway(astral.DispatchType.RelationshipRemove, { id = "u3", type = 3 })
assert(last_toast() == "carol cancelled their friend request")
gateway(astral.DispatchType.RelationshipRemove, { id = "u4", type = 4 })
assert(last_toast() == "dave declined your friend request")

values.notices = true
gateway(astral.DispatchType.RelationshipRemove, { id = "u7", type = 3 })
assert(toasts[#toasts].duration == 0)
values.notices = nil

-- Unblocking someone is not a removal.
count = #toasts
gateway(astral.DispatchType.RelationshipRemove, { id = "u6", type = 2 })
assert(#toasts == count)

-- A friend added live, then removed, falls back to the cached user's name.
gateway(astral.DispatchType.RelationshipAdd, { id = "u5", type = 1 })
gateway(astral.DispatchType.RelationshipRemove, { id = "u5" })
assert(last_toast() == "cached5 removed you as a friend")

-- The self-action mark expires.
request("DELETE", "/api/v9/users/@me/relationships/u7")
gateway(astral.DispatchType.RelationshipAdd, { id = "u7", type = 1, user = { id = "u7", username = "erin" } })
now += 60000
gateway(astral.DispatchType.RelationshipRemove, { id = "u7", type = 1 })
assert(last_toast() == "erin removed you as a friend")

-- Servers: outages and leaving are quiet, removals are not.
count = #toasts
gateway(astral.DispatchType.GuildDelete, { id = "g1", unavailable = true })
assert(#toasts == count)
gateway(astral.DispatchType.GuildDelete, { id = "g1" })
assert(last_toast() == "You're no longer in Guild One")
request("DELETE", "/api/v9/users/@me/guilds/g2")
count = #toasts
gateway(astral.DispatchType.GuildDelete, { id = "g2" })
assert(#toasts == count)
gateway(astral.DispatchType.GuildDelete, { id = "g9" })
assert(last_toast() == "You're no longer in Cached Guild", "joined after the snapshot, still in Discord's cache")
count = #toasts
gateway(astral.DispatchType.GuildDelete, { id = "never-seen" })
assert(#toasts == count)

-- Groups: learned from channel events, removed by someone else, reported once.
gateway(astral.DispatchType.ChannelCreate, { id = "c1", type = 3, name = "Squad" })
gateway(astral.DispatchType.ChannelCreate, { id = "c2", type = 3, recipients = { { id = "u8", global_name = "Frank" } } })
gateway(astral.DispatchType.ChannelCreate, { id = "dm", type = 1 })
gateway(astral.DispatchType.ChannelRecipientRemove, { channel_id = "c1", user = { id = "someone-else" } })
assert(#toasts == count)
gateway(astral.DispatchType.ChannelRecipientRemove, { channel_id = "c1", user = { id = "me" } })
assert(last_toast() == "You're no longer in Squad")
count = #toasts
gateway(astral.DispatchType.ChannelDelete, { id = "c1", type = 3 })
assert(#toasts == count)
request("DELETE", "/api/v9/channels/c2")
gateway(astral.DispatchType.ChannelDelete, { id = "c2", type = 3 })
assert(#toasts == count, "leaving a group yourself is quiet")
gateway(astral.DispatchType.ChannelDelete, { id = "dm", type = 1 })
assert(#toasts == count, "closing a DM is not a group removal")

-- Groups never seen are still reported when the event says they were groups.
gateway(astral.DispatchType.ChannelRecipientRemove, { channel_id = "c8", user = { id = "me" } })
assert(last_toast() == "You're no longer in UNKNOWN_GROUP")
gateway(astral.DispatchType.ChannelDelete, { id = "c8", type = 3, name = "Late" })
assert(#toasts == count + 1)
gateway(astral.DispatchType.ChannelDelete, { id = "c9", type = 3, name = "Never Seen" })
assert(last_toast() == "You're no longer in Never Seen")
count = #toasts

-- In the background, a system notification instead of a toast.
handlers["app.background"]()
gateway(astral.DispatchType.GuildDelete, { id = "g9" })
assert(#toasts == count and notifications[1].body == "You're no longer in Cached Guild")
values.system = false
gateway(astral.DispatchType.GuildDelete, { id = "g9" })
assert(#notifications == 1 and last_toast() == "You're no longer in Cached Guild")
values.system = nil

-- Turning a kind off silences it.
values.guilds = false
count = #toasts
gateway(astral.DispatchType.GuildDelete, { id = "g9" })
assert(#toasts == count)
values.guilds = nil

-- Coming back: refreshed at most every two minutes, reporting what the live events missed.
now += 120000
guild_list = { { id = "g3", name = "Guild Three" }, { id = "g4", name = "Guild Four" } }
set_relationships({ { id = "u10", type = 1, user = { id = "u10", username = "gina" } } })
requests = {}
handlers["app.foreground"]()
assert(#requests == 1, "last refresh was over two minutes ago")
handlers["app.foreground"]()
assert(#requests == 1, "throttled")
settle()
gateway(astral.DispatchType.RelationshipAdd, { id = "u11", type = 1, user = { id = "u11", username = "hank" } })
guild_list = { { id = "g3", name = "Guild Three" } }
now += 120000
count = #toasts
handlers["app.background"]()
handlers["app.foreground"]()
settle()
local reported = new_toasts(count)
assert(reported["hank removed you as a friend (away)"])
assert(reported["You're no longer in Guild Four (away)"])
assert(not reported["You're no longer in Guild Three (away)"])
flush()

-- Relaunching compares against what was saved.
assert(stored["snapshot:me"].friends.u10.name == "gina" and stored["snapshot:me"].guilds.g3 == "Guild Three")
set_relationships({})
count = #toasts
launch()
settle()
reported = new_toasts(count)
assert(reported["gina removed you as a friend (away)"])
flush()

-- A failed relationships request still checks servers, and keeps the saved friends.
gateway(astral.DispatchType.RelationshipAdd, { id = "u12", type = 1, user = { id = "u12", username = "ivy" } })
flush()
relationships_ok = false
guild_list = { { id = "g5", name = "Guild Five" } }
count = #toasts
launch()
settle()
assert(#new_toasts(count) == 0 or not next(new_toasts(count)), "keeps retrying for a while first")
for _ = 1, 70 do
	flush()
end
reported = new_toasts(count)
assert(reported["You're no longer in Guild Three (away)"] and not reported["ivy removed you as a friend (away)"])
flush()
assert(stored["snapshot:me"].friends.u12.name == "ivy")
relationships_ok = true

-- A server missing from Discord's cache is only reported once Discord's API confirms it: after a
-- reconnect the cache can be short of servers Discord hasn't loaded back in yet.
local fn guilds(n)
	local list = {}
	for index = 1, n do
		list[index] = { id = "big" .. string.format("%03d", index), name = $"Big {index}" }
	end
	return list
end
set_relationships({})
guild_list = guilds(30)
launch()
settle()
flush()
assert(stored["snapshot:me"].guilds.big030 == "Big 30")

-- Eight of thirty missing from the cache while Discord still lists them: nothing reported, and
-- they stay in the snapshot.
guild_list = guilds(22)
api_guilds = guilds(30)
guild_requests = {}
count = #toasts
launch()
settle()
flush()
assert(#toasts == count, "Discord still lists them")
assert(#guild_requests == 1, "asks Discord once")
assert(stored["snapshot:me"].guilds.big030 == "Big 30", "kept for the next check")

-- Nothing missing from the cache: Discord's API isn't asked.
guild_list = guilds(30)
guild_requests = {}
launch()
settle()
flush()
assert(#guild_requests == 0, "no request when nothing is missing")

-- Discord confirms one of the missing servers is gone: only that one is reported.
guild_list = guilds(22)
api_guilds = guilds(29)
count = #toasts
launch()
settle()
assert(#toasts == count + 1 and last_toast() == "You're no longer in Big 30 (away)")
flush()
assert(stored["snapshot:me"].guilds.big030 == nil and stored["snapshot:me"].guilds.big029 == "Big 29")

-- When Discord's API can't answer, nothing is reported and the servers wait for the next check.
guild_list = guilds(28)
api_guilds = guilds(28)
guilds_ok = false
count = #toasts
launch()
settle()
flush()
assert(#toasts == count, "no answer, no report")
assert(stored["snapshot:me"].guilds.big029 == "Big 29", "kept until Discord answers")
guilds_ok = true

-- A request that raises, such as with the discord.api permission turned off, counts as no answer
-- and doesn't leave the plugin stuck refreshing.
guilds_raise = true
now += 200000
handlers["app.foreground"]()
settle()
assert(#toasts == count and stored["snapshot:me"].guilds.big029 == "Big 29")
guilds_raise = false
now += 200000
handlers["app.foreground"]()
settle()
assert(#toasts == count + 1 and last_toast() == "You're no longer in Big 29 (away)")
flush()

-- Most of the servers missing from the cache at once are checked the same way.
guild_list = guilds(3)
count = #toasts
launch()
settle()
flush()
assert(#toasts == count and stored["snapshot:me"].guilds.big028 == "Big 28")

-- Over 200 servers: Discord's list is read page by page.
guild_list = guilds(250)
api_guilds = nil
launch()
settle()
flush()
guild_list = guilds(200)
api_guilds = guilds(249)
guild_requests = {}
count = #toasts
launch()
settle()
assert(#guild_requests == 2, "two pages")
assert(#toasts == count + 1 and last_toast() == "You're no longer in Big 250 (away)")
flush()

-- In the background nothing is compared: Discord may still be reconnecting. The check runs at the
-- next foreground instead.
now += 200000
guild_list = guilds(248)
api_guilds = guilds(248)
count = #toasts
local notified = #notifications
handlers["app.foreground"]()
handlers["app.background"]()
settle()
assert(#toasts == count and #notifications == notified, "not compared in the background")
assert(stored["snapshot:me"].guilds.big249 == "Big 249")
handlers["app.foreground"]()
settle()
assert(#toasts == count + 1 and last_toast() == "You're no longer in Big 249 (away)")
flush()

-- More removals at once than astral lets one plugin show toasts for: the comparison still finishes,
-- every removal is in the history, and the snapshot is saved, so the next check doesn't report them
-- again.
guild_list = guilds(238)
api_guilds = guilds(238)
toast_room = 8
count = #toasts
launch()
settle()
flush()
toast_room = nil
assert(#toasts == count + 8, "the toasts astral allows")
for index = 1, 10 do
	assert(stored.history_me[index].kind == "guild" and stored.history_me[index].offline, "all ten in the history")
end
assert(stored["snapshot:me"].guilds.big239 == nil and stored["snapshot:me"].guilds.big238 == "Big 238", "saved")
launch()
settle()
flush()
assert(#toasts == count + 8, "not reported again")
api_guilds = nil

-- Another account compares against its own snapshot only.
current_me = "other"
guild_list = {}
count = #toasts
launch()
settle()
guild_list = { { id = "x1", name = "Other's" } }
settle()
assert(#toasts == count and stored["snapshot:other"].guilds.x1 == "Other's" and stored["snapshot:me"])

-- With the check turned off, nothing is reported on launch.
values.offline = false
guild_list = { { id = "x2" } }
guild_requests = {}
launch()
settle()
assert(#toasts == count and #guild_requests == 0)
values.offline = nil

-- Each account has its own history: newest first, then cleared.
button()
assert(sheet_spec.items[2].text == "HISTORY_EMPTY", "the other account's removals stay with it")
stored.history_other = stored.history_me
button()
assert(sheet_spec.items[2].text == "GUILD_REMOVED_TITLE")
local found_away = false
for _, item in ipairs(sheet_spec.items) do
	if item.text and item.text:find("(away)", 1, true) then
		found_away = true
	end
end
assert(found_away)
local buttons = sheet_spec.items[#sheet_spec.items].buttons
assert(buttons[1].action == "clear" and buttons[2].action == "close")
sheet_handler("clear")
assert(sheet_closed and #stored.history_other == 0)
button()
assert(sheet_spec.items[2].text == "HISTORY_EMPTY" and #sheet_spec.items[3].buttons == 1)

-- History keeps at most fifty entries.
for index = 1, 60 do
	gateway(astral.DispatchType.ChannelDelete, { id = $"bulk{index}", type = 3, name = $"Bulk {index}" })
end
assert(#stored.history_other == 50 and stored.history_other[1].name == "Bulk 60")

-- A fresh account for the checks below.
current_me = "fresh"
guild_list = { { id = "f1", name = "Fresh One" } }
set_relationships({
	{ id = "x1", type = 1, user = { id = "x1", username = "xena" } },
	{ id = "x2", type = 1, user = { id = "x2", username = "yuri" } },
})
launch()
settle()
assert(stored["snapshot:fresh"].friends.x1 and stored["snapshot:fresh"].friends.x2)

-- A change made while a refresh is settling isn't undone by the request's older answer, so it
-- can't come back later as a false "removed you while you were away".
now += 200000
count = #toasts
handlers["app.foreground"]()
request("DELETE", "/api/v9/users/@me/relationships/x1")
gateway(astral.DispatchType.RelationshipRemove, { id = "x1", type = 1 })
settle()
assert(stored["snapshot:fresh"].friends.x1 == nil, "the live removal wins over the older answer")
now += 200000
set_relationships({ { id = "x2", type = 1, user = { id = "x2", username = "yuri" } } })
handlers["app.foreground"]()
settle()
assert(#toasts == count, "nothing reported later")

-- A removal reported live before the first load isn't reported a second time by the comparison.
api_ready = false
launch()
flush()
gateway(astral.DispatchType.RelationshipRemove, { id = "x2", type = 1 })
assert(#toasts == count + 1)
api_ready = true
set_relationships({})
settle()
assert(#toasts == count + 1, "reported once")

-- Another account signing in mid-session: its events don't touch the loaded account's snapshot,
-- and the new account gets loaded.
current_me = "second"
requests = {}
gateway(astral.DispatchType.RelationshipAdd, { id = "z9", type = 1, user = { id = "z9", username = "zed" } })
assert(#requests == 1, "loads the new account")
settle()
assert(stored["snapshot:fresh"].friends.z9 == nil and stored["snapshot:second"])

-- A relationships answer that breaks parsing doesn't leave the plugin stuck refreshing.
decode_error = true
now += 200000
handlers["app.foreground"]()
settle()
decode_error = false
set_relationships({ { id = "w1", type = 1, user = { id = "w1", username = "wren" } } })
for _ = 1, 10 do
	flush()
end
assert(stored["snapshot:second"].friends.w1, "a later retry still loads")

-- An account in no servers still loads once the retries run out.
current_me = "loner"
guild_list = {}
launch()
for _ = 1, 70 do
	flush()
end
assert(stored["snapshot:loner"] and next(stored["snapshot:loner"].guilds) == nil)

-- The event's own type decides what kind of removal it was, over an older stored type.
gateway(astral.DispatchType.RelationshipAdd, { id = "t1", type = 3, user = { id = "t1", username = "tess" } })
gateway(astral.DispatchType.RelationshipRemove, { id = "t1", type = 1 })
assert(last_toast() == "tess removed you as a friend")

print("relationship-notifier ok")
