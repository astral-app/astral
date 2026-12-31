local t = astral.i18n.t

local HISTORY_KEY = "history"
local HISTORY_LIMIT = 50
local SELF_ACTION_MS = 30000
local GROUP_DM = 3
-- Losing most of a list at once is more likely a partial answer than real removals.
local SUSPICIOUS_MINIMUM = 5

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

local in_background = false
local self_actions = {}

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

local fn group_name(channel)
	if channel.name and channel.name != "" then
		return channel.name
	end
	local names = {}
	for _, id in ipairs(channel.recipient_ids or {}) do
		names[#names + 1] = cached_user_name(id)
	end
	return #names > 0 and table.concat(names, ", ") or nil
end

-- History --------------------------------------------------------------------

local fn history_key()
	local account = astral.discord.me()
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

local REMOVAL_KIND = {
	[astral.Relationship.Friend] = KIND.Friend,
	[astral.Relationship.Incoming] = KIND.Cancelled,
	[astral.Relationship.Outgoing] = KIND.Declined,
}

-- Following ------------------------------------------------------------------

local fn worth_telling(rows, change)
	if not change.away then
		return true
	end
	if #change.removed >= SUSPICIOUS_MINIMUM and #change.removed > rows:count() then
		astral.log($"Skipping {#change.removed} removals at once: that looks like partial data")
		return false
	end
	return setting("offline", true)
end

local fn follow(options, describe)
	local rows
	options.on_change = fn(change)
		if not worth_telling(rows, change) then
			return
		end
		for _, row in ipairs(change.removed) do
			local kind, name = describe(row, change.away)
			if kind and not by_self(row.id) then
				report(kind, row.id, name, change.away)
			end
		end
	end
	rows = astral.live(options)
end

follow({
	from = astral.LiveSource.Relationships,
	where = |relationship| -> REMOVAL_KIND[relationship.type] != nil,
	remember = "friends",
}, fn(friend)
	return REMOVAL_KIND[friend.type], user_name(friend.user) or friend.nickname or cached_user_name(friend.id)
end)

follow({ from = astral.LiveSource.Servers, remember = "servers" }, fn(server)
	return KIND.Guild, server.name
end)

-- A group left on another device looks the same as being removed, so only live removals are told.
follow({
	from = astral.LiveSource.PrivateChannels,
	where = |channel| -> channel.type == GROUP_DM,
}, fn(group, away)
	return not away and KIND.Group or nil, group_name(group)
end)

astral.events.on(astral.Event.AppBackground, fn()
	in_background = true
end)

astral.events.on(astral.Event.AppForeground, fn()
	in_background = false
end)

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
