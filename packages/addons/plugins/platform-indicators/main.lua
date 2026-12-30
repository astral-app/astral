local t = astral.i18n.t
local Pill = astral.Pill

local PLATFORMS = { "desktop", "mobile", "web", "embedded", "vr" }
local LABELS = {
	desktop = "PLATFORM_DESKTOP",
	mobile = "PLATFORM_MOBILE",
	web = "PLATFORM_WEB",
	embedded = "PLATFORM_EMBEDDED",
	vr = "PLATFORM_VR",
}
local STATUS_COLORS = {
	online = 0xFF23A55A,
	idle = 0xFFF0B232,
	dnd = 0xFFF23F43,
	offline = 0xFF80848E,
}
local ICON_SIZE = 16
local ICON_GAP = 4
local MEMBER_NAMES = {
	{ id = "channel.details.member:", path = ">+>" },
	{ id = "channel.details.member:", path = ">>>>+>" },
	{ id = "channel.details.member:", path = ">>>>>+>" },
}
local DM_ROW = "dm.row:"
-- The second finds the name of a row without a message preview, which has one box less.
local DM_ROW_NAMES = {
	{ id = DM_ROW, path = ">+>>" },
	{ id = DM_ROW, nearest = { type = astral.PatchNodeType.Text }, path = "^" },
}
local DM_ROW_BOXES = 3
-- Discord puts the messages of the chat it starts with two boxes closer to the header.
local DM_HEADER_NAMES = {
	{ id = "chat.timeline:", path = "^^^^^^>>>+>+>+>" },
	{ id = "chat.timeline:", path = "^^^^>>>+>+>+>" },
}
local PROFILE_NAME = { id = "Avatar", nearest = { type = "flow" }, path = "^" }
local PROFILE_GAP = 6
local MAX_TRACKED = 4096
local MOST_REDRAWN = 16
local DIRECT_MESSAGE = 1
local MEMBER_LIST_UPDATE = "GUILD_MEMBER_LIST_UPDATE"
local NO_GUILD = "00000000000000000000"

local section = astral.settings.section(t("SHOW_INDICATORS"))
section:switch("memberList", t("MEMBER_LIST"), true, t("MEMBER_LIST_SUBTITLE"))
section:switch("directMessages", t("DIRECT_MESSAGES"), true, t("DIRECT_MESSAGES_SUBTITLE"))
section:switch("profiles", t("PROFILES"), true, t("PROFILES_SUBTITLE"))
section:switch("messages", t("MESSAGES"), true, t("MESSAGES_SUBTITLE"))
astral.settings
	.section(t("STATUS"))
	:switch("colorMobileIndicator", t("COLOR_MOBILE_INDICATOR"), false, t("COLOR_MOBILE_INDICATOR_SUBTITLE"))

local presences = astral.cache.lru(MAX_TRACKED)
local dm_users, user_dms = {}, {}

local fn same_statuses(left, right)
	if left == nil or #left != #right then
		return false
	end
	for index, entry in ipairs(left) do
		if entry.platform != right[index].platform or entry.status != right[index].status then
			return false
		end
	end
	return true
end

local fn remember(user_id, client_status)
	if type(user_id) != "string" or type(client_status) != "table" then
		return false
	end
	local statuses = {}
	for _, platform in ipairs(PLATFORMS) do
		local status = client_status[platform]
		if type(status) == "string" and status != "offline" then
			statuses[#statuses + 1] = { platform = platform, status = status }
		end
	end
	if same_statuses(presences:get(user_id), statuses) then
		return false
	end
	presences:set(user_id, statuses)
	return true
end

local fn remember_entry(entry)
	if type(entry) != "table" then
		return
	end
	local user_id = entry.user_id or (type(entry.user) == "table" and entry.user.id)
	return remember(user_id, entry.client_status) and user_id or nil
end

local fn remember_merged(merged)
	if type(merged) != "table" then
		return
	end
	for _, friend in ipairs(merged.friends or {}) do
		remember_entry(friend)
	end
	for _, guild in ipairs(merged.guilds or {}) do
		for _position, presence in ipairs(type(guild) == "table" and guild or {}) do
			remember_entry(presence)
		end
	end
end

-- Discord sends the platforms of a server's members with its member list, not as presences.
local fn remember_member_list(list)
	local changed = {}
	for _, op in ipairs(list.ops or {}) do
		for _position, item in ipairs(op.items or { op.item }) do
			local member = item.member
			local user_id = member?.user?.id
			if user_id and remember(user_id, member.presence?.client_status) then
				changed[#changed + 1] = user_id
			end
		end
	end
	return changed
end

local fn remember_sessions(user_id, sessions)
	local client_status = {}
	for _, session in ipairs(type(sessions) == "table" and sessions or {}) do
		local info = type(session) == "table" and session.client_info
		local client = type(info) == "table" and info.client or nil
		if type(client) == "string" and LABELS[client] and type(session.status) == "string" and client_status[client] != "online" then
			client_status[client] = session.status
		end
	end
	return remember(user_id, client_status)
end

-- Discord keeps its direct messages on the phone and leaves them out of READY.
local fn dm_user(channel_id)
	if dm_users[channel_id] == nil then
		local channel = astral.discord.stored("channels", $"{NO_GUILD}:{channel_id}")
		if channel then
			local user_id = channel.type == DIRECT_MESSAGE
				and (channel.recipient_ids?[1] or channel.recipients?[1]?.id)
				or false
			dm_users[channel_id] = user_id
			if user_id then
				user_dms[user_id] = channel_id
			end
		end
	end
	return dm_users[channel_id]
end

local fn show_mobile(entry)
	local client_status = type(entry) == "table" and entry.client_status
	if type(client_status) != "table" then
		return false
	end
	local mobile = client_status.mobile
	if (mobile != "idle" and mobile != "dnd") or client_status.desktop == "online" then
		return false
	end
	client_status.mobile = "online"
	return true
end

local fn show_mobile_merged(merged)
	local changed = false
	if type(merged) != "table" then
		return false
	end
	for _, friend in ipairs(merged.friends or {}) do
		changed = show_mobile(friend) or changed
	end
	for _, guild in ipairs(merged.guilds or {}) do
		for _position, presence in ipairs(type(guild) == "table" and guild or {}) do
			changed = show_mobile(presence) or changed
		end
	end
	return changed
end

local fn color_mobile(event, data)
	if astral.settings.values.colorMobileIndicator != true then
		return false
	end
	if event.type == astral.DispatchType.Ready or event.type == astral.DispatchType.ReadySupplemental then
		return show_mobile_merged(data.merged_presences)
	elseif event.type == astral.DispatchType.PresenceUpdate then
		return show_mobile(data)
	end
	return false
end

local me

-- A direct message row answers to its channel, not to the user it is with.
local fn redraw_user(user_id)
	if user_id then
		astral.ui.refresh({ user = user_id, channel = user_dms[user_id] })
	end
end

astral.events.on(astral.Event.Gateway, fn(event)
	local data = type(event.data) == "table" and event.data or {}
	if event.type == astral.DispatchType.Ready then
		me = type(data.user) == "table" and data.user.id or me
		remember_merged(data.merged_presences)
		remember_sessions(me, data.sessions)
		astral.ui.refresh()
	elseif event.type == astral.DispatchType.ReadySupplemental then
		remember_merged(data.merged_presences)
		astral.ui.refresh()
	elseif event.type == astral.DispatchType.SessionsReplace then
		redraw_user(remember_sessions(me, data) and me)
	elseif event.type == MEMBER_LIST_UPDATE then
		local changed = remember_member_list(data)
		if #changed > MOST_REDRAWN then
			astral.ui.refresh()
		else
			for _, user_id in ipairs(changed) do
				redraw_user(user_id)
			end
		end
	else
		redraw_user(remember_entry(data))
	end
	return color_mobile(event, data) and data or nil
end, { astral.DispatchType.Ready, astral.DispatchType.ReadySupplemental, astral.DispatchType.PresenceUpdate, astral.DispatchType.SessionsReplace, MEMBER_LIST_UPDATE })

local fn icon_path(platform)
	return $"assets/{platform}.png"
end

local fn status_color(entry)
	return STATUS_COLORS[entry.status] or STATUS_COLORS.offline
end

astral.ui.decorate(astral.Target.MessageAuthor, fn(node)
	if astral.settings.values.messages == false or not node.user_id then
		return nil
	end
	local pills = {}
	for _, entry in ipairs(presences:get(node.user_id) or {}) do
		pills[#pills + 1] = Pill(t(LABELS[entry.platform]), { icon = icon_path(entry.platform), tint = status_color(entry) })
	end
	return #pills > 0 and pills or nil
end)

local fn platform_icons(user_id)
	local icons = {}
	for _, entry in ipairs(presences:get(user_id) or {}) do
		icons[#icons + 1] = {
			type = astral.InsertNodeType.Image,
			icon = icon_path(entry.platform),
			label = t(LABELS[entry.platform]),
			color = status_color(entry),
			width = ICON_SIZE,
			height = ICON_SIZE,
			margin = { #icons > 0 and ICON_GAP or 0, 0, 0, 0 },
		}
	end
	return #icons > 0 and icons or nil
end

local fn icon_row(user_id, margin)
	local icons = user_id and platform_icons(user_id)
	return icons and {
		type = astral.InsertNodeType.View,
		row = true,
		fixed = true,
		align = astral.Align.Center,
		margin = margin,
		children = icons,
	} or nil
end

local profile_user

astral.ui.relabel(astral.Target.ProfileName, fn(node)
	if node.user_id and node.user_id != profile_user then
		profile_user = node.user_id
		astral.time.after(0, || -> redraw_user(profile_user))
	end
	return nil
end)

astral.ui.insert(PROFILE_NAME, fn()
	if astral.settings.values.profiles == false then
		return nil
	end
	return icon_row(profile_user, { 0, PROFILE_GAP, 0, 0 })
end)

for _, name in ipairs(MEMBER_NAMES) do
	astral.ui.insert(name, fn(node)
		if astral.settings.values.memberList == false then
			return nil
		end
		return icon_row(node.key, { ICON_GAP, 0, 0, 0 })
	end)
end

local fn dm_icons(channel_id)
	if astral.settings.values.directMessages == false or not channel_id then
		return nil
	end
	return icon_row(dm_user(channel_id), { ICON_GAP, 0, 0, 0 })
end

-- The name gets a box of its own while its direct message is open, and icons in that box would go under the name.
local fn beside_name(id)
	local node = astral.ui.node(id)
	if node?.type == astral.PatchNodeType.Text then
		return false
	end
	for _ = 1, DM_ROW_BOXES do
		node = node?.parent and astral.ui.node(node.parent)
		if node?.identifier?:find(DM_ROW, 1, true) == 1 then
			return true
		end
	end
	return false
end

for _, name in ipairs(DM_ROW_NAMES) do
	astral.ui.insert(name, |node| -> beside_name(node.node) and dm_icons(node.key) or nil)
end

for _, name in ipairs(DM_HEADER_NAMES) do
	astral.ui.insert(name, |node| -> dm_icons(node.key:match("%d+$")))
end

for _, key in ipairs({ "memberList", "directMessages", "profiles", "messages" }) do
	astral.settings.on_change(key, fn()
		astral.ui.refresh()
	end)
end
