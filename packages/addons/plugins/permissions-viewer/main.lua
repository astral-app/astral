local t = astral.i18n.t
local build = astral.ui.build
local Permission, SheetColor = astral.Permission, astral.SheetColor

local ROLE, MEMBER = 0, 1
local THREADS = { [10] = true, [11] = true, [12] = true }
local EVERYTHING = -1
local OPAQUE = 0xFF000000
local ICON_SIZE = 20
local SMALL_TEXT = 12
local ROW_GAP = 12
local DOT = "●"

-- Discord's order, by what a permission is about.
local ORDER = {
	"VIEW_CHANNEL",
	"MANAGE_CHANNELS",
	"MANAGE_ROLES",
	"CREATE_GUILD_EXPRESSIONS",
	"MANAGE_GUILD_EXPRESSIONS",
	"VIEW_AUDIT_LOG",
	"VIEW_GUILD_INSIGHTS",
	"VIEW_CREATOR_MONETIZATION_ANALYTICS",
	"MANAGE_WEBHOOKS",
	"MANAGE_GUILD",
	"CREATE_INSTANT_INVITE",
	"CHANGE_NICKNAME",
	"MANAGE_NICKNAMES",
	"KICK_MEMBERS",
	"BAN_MEMBERS",
	"MODERATE_MEMBERS",
	"SEND_MESSAGES",
	"SEND_MESSAGES_IN_THREADS",
	"CREATE_PUBLIC_THREADS",
	"CREATE_PRIVATE_THREADS",
	"EMBED_LINKS",
	"ATTACH_FILES",
	"ADD_REACTIONS",
	"USE_EXTERNAL_EMOJIS",
	"USE_EXTERNAL_STICKERS",
	"MENTION_EVERYONE",
	"MANAGE_MESSAGES",
	"PIN_MESSAGES",
	"BYPASS_SLOWMODE",
	"MANAGE_THREADS",
	"READ_MESSAGE_HISTORY",
	"SEND_TTS_MESSAGES",
	"SEND_VOICE_MESSAGES",
	"SEND_POLLS",
	"CONNECT",
	"SPEAK",
	"STREAM",
	"USE_SOUNDBOARD",
	"USE_EXTERNAL_SOUNDS",
	"USE_VAD",
	"PRIORITY_SPEAKER",
	"MUTE_MEMBERS",
	"DEAFEN_MEMBERS",
	"MOVE_MEMBERS",
	"USE_APPLICATION_COMMANDS",
	"USE_EMBEDDED_ACTIVITIES",
	"USE_EXTERNAL_APPS",
	"REQUEST_TO_SPEAK",
	"CREATE_EVENTS",
	"MANAGE_EVENTS",
	"ADMINISTRATOR",
}

astral.settings.choice("permissionsSortOrder", t("SORT_ORDER"), {
	astral.settings.option("highest", t("HIGHEST_ROLE")),
	astral.settings.option("lowest", t("LOWEST_ROLE")),
}, "highest", { subtitle = t("SORT_ORDER_SUBTITLE") })

local fn has(bits, name)
	local bit = Permission[name]
	return bits & bit == bit
end

local fn sorted_roles(guild, kept)
	local roles = {}
	for id, role in pairs(guild.roles) do
		if not kept or kept[id] then
			roles[#roles + 1] = role
		end
	end
	table.sort(roles, fn(left, right)
		if left.position != right.position then
			return left.position > right.position
		end
		return left.id < right.id
	end)
	return roles
end

local fn role_color(role)
	local color = role?.colors?.primary_color or 0
	return color != 0 and OPAQUE | color or nil
end

local fn role_entry(role)
	return {
		id = role.id,
		name = role.name,
		color = role_color(role),
		granted = tonumber(role.permissions) or 0,
	}
end

local fn owner_entry(guild)
	return { id = guild.owner_id, name = t("OWNER"), granted = EVERYTHING }
end

local fn username(user_id)
	return astral.discord.user(user_id)?.username or t("UNKNOWN_USER")
end

local fn server_entries(guild)
	local entries = {}
	for sorted_roles(guild) as role do
		entries[#entries + 1] = role_entry(role)
	end
	return entries
end

local fn user_roles(guild, user_id)
	local member = astral.discord.member(guild.id, user_id)
	if not member then
		return nil
	end
	-- The role everyone has carries the server's own ID.
	local kept = { [guild.id] = true }
	for member.roles as id do
		kept[id] = true
	end
	return sorted_roles(guild, kept), member
end

local fn user_entries(guild, roles, user_id)
	local entries = {}
	for roles as role do
		entries[#entries + 1] = role_entry(role)
	end
	if guild.owner_id == user_id then
		entries[#entries + 1] = owner_entry(guild)
	end
	return entries
end

local fn overwrites_of(guild_id, channel_id)
	local channel = astral.discord.stored("channels", $"{guild_id}:{channel_id}")
	if THREADS[channel?.type] then
		channel_id = channel.parent_id
		channel = astral.discord.stored("channels", $"{guild_id}:{channel_id}")
	end
	return channel?.permission_overwrites
		or astral.discord.stored("channel_overwrites", $"{guild_id}:{channel_id}")
		or {}
end

local fn overwrite_entry(guild, overwrite)
	local entry = {
		id = overwrite.id,
		allow = tonumber(overwrite.allow) or 0,
		deny = tonumber(overwrite.deny) or 0,
	}
	if tonumber(overwrite.type) == MEMBER then
		entry.name = username(overwrite.id)
		entry.kind, entry.position = MEMBER, 0
	else
		local role = guild.roles[overwrite.id]
		entry.name, entry.color = role?.name or t("UNKNOWN_ROLE"), role_color(role)
		entry.kind, entry.position = ROLE, role?.position or -1
	end
	return entry
end

local fn channel_entries(guild, channel_id)
	local entries = {}
	for _, overwrite in ipairs(overwrites_of(guild.id, channel_id)) do
		entries[#entries + 1] = overwrite_entry(guild, overwrite)
	end
	table.sort(entries, fn(left, right)
		if left.kind != right.kind then
			return left.kind < right.kind
		end
		if left.position != right.position then
			return left.position > right.position
		end
		return left.id < right.id
	end)
	return entries
end

-- Whether an entry allows a permission, denies it, or leaves it as it is.
local fn decision(entry, name)
	if entry.granted then
		return has(entry.granted, name)
	end
	if has(entry.allow, name) then
		return true
	end
	if has(entry.deny, name) then
		return false
	end
	return nil
end

-- The role that gives each permission: with several, the one the setting puts first.
local fn granted_by(guild, roles, user_id)
	local is_lowest = astral.settings.values.permissionsSortOrder == "lowest"
	local first, last, step = 1, #roles, 1
	if is_lowest then
		first, last, step = last, first, -1
	end
	local grants = {}
	for ORDER as name do
		local source
		if guild.owner_id == user_id then
			source = { name = t("OWNER") }
		end
		for index = first, last, step do
			if source then
				break
			end
			local role = roles[index]
			if has(tonumber(role.permissions) or 0, name) then
				source = { name = role.name, color = role_color(role) }
			end
		end
		if source then
			grants[#grants + 1] = { name = name, source = source }
		end
	end
	return grants
end

local fn colored_name(entry)
	return build.row({ spacing = ROW_GAP }, {
		build.text(DOT, { color = entry.color or SheetColor.Muted }),
		build.text(entry.name, { grow = true }),
	})
end

local fn entry_row(entry, index)
	local row = colored_name(entry)
	row.action = $"open:{index}"
	return row
end

local fn permission_row(name, is_allowed)
	local icon = is_allowed and "circle_check" or "circle_x"
	return build.row({ spacing = ROW_GAP }, {
		build.icon(icon, {
			size = ICON_SIZE,
			color = is_allowed and SheetColor.Positive or SheetColor.Danger,
		}),
		build.text(t(name), {
			grow = true,
			label = $"{t(name)}, {t(is_allowed and "ALLOWED" or "DENIED")}",
		}),
	})
end

local fn grant_row(grant)
	return build.column({ spacing = 2 }, {
		build.text(t(grant.name)),
		build.text($"{DOT} {grant.source.name}", {
			size = SMALL_TEXT,
			color = grant.source.color or SheetColor.Muted,
		}),
	})
end

local fn entry_items(entry)
	local items = { build.button(t("BACK"), "back"), build.heading(entry.name) }
	local before = #items
	for ORDER as name do
		local is_allowed = decision(entry, name)
		if is_allowed != nil then
			items[#items + 1] = permission_row(name, is_allowed)
		end
	end
	if #items == before then
		items[#items + 1] = build.text(t("NO_PERMISSIONS"), { color = SheetColor.Muted })
	end
	items[#items + 1] = build.button(t("COPY_ID"), $"copy:{entry.id}")
	return items
end

local fn list_items(entries, grants)
	local items = {}
	if grants then
		items[1] = build.heading(t("ROLES"))
	end
	for index, entry in ipairs(entries) do
		items[#items + 1] = entry_row(entry, index)
	end
	if grants then
		items[#items + 1] = build.heading(t("PERMISSIONS"))
		for grants as grant do
			items[#items + 1] = grant_row(grant)
		end
	end
	if #items == 0 then
		items[1] = build.text(t("NO_PERMISSIONS"), { color = SheetColor.Muted })
	end
	return items
end

local fn show(title, entries, grants)
	astral.ui.mount(
			|state| -> {
				title = t("TITLE", { name = title }),
				expanded = true,
				items = state.entry
					and entry_items(entries[state.entry])
					or list_items(entries, grants),
			},
		{},
		{
			open = |_state, _value, index| -> { entry = tonumber(index) },
			back = || -> { entry = false },
			copy = fn(_state, _value, id)
				astral.ui.copy(id)
				astral.ui.toast(t("PERMISSIONS"), t("ID_COPIED"))
			end,
		}
	)
end

-- A profile's menu does not say which server it was opened in, so that is the one of the open chat.
local fn guild_of(menu)
	if menu.guild_id or not menu.user_id then
		return menu.guild_id
	end
	local channel_id = astral.ui.composer_channel()
	return channel_id and astral.discord.channel_guild(channel_id) or nil
end

local fn can_open(menu)
	local guild_id = guild_of(menu)
	return guild_id != nil and (not menu.user_id or astral.discord.member(guild_id, menu.user_id) != nil)
end

local fn open(menu)
	local guild_id = guild_of(menu)
	local guild = guild_id and astral.discord.guild(guild_id)
	if not guild then
		astral.ui.toast(t("PERMISSIONS"), t("UNAVAILABLE"))
	elseif menu.user_id then
		local roles, member = user_roles(guild, menu.user_id)
		if not roles then
			astral.ui.toast(t("PERMISSIONS"), t("UNAVAILABLE"))
			return
		end
		local name = (member.nick or "") != "" and member.nick or username(menu.user_id)
		show(name, user_entries(guild, roles, menu.user_id), granted_by(guild, roles, menu.user_id))
	elseif menu.channel_id then
		local name = astral.discord.stored("channels", $"{guild.id}:{menu.channel_id}")?.name
			or menu.title
		show(name, channel_entries(guild, menu.channel_id))
	else
		show(guild.name, server_entries(guild))
	end
end

astral.ui.menu_action(t("VIEW_PERMISSIONS"), open, {
	icon = "res://ic_mana_shield_user",
	menus = { "server", "channel", "user" },
	when = can_open,
})
