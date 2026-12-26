local t = astral.i18n.t

local CHECKED = 0xFF5865F2
local UNCHECKED = 0x33FFFFFF
local ROW_BACKGROUND = 0x1FFFFFFF
local FRIEND = 1
local MAX_ROWS = 200
local LISTED_CHANNEL_TYPES = { [0] = true, [2] = true, [4] = true, [5] = true, [13] = true, [15] = true, [16] = true }

local fn listed(key)
	local ids, order = {}, {}
	for id in tostring(astral.settings.get(key, "") or ""):gmatch("%d+") do
		if not ids[id] then
			ids[id] = true
			order[#order + 1] = id
		end
	end
	return ids, order
end

local fn toggle(key, id)
	local ids, order = listed(key)
	local kept = {}
	for _, entry in ipairs(order) do
		if entry != id then
			kept[#kept + 1] = entry
		end
	end
	if not ids[id] then
		kept[#kept + 1] = id
	end
	astral.settings.set(key, table.concat(kept, ","))
end

local fn check_row(entry, checked)
	return {
		type = astral.SheetItemType.Row,
		background = ROW_BACKGROUND,
		radius = 12,
		padding = 14,
		action = entry.action,
		items = {
			{ type = astral.SheetItemType.Text, text = entry.name, bold = true, grow = true, lines = 1 },
			{
				type = astral.SheetItemType.Text,
				text = checked and "✓" or "",
				color = checked and CHECKED or UNCHECKED,
				bold = true,
			},
		},
	}
end

local fn note(text)
	return { type = astral.SheetItemType.Text, text = text, color = astral.SheetColor.Muted, size = 13 }
end

local fn user_name(id)
	local user = astral.discord.user(id)
	if type(user) != "table" then
		return id
	end
	return user.global_name or user.username or id
end

local fn guild_name(id)
	local guild = astral.discord.guild(id)
	return type(guild) == "table" and guild.name or id
end

local fn channel_name(id)
	local guild_id = astral.discord.channel_guild(id)
	local record = guild_id and astral.discord.stored("channels", $"{guild_id}:{id}")
	return type(record) == "table" and record.name and $"#{record.name}" or id
end

local fn friends()
	local entries = {}
	for _, row in ipairs(astral.discord.stored_scan("relationships", nil, MAX_ROWS) or {}) do
		local value = type(row) == "table" and row.value or nil
		local id = type(value) == "table" and (value.id or value.user_id) or nil
		if type(value) == "table" and type(id) == "string" and value.type == FRIEND then
			entries[#entries + 1] = { id = id, name = user_name(id) }
		end
	end
	return entries
end

local fn guild_channels(guild_id)
	local entries = {}
	for _, row in ipairs(astral.discord.stored_scan("channels", guild_id, MAX_ROWS) or {}) do
		local value = type(row) == "table" and row.value or nil
		if type(value) == "table" and LISTED_CHANNEL_TYPES[value.type] and type(value.id) == "string" then
			entries[#entries + 1] = { id = value.id, name = $"#{value.name or value.id}", position = value.position or 0 }
		end
	end
	table.sort(entries, |a, b| -> a.position < b.position)
	return entries
end

local fn merged(key, candidates, name_of)
	local ids, order = listed(key)
	local seen, entries = {}, {}
	for _, id in ipairs(name_of and order or {}) do
		seen[id] = true
		entries[#entries + 1] = { id = id, name = name_of(id) }
	end
	for _, entry in ipairs(candidates) do
		if not seen[entry.id] then
			seen[entry.id] = true
			entries[#entries + 1] = entry
		end
	end
	return entries, ids
end

local fn picker_sheet(title, entries, ids, extra)
	local items = extra and { note(extra) } or {}
	for index, entry in ipairs(entries) do
		entry.action = astral.names.make("toggle", index)
		items[#items + 1] = check_row(entry, ids[entry.id] == true)
	end
	if #entries == 0 then
		items[#items + 1] = note(t("PICKER_EMPTY"))
	end
	return { title = title, expanded = true, items = items }
end

local fn open_list(title, key, load, name_of, extra)
	local entries, ids = merged(key, load(), name_of)
	local sheet
	sheet = astral.ui.sheet(picker_sheet(title, entries, ids, extra), fn(action)
		local index = astral.names.read(action, "toggle")
		local entry = index and entries[index]
		if entry then
			toggle(key, entry.id)
			ids = listed(key)
			sheet:update(picker_sheet(title, entries, ids, extra))
		end
	end)
end

local fn open_users()
	open_list(t("IGNORE_USERS"), "ignoreUsers", friends, user_name, t("IGNORE_USERS_SUBTITLE"))
end

local fn open_guilds()
	open_list(t("IGNORE_GUILDS"), "ignoreGuilds", astral.discord.guilds, guild_name, t("IGNORE_GUILDS_SUBTITLE"))
end

local fn open_channels()
	local _, order = listed("ignoreChannels")
	local guilds = astral.discord.guilds()
	local items = { note(t("IGNORE_CHANNELS_SUBTITLE")) }
	for index, id in ipairs(order) do
		items[#items + 1] = check_row({ name = channel_name(id), action = astral.names.make("listed", index) }, true)
	end
	for index, guild in ipairs(guilds) do
		items[#items + 1] = {
			type = astral.SheetItemType.Row,
			background = ROW_BACKGROUND,
			radius = 12,
			padding = 14,
			action = astral.names.make("guild", index),
			items = {
				{ type = astral.SheetItemType.Text, text = guild.name, bold = true, grow = true, lines = 1 },
				{ type = astral.SheetItemType.Text, text = "›", color = astral.SheetColor.Muted },
			},
		}
	end
	local sheet
	sheet = astral.ui.sheet({ title = t("IGNORE_CHANNELS"), expanded = true, items = items }, fn(action)
		local listed_index = astral.names.read(action, "listed")
		local guild_index = astral.names.read(action, "guild")
		if listed_index and order[listed_index] then
			toggle("ignoreChannels", order[listed_index])
			sheet:close()
			open_channels()
		elseif guild_index and guilds[guild_index] then
			local guild = guilds[guild_index]
			sheet:close()
			open_list(guild.name, "ignoreChannels", || -> guild_channels(guild.id))
		end
	end)
end

local fn count_detail(key)
	local _, order = listed(key)
	return #order > 0 and tostring(#order) or nil
end

return {
	open_users = open_users,
	open_guilds = open_guilds,
	open_channels = open_channels,
	count_detail = count_detail,
	channel_name = channel_name,
}
