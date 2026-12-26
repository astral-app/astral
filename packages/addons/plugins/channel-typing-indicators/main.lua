local t = astral.i18n.t

local TYPING_MS = 10000
local EXPIRY_SLACK_MS = 100
local DOTS = 0xFF949BA4
local MAX_AVATARS = 3
local AVATAR_SIZE = 16
local AVATAR_OVERLAP = -4
local SHOW_DOTS = 1
local DOT_COUNT = 3
local DOT_PULSE_MS = 1200
local DOT_STAGGER_MS = 200
local SHOW_AVATARS = 2
local APPEARANCES = { both = SHOW_DOTS | SHOW_AVATARS, dots = SHOW_DOTS, avatars = SHOW_AVATARS }

local settings = astral.settings.section(t("CHANNEL_TYPING_INDICATORS"))
settings:choice("appearance", t("APPEARANCE"), {
	astral.settings.option("both", t("APPEARANCE_BOTH")),
	astral.settings.option("dots", t("APPEARANCE_DOTS")),
	astral.settings.option("avatars", t("APPEARANCE_AVATARS")),
}, "both")
settings:switch("current", t("INCLUDE_CURRENT_CHANNEL"), true, t("INCLUDE_CURRENT_CHANNEL_SUBTITLE"))
settings:switch("muted", t("INCLUDE_MUTED_CHANNELS"), false, t("INCLUDE_MUTED_CHANNELS_SUBTITLE"))
settings:switch("ignored", t("INCLUDE_IGNORED_USERS"), false, t("INCLUDE_IGNORED_USERS_SUBTITLE"))
settings:switch("blocked", t("INCLUDE_BLOCKED_USERS"), false, t("INCLUDE_BLOCKED_USERS_SUBTITLE"))

local typing = {}
local expiry_timer

local fn hidden_user(user)
	if not astral.settings.get("blocked", false) and astral.discord.relationship(user) == "blocked" then
		return true
	end
	return not astral.settings.get("ignored", false) and astral.discord.ignored(user)
end

local fn typers(channel, now)
	local users = {}
	for user, until_ms in typing[channel] or {} do
		if until_ms > now and not hidden_user(user) then
			users[#users + 1] = user
		end
	end
	table.sort(users)
	return users
end

local schedule_expiry

local fn expire()
	local now = astral.time.now_ms()
	expiry_timer = nil
	for channel, users in typing do
		local stopped = false
		for user, until_ms in users do
			if until_ms <= now then
				users[user] = nil
				stopped = true
			end
		end
		if next(users) == nil then
			typing[channel] = nil
		end
		if stopped then
			astral.ui.refresh({ channel = channel })
		end
	end
	schedule_expiry()
end

fn schedule_expiry()
	if expiry_timer then
		return
	end
	local soonest
	for _, users in typing do
		for _user, until_ms in users do
			soonest = math.min(soonest or until_ms, until_ms)
		end
	end
	if soonest then
		expiry_timer = astral.time.after(math.max(soonest - astral.time.now_ms(), 0) + EXPIRY_SLACK_MS, expire)
	end
end

local fn avatar_url(id)
	local user = astral.discord.user(id)
	return astral.discord.avatar_url({ id = id, avatar = user?.avatar }, { size = 64 })
end

local PROFILE_ACTION = "profile"
local TYPING_ACTION = "typing"

local fn display_name(id, guild)
	local member = guild and astral.discord.member(guild, id)
	if member and type(member.nick) == "string" and member.nick != "" then
		return member.nick
	end
	local user = astral.discord.user(id)
	return user and (user.global_name or user.username) or t("SOMEONE")
end

local fn typing_text(users, guild)
	local names = {}
	for index = 1, math.min(#users, 3) do
		names[index] = display_name(users[index], guild)
	end
	local key = ({ "TYPING_ONE", "TYPING_TWO", "TYPING_THREE" })[#users] or "TYPING_SEVERAL"
	return (t(key):gsub("{(%a)}", |slot| -> names[slot:byte() - ("a"):byte() + 1] or ""))
end

local fn avatars(users)
	local nodes = {}
	for index = 1, math.min(#users, MAX_AVATARS) do
		nodes[index] = {
			type = astral.InsertNodeType.Image,
			icon = avatar_url(users[index]),
			cover = true,
			width = AVATAR_SIZE,
			height = AVATAR_SIZE,
			radius = AVATAR_SIZE / 2,
			margin = index > 1 and { AVATAR_OVERLAP, 0, 0, 0 } or 0,
			action = PROFILE_ACTION .. index,
		}
	end
	return nodes
end

local fn indicator(users, label)
	local mode = APPEARANCES[astral.settings.get("appearance", "both")] or APPEARANCES.both
	local children = {}
	if mode & SHOW_AVATARS != 0 then
		for _, node in ipairs(avatars(users)) do
			children[#children + 1] = node
		end
	end
	if mode & SHOW_DOTS != 0 then
		local dots = {}
		for index = 1, DOT_COUNT do
			dots[#dots + 1] = {
				type = astral.InsertNodeType.Text,
				text = "•",
				color = DOTS,
				size = 13,
				bold = true,
				pulse = DOT_PULSE_MS,
				pulse_delay = (index - 1) * DOT_STAGGER_MS,
				margin = (index == 1 and #children > 0) and { 4, 0, 0, 0 } or { 1, 0, 0, 0 },
			}
		end
		if #users > 1 and mode == SHOW_DOTS then
			dots[#dots + 1] = {
				type = astral.InsertNodeType.Text,
				text = tostring(#users),
				color = DOTS,
				size = 13,
				bold = true,
				margin = { 4, 0, 0, 0 },
			}
		end
		children[#children + 1] = {
			type = astral.InsertNodeType.View,
			row = true,
			action = TYPING_ACTION,
			label = label,
			children = dots,
		}
	end
	return { type = astral.InsertNodeType.View, row = true, children = children }
end

local fn redraw(channel, user)
	local shown = astral.settings.get("muted", false) or not astral.discord.muted(channel)
	if shown and not hidden_user(user) then
		astral.ui.refresh({ channel = channel })
	end
end

local fn started(channel, user)
	local users = typing[channel] or {}
	local now = astral.time.now_ms()
	local shown_until = users[user] or 0
	typing[channel] = users
	users[user] = now + TYPING_MS
	schedule_expiry()
	if shown_until <= now then
		redraw(channel, user)
	end
end

local fn stopped(channel, user)
	local users = typing[channel]
	if users and users[user] then
		users[user] = nil
		redraw(channel, user)
	end
end

astral.events.on(astral.Event.Gateway, fn(event)
	local data = event.data
	if event.type == astral.DispatchType.TypingStart then
		if data.user_id != astral.discord.me() then
			started(data.channel_id, data.user_id)
		end
	elseif type(data.author) == "table" then
		stopped(data.channel_id, data.author.id)
	end
	return nil
end, { astral.DispatchType.TypingStart, astral.DispatchType.MessageCreate })

local fn visible(channel, node)
	if not astral.settings.get("current", true) and channel == node.channel_id then
		return false
	end
	return astral.settings.get("muted", false) or not astral.discord.muted(channel)
end

astral.ui.insert({ id = "navigation.channel:", around = { { type = astral.PatchNodeType.Image }, { type = astral.PatchNodeType.Text } } }, fn(node)
	local channel = node.key
	if not visible(channel, node) then
		return nil
	end
	local users = typers(channel, astral.time.now_ms())
	if #users == 0 then
		return nil
	end
	return indicator(users, typing_text(users, astral.discord.channel_guild(node.key)))
end, fn(node, action)
	local users = typers(node.key, astral.time.now_ms())
	local avatar = math.tointeger(tonumber(action:sub(#PROFILE_ACTION + 1)))
	if action:sub(1, #PROFILE_ACTION) == PROFILE_ACTION and avatar and users[avatar] then
		astral.ui.open("discord://-/users/" .. users[avatar])
	elseif #users > 0 then
		astral.ui.tooltip(typing_text(users, astral.discord.channel_guild(node.key)))
	end
end)

for _, key in ipairs({ "appearance", "current", "muted", "ignored", "blocked" }) do
	astral.settings.on_change(key, astral.ui.refresh)
end
