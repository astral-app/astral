local t = astral.i18n.t

local COLORS = {
	online = 0xFF23A55A,
	idle = 0xFFF0B232,
	dnd = 0xFFF23F43,
	streaming = 0xFF593695,
}
local OFFLINE_COLOR = 0xFF80848E
local OFFLINE = { offline = true, invisible = true }
local STREAMING_ACTIVITY = 1
local MAX_TRACKED = 4096
local AVATAR_SOURCES = {
	"https://cdn.discordapp.com/avatars/",
	"https://media.discordapp.net/avatars/",
	"https://cdn.discordapp.com/guilds/",
}
local STATUS_DOT = "res://rn_status_"

astral.settings.switch("keepDot", t("KEEP_DOT"), false, { subtitle = t("KEEP_DOT_SUBTITLE") })
astral.settings.number("thickness", t("THICKNESS"), {
	min = 1,
	max = 4,
	step = 1,
	default = 2,
	subtitle = t("THICKNESS_SUBTITLE"),
})
astral.settings.switch("offline", t("OFFLINE"), false, { subtitle = t("OFFLINE_SUBTITLE") })

local statuses, tracked, me = {}, 0, nil

local fn status_of(presence)
	for _, activity in ipairs(type(presence.activities) == "table" and presence.activities or {}) do
		if type(activity) == "table" and activity.type == STREAMING_ACTIVITY then
			return "streaming"
		end
	end
	return presence.status
end

local fn remember(user_id, status)
	if type(user_id) != "string" or type(status) != "string" then
		return
	end
	if statuses[user_id] == nil then
		if tracked >= MAX_TRACKED then
			statuses, tracked = {}, 0
		end
		tracked += 1
	end
	statuses[user_id] = status
end

local fn remember_presence(presence)
	if type(presence) != "table" then
		return
	end
	local user_id = presence.user_id or (type(presence.user) == "table" and presence.user.id)
	remember(user_id, status_of(presence))
end

local fn remember_merged(merged)
	if type(merged) != "table" then
		return
	end
	for _, friend in ipairs(merged.friends or {}) do
		remember_presence(friend)
	end
	for _, guild in ipairs(merged.guilds or {}) do
		for _position, presence in ipairs(type(guild) == "table" and guild or {}) do
			remember_presence(presence)
		end
	end
end

local fn remember_sessions(sessions)
	local chosen
	for _, session in ipairs(type(sessions) == "table" and sessions or {}) do
		if type(session) == "table" and (chosen == nil or session.session_id == "all") then
			chosen = session
		end
	end
	if chosen then
		remember(me, status_of(chosen))
	end
end

astral.events.on(astral.Event.Gateway, fn(event)
	local data = type(event.data) == "table" and event.data or {}
	if event.type == astral.DispatchType.Ready then
		me = type(data.user) == "table" and data.user.id or me
		remember_merged(data.merged_presences)
		remember_sessions(data.sessions)
	elseif event.type == astral.DispatchType.ReadySupplemental then
		remember_merged(data.merged_presences)
	elseif event.type == astral.DispatchType.SessionsReplace then
		remember_sessions(data)
	else
		remember_presence(data)
	end
	astral.ui.refresh()
end, {
	astral.DispatchType.Ready,
	astral.DispatchType.ReadySupplemental,
	astral.DispatchType.PresenceUpdate,
	astral.DispatchType.SessionsReplace,
})

local fn ring_color(status)
	if type(status) != "string" then
		return nil
	end
	if OFFLINE[status] then
		return astral.settings.values.offline == true and OFFLINE_COLOR or nil
	end
	return COLORS[status]
end

local fn user_of(key)
	key = tostring(key or "")
	return key:match("^%d+/users/(%d+)/avatars/") or key:match("^(%d+)/[^/]+$")
end

local fn ring(node)
	local color = ring_color(statuses[user_of(node.key)])
	if not color then
		return nil
	end
	return {
		border_color = color,
		border_width = tonumber(astral.settings.values.thickness) or 2,
		no_holes = astral.settings.values.keepDot != true,
	}
end

for _, source in ipairs(AVATAR_SOURCES) do
	astral.ui.patch({ source = source }, ring)
end

local fn hide_dot()
	if astral.settings.values.keepDot != true then
		return { opacity = 0 }
	end
end

astral.ui.patch({ source = STATUS_DOT, path = "^" }, hide_dot)

for _, key in ipairs({ "keepDot", "thickness", "offline" }) do
	astral.settings.on_change(key, fn()
		astral.ui.refresh()
	end)
end
