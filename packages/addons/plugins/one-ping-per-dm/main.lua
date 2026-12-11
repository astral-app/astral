local t = astral.i18n.t

local MESSAGE_SOUND = "message1"
local TARGET_MAX_AGE_MS = 10000
local USER_DM = 1
local GROUP_DM = 3

local settings = astral.settings.section(t("ONE_PING_PER_DM"))
settings:choice("channel_to_affect", t("DMS_TO_AFFECT"), {
	astral.settings.option("both_dms", t("BOTH_DMS")),
	astral.settings.option("user_dm", t("USER_DMS")),
	astral.settings.option("group_dm", t("GROUP_DMS")),
}, "both_dms")
settings:switch("allow_mentions", t("ALLOW_MENTIONS"), false, t("ALLOW_MENTIONS_SUBTITLE"))
settings:switch("allow_everyone", t("ALLOW_EVERYONE"), false, t("ALLOW_EVERYONE_SUBTITLE"))

local channel_types = {}
local first_unread = {}
local latest

local fn at_or_after(id, other)
	if #id ~= #other then
		return #id > #other
	end
	return id >= other
end

local fn affected(channel)
	local scope = astral.settings.get("channel_to_affect", "both_dms")
	local kind = channel_types[channel] or USER_DM
	if kind == USER_DM then
		return scope ~= "group_dm"
	end
	if kind == GROUP_DM then
		return scope ~= "user_dm"
	end
	return false
end

local fn may_ping(message)
	if not affected(message.channel_id) then
		return true
	end
	if astral.settings.get("allow_mentions", false) and message.mentioned then
		return true
	end
	if astral.settings.get("allow_everyone", false) and message.everyone then
		return true
	end
	local oldest = first_unread[message.channel_id]
	return oldest == nil or oldest == message.message_id
end

local fn note_message(message)
	if not message.direct then
		return
	end
	if message.from_me or message.open then
		first_unread[message.channel_id] = nil
		return
	end
	first_unread[message.channel_id] = first_unread[message.channel_id] or message.message_id
	latest = { message = message, at = astral.time.now_ms() }
end

local fn note_ack(data)
	local oldest = first_unread[data.channel_id]
	if oldest and type(data.message_id) == "string" and at_or_after(data.message_id, oldest) then
		first_unread[data.channel_id] = nil
	end
end

astral.events.on(astral.Event.MessageCreate, note_message)

astral.events.on(astral.Event.Gateway, fn(event)
	local data = event.data
	if type(data) ~= "table" or type(data.channel_id) ~= "string" then
		return nil
	end
	if event.type == astral.DispatchType.MessageAck then
		note_ack(data)
	elseif data.guild_id == nil and type(data.channel_type) == "number" then
		channel_types[data.channel_id] = data.channel_type
	end
	return nil
end, { astral.DispatchType.MessageCreate, astral.DispatchType.MessageAck })

astral.events.on(astral.Event.SoundPlay, fn(sound)
	if sound.sound ~= MESSAGE_SOUND or latest == nil then
		return nil
	end
	if astral.time.now_ms() - latest.at > TARGET_MAX_AGE_MS then
		return nil
	end
	if may_ping(latest.message) then
		return nil
	end
	return false
end)
