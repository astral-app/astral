local t = astral.i18n.t

local SNAPSHOT_PREFIX = "snapshot:"
local HISTORY_KEY = "history"
local HISTORY_LIMIT = 50
local SELF_ACTION_MS = 30000
local SAVE_DELAY_MS = 2000
local GROUP_DM = 3
-- Losing most of the friends list at once is more likely a partial answer than real removals.
local SUSPICIOUS_MINIMUM = 5
local SUSPICIOUS_SHARE = 0.5
local REFRESH_RETRY_MS = 2000
local REFRESH_ATTEMPTS = 60
local REFRESH_THROTTLE_MS = 120000
local SETTLE_MS = 5000
-- Discord's API lists servers 200 at a time. Five pages is more than any account can join.
local GUILD_PAGE = 200
local GUILD_PAGES = 5

-- Discord's numeric relationship types, as they arrive on the gateway.
local RELATIONSHIP_TYPES = { [1] = "friend", [2] = "blocked", [3] = "incoming", [4] = "outgoing" }

local KIND = {
	Friend = "friend",
	Cancelled = "cancelled",
	Declined = "declined",
	Guild = "guild",
	Group = "group",
}

local KIND_SETTING = {
	[KIND.Friend] = "friends",
	[KIND.Cancelled] = "requests",
	[KIND.Declined] = "requests",
	[KIND.Guild] = "guilds",
	[KIND.Group] = "groups",
}

local KIND_TEXT = {
	[KIND.Friend] = { "FRIEND_REMOVED_TITLE", "FRIEND_REMOVED" },
	[KIND.Cancelled] = { "REQUEST_CANCELLED_TITLE", "REQUEST_CANCELLED" },
	[KIND.Declined] = { "REQUEST_DECLINED_TITLE", "REQUEST_DECLINED" },
	[KIND.Guild] = { "GUILD_REMOVED_TITLE", "GUILD_REMOVED" },
	[KIND.Group] = { "GROUP_REMOVED_TITLE", "GROUP_REMOVED" },
}

local notify_section = astral.settings.section(t("NOTIFY_WHEN"))
notify_section:switch("friends", t("FRIENDS"), true, t("FRIENDS_SUBTITLE"))
notify_section:switch("requests", t("FRIEND_REQUESTS"), true, t("FRIEND_REQUESTS_SUBTITLE"))
notify_section:switch("guilds", t("SERVERS"), true, t("SERVERS_SUBTITLE"))
notify_section:switch("groups", t("GROUPS"), true, t("GROUPS_SUBTITLE"))
notify_section:switch("offline", t("OFFLINE_REMOVALS"), true, t("OFFLINE_REMOVALS_SUBTITLE"))
notify_section:switch("notices", t("NOTICES"), false, t("NOTICES_SUBTITLE"))
notify_section:switch("system", t("SYSTEM_NOTIFICATIONS"), true, t("SYSTEM_NOTIFICATIONS_SUBTITLE"))

-- What we know right now: id -> { name, type } for relationships, id -> name for servers and groups.
local state = { friends = {}, guilds = {}, groups = {} }
local me
local in_background = false
local self_actions = {}
-- Groups already reported, so a CHANNEL_DELETE after CHANNEL_RECIPIENT_REMOVE isn't reported twice.
local reported_groups = {}
-- What live events changed since the last load: id -> { at, value } (`false` for removed). The
-- comparison doesn't report removals these already reported, and changes newer than the
-- relationships request win over its older answer.
local live = { friends = {}, guilds = {} }
local save_timer

local fn setting(key, fallback)
	local value = astral.settings.get(key, fallback)
	if value == nil then
		return fallback
	end
	return value
end

local fn user_name(user)
	if type(user) != "table" then
		return nil
	end
	local name = user.global_name or user.username
	return (type(name) == "string" and name != "") and name or nil
end

local fn cached_user_name(id)
	return user_name(astral.discord.user(id))
end

local fn relationship_type(value)
	if type(value) == "number" then
		return RELATIONSHIP_TYPES[value]
	end
	return type(value) == "string" and value or nil
end

local fn group_name(channel, users)
	if type(channel.name) == "string" and channel.name != "" then
		return channel.name
	end
	local names = {}
	for _, recipient in ipairs(channel.recipients or {}) do
		local name = user_name(recipient) or (users and user_name(users[recipient]))
		if not name and type(recipient) == "string" then
			name = cached_user_name(recipient)
		end
		if name then
			names[#names + 1] = name
		end
	end
	for _, id in ipairs(channel.recipient_ids or {}) do
		local name = (users and user_name(users[id])) or cached_user_name(id)
		if name then
			names[#names + 1] = name
		end
	end
	return #names > 0 and table.concat(names, ", ") or nil
end

-- Persisting -----------------------------------------------------------------

local fn snapshot()
	local friends = {}
	for id, entry in pairs(state.friends) do
		if entry.type == "friend" or entry.type == "incoming" or entry.type == "outgoing" then
			friends[id] = { name = entry.name, type = entry.type }
		end
	end
	return { friends = friends, guilds = state.guilds, groups = state.groups }
end

-- Snapshots are kept per account, so switching accounts compares like with like.
local loaded_for

-- Nothing is saved until this account's snapshot has been loaded and compared, so an early event
-- can't overwrite it with a half-empty one.
local fn snapshot_key()
	return loaded_for and (SNAPSHOT_PREFIX .. loaded_for) or nil
end

local fn save_now()
	save_timer = nil
	local key = snapshot_key()
	if key then
		astral.storage.set(key, snapshot())
	end
end

local fn save_soon()
	if save_timer then
		astral.time.cancel(save_timer)
	end
	save_timer = astral.time.after(SAVE_DELAY_MS, save_now)
end

local fn history_key()
	local account = loaded_for or astral.discord.me()
	return account and $"{HISTORY_KEY}_{account}" or HISTORY_KEY
end

local fn history()
	local stored = astral.storage.get(history_key()) or astral.storage.get(HISTORY_KEY)
	return type(stored) == "table" and stored or {}
end

local fn remember(entry)
	local list = history()
	table.insert(list, 1, entry)
	while #list > HISTORY_LIMIT do
		table.remove(list)
	end
	astral.storage.set(history_key(), list)
end

-- Self-initiated removals ----------------------------------------------------

local fn mark_self(id)
	if id then
		self_actions[id] = astral.time.now_ms() + SELF_ACTION_MS
	end
end

local fn by_self(id)
	local until_ms = self_actions[id]
	if not until_ms then
		return false
	end
	if until_ms < astral.time.now_ms() then
		self_actions[id] = nil
		return false
	end
	return true
end

local SELF_ROUTES = {
	-- unfriending, cancelling or declining a request, and blocking (PUT with type 2)
	{ method = "DELETE", path = "^/api/v%d+/users/@me/relationships/([^/]+)$" },
	{ method = "PUT", path = "^/api/v%d+/users/@me/relationships/([^/]+)$" },
	-- leaving a server, or deleting one you own
	{ method = "DELETE", path = "^/api/v%d+/users/@me/guilds/([^/]+)$" },
	{ method = "POST", path = "^/api/v%d+/guilds/([^/]+)/delete$" },
	{ method = "DELETE", path = "^/api/v%d+/guilds/([^/]+)$" },
	-- leaving or closing a group DM
	{ method = "DELETE", path = "^/api/v%d+/channels/([^/]+)$" },
}

for _, route in ipairs(SELF_ROUTES) do
	astral.net.intercept({
		method = route.method,
		path = route.path,
		request = fn(request)
			mark_self(tostring(request.path or ""):match(route.path))
			return nil
		end,
	})
end

-- Reporting ------------------------------------------------------------------

local CDN = "https://cdn.discordapp.com"
local USER_KINDS = { [KIND.Friend] = true, [KIND.Cancelled] = true, [KIND.Declined] = true }

local fn user_picture(id)
	local user = astral.discord.user(id)
	return astral.discord.avatar_url({ id = id, avatar = user?.avatar }, { size = 64, format = "png" })
end

local fn guild_picture(id)
	local guild = astral.discord.guild(id)
	if guild and type(guild.icon) == "string" and guild.icon != "" then
		return $"{CDN}/icons/{id}/{guild.icon}.png?size=64"
	end
	return nil
end

local fn picture(kind, id)
	if USER_KINDS[kind] then
		return user_picture(id)
	elseif kind == KIND.Guild then
		return guild_picture(id)
	end
	return nil
end

local fn profile_buttons(kind, id)
	if not USER_KINDS[kind] then
		return nil
	end
	return {
		{
			content = t("VIEW_PROFILE"),
			variant = "secondary",
			on_press = fn(toast)
				toast:close()
				astral.ui.open($"discord://-/users/{id}")
			end,
		},
	}
end

local fn report(kind, id, name, offline)
	if not setting(KIND_SETTING[kind], true) then
		return
	end
	local keys = KIND_TEXT[kind]
	local fallback = (kind == KIND.Guild and t("UNKNOWN_SERVER"))
		or (kind == KIND.Group and t("UNKNOWN_GROUP"))
		or t("UNKNOWN_USER")
	local title = t(keys[1])
	local body = t(keys[2], { name = name or fallback })
	if offline then
		body = body .. " " .. t("OFFLINE_SUFFIX")
	end
	remember({ kind = kind, id = id, name = name, at = astral.time.now_ms(), offline = offline or nil })
	if in_background and setting("system", true) then
		astral.ui.notify(title, body)
	else
		local icon = picture(kind, id)
		-- astral keeps at most 8 toasts open per plugin. Past that, a removal is only in the history,
		-- and the comparison carries on, so it still saves and nothing is reported twice.
		local shown, problem = pcall(astral.toasts.show, {
			title = title,
			content = body,
			duration = setting("notices", false) and 0 or 8000,
			icon = icon,
			tinted_icon = icon == nil,
			buttons = profile_buttons(kind, id),
		})
		if not shown then
			astral.log("Couldn't show a toast:", problem)
		end
	end
end

local fn removal_kind(relationship)
	if relationship == "friend" then
		return KIND.Friend
	elseif relationship == "incoming" then
		return KIND.Cancelled
	elseif relationship == "outgoing" then
		return KIND.Declined
	end
	return nil
end

-- Building state ---------------------------------------------------------------
--
-- astral copies every subscribed gateway event into this plugin's 8 MB Lua heap before calling it,
-- outside any error handling, so an event bigger than that heap aborts Discord. READY and
-- GUILD_CREATE carry whole servers, so they're never subscribed to. Servers come from Discord's
-- cache instead, and relationships from the same REST call Discord's own client makes.

local fn named(value)
	return type(value) == "string" and value or nil
end

local fn note_live(category, id, value)
	live[category][id] = { at = astral.time.now_ms(), value = value or false }
end

local fn cached_guilds()
	local list = astral.discord.guilds()
	if type(list) != "table" or #list == 0 then
		return nil
	end
	local guilds = {}
	for _, guild in ipairs(list) do
		if type(guild) == "table" and guild.id then
			guilds[guild.id] = named(guild.name) or true
		end
	end
	return guilds
end

local fn parse_relationships(body)
	local list = astral.json.decode(body or "")
	if type(list) != "table" then
		return nil
	end
	local friends = {}
	for _, relationship in ipairs(list) do
		local id = type(relationship) == "table"
			and (relationship.id or (type(relationship.user) == "table" and relationship.user.id))
		local kind = id and relationship_type(relationship.type)
		-- Blocked users are never tracked: skip them before the name lookups.
		if id and kind and kind != "blocked" then
			friends[id] = {
				type = kind,
				name = user_name(relationship.user) or named(relationship.nickname) or cached_user_name(id),
			}
		end
	end
	return friends
end

-- The ids in `previous` that `now` no longer has; nothing when most vanished at once, which looks
-- like missing data rather than real removals.
local fn vanished(category, previous, now)
	if type(previous) != "table" or type(now) != "table" then
		return {}
	end
	local total, gone = 0, {}
	for id, value in pairs(previous) do
		total += 1
		if now[id] == nil then
			gone[#gone + 1] = { id = id, value = value }
		end
	end
	if total >= SUSPICIOUS_MINIMUM and #gone > total * SUSPICIOUS_SHARE then
		astral.log($"Skipping the {category} check: {#gone} of {total} missing looks like partial data")
		return {}
	end
	return gone
end

-- Whether a live event already covers this id: a removal it reported, or any change newer than
-- the request, whose answer is then out of date for that id.
local fn covered(category, id, since)
	local change = live[category][id]
	return change != nil and (change.value == false or change.at >= since)
end

-- Servers known before that Discord's cache no longer has, and that no live event or leaving
-- yourself explains.
local fn missing_guilds(previous, cached, since)
	local missing = {}
	if type(previous) != "table" or type(previous.guilds) != "table" then
		return missing
	end
	for id in pairs(previous.guilds) do
		if cached[id] == nil and not by_self(id) and not covered("guilds", id, since) then
			missing[#missing + 1] = id
		end
	end
	return missing
end

local fn diff(previous, seen, since)
	if type(previous) != "table" then
		return
	end
	for _, gone in ipairs(vanished("friends", previous.friends, seen.friends)) do
		local kind = type(gone.value) == "table" and removal_kind(gone.value.type)
		if kind and not by_self(gone.id) and not covered("friends", gone.id, since) then
			report(kind, gone.id, named(gone.value.name), true)
		end
	end
	-- With server notices on, every server still missing here was confirmed gone by Discord's API:
	-- the ones it still listed, or all of them when it couldn't answer, were put back first.
	if type(previous.guilds) == "table" and type(seen.guilds) == "table" then
		for id, name in pairs(previous.guilds) do
			if seen.guilds[id] == nil and not by_self(id) and not covered("guilds", id, since) then
				report(KIND.Guild, id, named(name), true)
			end
		end
	end
end

-- The servers Discord's API says this account is in, read page by page. Discord's cache on disk can
-- be short of servers it hasn't loaded back in after a reconnect, so it never decides a removal
-- alone. Calls `done` with nil when Discord can't answer.
local fn listed_guilds(done)
	local listed = {}
	local fn page(after, number)
		local path = $"/users/@me/guilds?limit={GUILD_PAGE}" .. (after and $"&after={after}" or "")
		-- A call that raises, such as with the discord.api permission turned off, is no answer.
		local answered = false
		local sent, problem = pcall(astral.discord.request, { method = "GET", path = path }, fn(response)
			answered = true
			local parsed, list = pcall(astral.json.decode, response.ok and response.body or "")
			if not parsed or type(list) != "table" then
				done(nil)
				return
			end
			local last
			for _, guild in ipairs(list) do
				if type(guild) == "table" and type(guild.id) == "string" then
					listed[guild.id] = named(guild.name) or true
					last = guild.id
				end
			end
			if #list < GUILD_PAGE then
				done(listed)
			elseif last and number < GUILD_PAGES then
				page(last, number + 1)
			else
				done(nil)
			end
		end)
		if not sent then
			if answered then
				error(problem, 0)
			end
			done(nil)
		end
	end
	page(nil, 1)
end

-- Live changes made after the request went out are newer than its answer.
local fn with_live(category, fetched, since)
	if not fetched then
		return nil
	end
	for id, change in pairs(live[category]) do
		if change.at >= since then
			fetched[id] = change.value or nil
		end
	end
	return fetched
end

local last_refresh = 0
local refreshing = false

-- What a refresh compares against: for a different account, or the first load, what was saved for
-- it. Already running, what's known now, to catch what the live events missed while suspended.
local fn baseline(account)
	if account != loaded_for then
		local saved = astral.storage.get(SNAPSHOT_PREFIX .. account)
		return type(saved) == "table" and saved or nil
	end
	return snapshot()
end

local fn apply(account, previous, seen, since)
	if account != loaded_for then
		-- Start from what was saved, so a category that failed to load keeps its old contents.
		local saved = previous or {}
		state = { friends = saved.friends or {}, guilds = saved.guilds or {}, groups = saved.groups or {} }
		if loaded_for then
			self_actions = {}
		end
		loaded_for = account
		me = account
	end
	if setting("offline", true) then
		diff(previous, seen, since)
	end
	state.friends = with_live("friends", seen.friends, since) or state.friends
	state.guilds = with_live("guilds", seen.guilds, since) or state.guilds
	live = { friends = {}, guilds = {} }
	last_refresh = astral.time.now_ms()
	save_soon()
end

local fn refresh(attempt)
	attempt = attempt or 1
	local fn retry()
		if attempt < REFRESH_ATTEMPTS then
			astral.time.after(REFRESH_RETRY_MS, || -> refresh(attempt + 1))
			return true
		end
		return false
	end
	local account = astral.discord.me()
	-- An empty server list usually means Discord hasn't connected yet, but after every retry it
	-- means an account in no servers.
	local out_of_retries = attempt >= REFRESH_ATTEMPTS
	if not account or (not cached_guilds() and not out_of_retries) then
		retry()
		return
	end
	if refreshing then
		return
	end
	refreshing = true
	local since = astral.time.now_ms()
	-- astral.discord.request reuses Discord's own last request, so it fails until Discord has
	-- called its API. Succeeding also means Discord is online; READY lands within a few seconds,
	-- and only then does the server cache stop being yesterday's copy from disk.
	astral.discord.request({ method = "GET", path = "/users/@me/relationships" }, fn(response)
		local parsed, friends = pcall(parse_relationships, response.ok and response.body or nil)
		friends = parsed and friends or nil
		if not friends then
			astral.log("Couldn't load relationships yet:", response.status, response.error)
			if retry() then
				refreshing = false
				return
			end
		end
		astral.time.after(SETTLE_MS, fn()
			local guilds = cached_guilds() or (out_of_retries and {} or nil)
			if account != astral.discord.me() or not guilds or in_background then
				-- In the background Discord may still be reconnecting, with its cache half loaded:
				-- the comparison waits for the next foreground, which refreshes again.
				refreshing = false
				last_refresh = 0
				return
			end
			local previous = baseline(account)
			local seen = { friends = friends, guilds = guilds }
			local missing = (setting("offline", true) and setting("guilds", true))
				and missing_guilds(previous, guilds, since)
				or {}
			if #missing == 0 then
				refreshing = false
				apply(account, previous, seen, since)
				return
			end
			listed_guilds(fn(listed)
				refreshing = false
				if account != astral.discord.me() or in_background then
					last_refresh = 0
					return
				end
				-- Put back each missing server Discord still lists, or all of them when it couldn't
				-- answer, so only confirmed removals are reported and the rest are checked again.
				for _, id in ipairs(missing) do
					if not listed or listed[id] then
						guilds[id] = named(previous.guilds[id]) or (listed and listed[id]) or true
					end
				end
				apply(account, previous, seen, since)
			end)
		end)
	end)
end

-- Live events ----------------------------------------------------------------

local fn on_relationship_change(data)
	local id = data.id or data.user_id or (type(data.user) == "table" and data.user.id)
	local kind = relationship_type(data.type)
	if not id or not kind then
		return
	end
	local existing = state.friends[id]
	state.friends[id] = {
		type = kind,
		name = user_name(data.user) or data.nickname or (existing?.name) or cached_user_name(id),
	}
	note_live("friends", id, state.friends[id])
	save_soon()
end

local fn on_relationship_remove(data)
	local id = data.id or data.user_id or (type(data.user) == "table" and data.user.id)
	if not id then
		return
	end
	local existing = state.friends[id]
	-- The event's own type first: what we stored may be older than a change we missed.
	local previous = relationship_type(data.type)
		or astral.discord.relationship(id)
		or (existing?.type)
	local name = (existing?.name) or user_name(data.user) or cached_user_name(id)
	state.friends[id] = nil
	note_live("friends", id, nil)
	save_soon()
	if by_self(id) then
		return
	end
	local kind = removal_kind(previous)
	if kind then
		report(kind, id, name, false)
	end
end

local fn on_guild_delete(data)
	-- `unavailable` means an outage, not a removal.
	if not data.id or data.unavailable then
		return
	end
	local known = state.guilds[data.id]
	local cached = astral.discord.guild(data.id)
	local name = named(known) or (cached?.name)
	state.guilds[data.id] = nil
	note_live("guilds", data.id, nil)
	save_soon()
	if not by_self(data.id) and (known or cached) then
		report(KIND.Guild, data.id, name, false)
	end
end

local fn on_channel_upsert(data)
	if data.id and data.type == GROUP_DM then
		reported_groups[data.id] = nil
		state.groups[data.id] = group_name(data) or named(state.groups[data.id]) or true
		save_soon()
	end
end

-- `certain` means the event itself says it was a group DM, even one READY never told us about.
local fn removed_from_group(id, certain, name)
	local known = state.groups[id]
	if reported_groups[id] or (known == nil and not certain) then
		return
	end
	reported_groups[id] = true
	state.groups[id] = nil
	save_soon()
	if not by_self(id) then
		report(KIND.Group, id, named(known) or name, false)
	end
end

local HANDLERS = {
	RELATIONSHIP_ADD = on_relationship_change,
	RELATIONSHIP_UPDATE = on_relationship_change,
	RELATIONSHIP_REMOVE = on_relationship_remove,
	GUILD_DELETE = on_guild_delete,
	CHANNEL_CREATE = on_channel_upsert,
	CHANNEL_UPDATE = on_channel_upsert,
	CHANNEL_DELETE = fn(data)
		if data.id and (data.type == GROUP_DM or state.groups[data.id] != nil) then
			removed_from_group(data.id, data.type == GROUP_DM, group_name(data))
		end
	end,
	CHANNEL_RECIPIENT_REMOVE = fn(data)
		local user = type(data.user) == "table" and data.user.id or data.user_id
		if data.channel_id and user and user == (me or astral.discord.me()) then
			removed_from_group(data.channel_id, true, nil)
		end
	end,
}

local event_types = {}
for name in pairs(HANDLERS) do
	event_types[#event_types + 1] = name
end
table.sort(event_types)

astral.events.on(astral.Event.Gateway, fn(event)
	local handler = HANDLERS[event.type]
	if not handler or type(event.data) != "table" then
		return nil
	end
	local current = astral.discord.me()
	if loaded_for and current and current != loaded_for then
		-- Another account signed in: these events aren't about the loaded one. Load the new one.
		refresh()
		return nil
	end
	handler(event.data)
	return nil
end, event_types)

astral.events.on(astral.Event.AppBackground, fn()
	in_background = true
	if save_timer then
		astral.time.cancel(save_timer)
		save_now()
	end
end)

astral.events.on(astral.Event.AppForeground, fn()
	in_background = false
	if astral.time.now_ms() - last_refresh >= REFRESH_THROTTLE_MS then
		refresh()
	end
end)

astral.time.after(REFRESH_RETRY_MS, refresh)

-- History sheet --------------------------------------------------------------

local fn history_items()
	local entries = history()
	local items = { { type = astral.SheetItemType.Text, text = t("HISTORY_SUBTITLE") } }
	if #entries == 0 then
		items[#items + 1] = { type = astral.SheetItemType.Text, text = t("HISTORY_EMPTY") }
		return items, false
	end
	for _, entry in ipairs(entries) do
		local keys = KIND_TEXT[entry.kind]
		if keys then
			local fallback = (entry.kind == KIND.Guild and t("UNKNOWN_SERVER"))
				or (entry.kind == KIND.Group and t("UNKNOWN_GROUP"))
				or t("UNKNOWN_USER")
			local line = t(keys[2], { name = entry.name or fallback })
			if entry.offline then
				line = line .. " " .. t("OFFLINE_SUFFIX")
			end
			items[#items + 1] = { type = astral.SheetItemType.Heading, text = t(keys[1]) }
			items[#items + 1] = {
				type = astral.SheetItemType.Text,
				text = line .. "\n" .. astral.time.iso(entry.at, { local_time = true }),
			}
		end
	end
	return items, true
end

local fn open_history()
	local items, any = history_items()
	local buttons = { { label = t("CLOSE"), action = "close" } }
	if any then
		table.insert(buttons, 1, { label = t("CLEAR"), action = "clear", style = astral.ButtonStyle.Danger })
	end
	items[#items + 1] = { type = astral.SheetItemType.Buttons, buttons = buttons }
	local sheet
	sheet = astral.ui.sheet({ title = t("HISTORY"), items = items, expanded = true }, fn(action)
		if action == "clear" then
			astral.storage.set(history_key(), {})
			sheet:close()
		elseif action == "close" then
			sheet:close()
		end
	end)
end

astral.settings.button("history", t("HISTORY"), open_history, { subtitle = t("HISTORY_SUBTITLE") })
