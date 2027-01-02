local t = astral.i18n.t
local Relationship = astral.Relationship
local MAXIMUM_BODY = 180

local settings = astral.settings.section(t("NOTIFICATIONS"))
settings:choice("mode", t("MODE"), {
	astral.settings.option("automatic", t("MODE_AUTO")),
	astral.settings.option("always", t("MODE_ALWAYS")),
}, "automatic", t("MODE_SUBTITLE"))
settings:choice("keep_alive_for", t("KEEP_ALIVE"), {
	astral.settings.option("off", t("KEEP_ALIVE_OFF")),
	astral.settings.option("15", t("KEEP_ALIVE_15")),
	astral.settings.option("30", t("KEEP_ALIVE_30")),
	astral.settings.option("60", t("KEEP_ALIVE_60")),
	astral.settings.option("always", t("KEEP_ALIVE_ALWAYS")),
}, "30", t("KEEP_ALIVE_SUBTITLE"))
settings:switch("direct", t("DIRECT_MESSAGES"), true, t("DIRECT_MESSAGES_SUBTITLE"))
settings:switch("mentions", t("MENTIONS"), true)
settings:switch("everyone", t("EVERYONE"), false)
settings:switch("preview", t("PREVIEW"), true, t("PREVIEW_SUBTITLE"))

local MINUTE_MS = 60000
local DO_NOT_DISTURB = "dnd"

local in_background = false
local do_not_disturb = false
local release_timer

local fn setting(key, fallback)
	local value = astral.settings.get(key, fallback)
	if value == nil then
		return fallback
	end
	return value
end

local fn active()
	if setting("mode", "automatic") == "always" then
		return true
	end
	return not astral.background.push_registered()
end

local fn mentions_me(data)
	for _, mention in ipairs(data.mentions or {}) do
		if mention.id == astral.discord.me() then
			return true
		end
	end
	return false
end

local fn mentions_my_role(data)
	if not data.mention_roles or #data.mention_roles == 0 then
		return false
	end
	local me = astral.discord.member(data.guild_id, astral.discord.me())
	for _, role in ipairs(me?.roles or {}) do
		if table.contains(data.mention_roles, role) then
			return true
		end
	end
	return false
end

local fn remember_status(sessions)
	local chosen
	for _, session in ipairs(type(sessions) == "table" and sessions or {}) do
		if chosen == nil or session.session_id == "all" then
			chosen = session
		end
	end
	do_not_disturb = chosen?.status == DO_NOT_DISTURB
end

local fn silenced(data)
	local author = data.author.id
	return do_not_disturb
		or astral.flags.any(data.flags, astral.MessageFlag.SuppressNotifications)
		or astral.discord.muted(data.channel_id)
		or astral.discord.ignored(author)
		or astral.discord.relationship(author) == Relationship.Blocked
end

local fn pings_me(data)
	if not data.guild_id then
		return setting("direct", true)
	end
	if setting("mentions", true) and (mentions_me(data) or mentions_my_role(data)) then
		return true
	end
	return setting("everyone", false) and data.mention_everyone == true
end

local fn wanted(data)
	local me = astral.discord.me()
	if not me or type(data.author) != "table" or data.author.id == me then
		return false
	end
	return pings_me(data) and not silenced(data)
end

local fn name_of(user, member)
	return member?.nick or user.global_name or user.username
end

local fn mentioned_name(data, id)
	for _, user in ipairs(data.mentions or {}) do
		if user.id == id then
			return name_of(user, user.member)
		end
	end
	return nil
end

local fn channel_name(data, id)
	local record = data.guild_id and astral.discord.stored("channels", $"{data.guild_id}:{id}")
	return record?.name
end

local fn moment(seconds)
	return astral.i18n.date(tonumber(seconds) * 1000, { time = true })
end

local fn readable(data)
	local roles = data.guild_id and astral.discord.guild(data.guild_id)?.roles or {}
	return (
		tostring(data.content or "")
			:gsub("<@!?(%d+)>", |id| -> "@" .. (mentioned_name(data, id) or t("SOMEONE")))
			:gsub("<@&(%d+)>", |id| -> "@" .. (roles[id]?.name or t("A_ROLE")))
			:gsub("<#(%d+)>", |id| -> "#" .. (channel_name(data, id) or t("A_CHANNEL")))
			:gsub("<a?(:[%w_]+:)%d+>", "%1")
			:gsub("<(/[^:>]+):%d+>", "%1")
			:gsub("<t:(%-?%d+):?%a?>", moment)
	)
end

local fn body_of(data)
	local text = setting("preview", true) and readable(data) or ""
	if text == "" then
		text = (data.attachments and #data.attachments > 0) and t("ATTACHMENT") or t("NEW_MESSAGE")
	end
	return astral.text.truncate(text, MAXIMUM_BODY)
end

local fn title_of(data)
	local author = name_of(data.author, data.member) or t("SOMEONE")
	local guild = data.guild_id and astral.discord.guild(data.guild_id)
	return guild?.name and t("AUTHOR_IN_SERVER", { author = author, server = guild.name }) or author
end

local fn picture_of(author)
	if not author.avatar then
		return nil
	end
	return astral.discord.image_url("avatar", author, { format = "png" })
end

local fn read_on(data)
	if data.channel_id and not data.manual then
		astral.ui.dismiss_notifications({ group = data.channel_id })
	end
end

local fn reply_options()
	return { title = t("REPLY"), placeholder = t("REPLY_PLACEHOLDER"), send = t("REPLY_SEND") }
end

local fn stop_keeping_alive()
	if release_timer then
		astral.time.cancel(release_timer)
		release_timer = nil
	end
	astral.background.keep_alive(false)
end

local fn keep_alive_for(minutes)
	astral.background.keep_alive(true)
	if minutes then
		release_timer = astral.time.after(minutes * MINUTE_MS, fn()
			release_timer = nil
			astral.background.keep_alive(false)
		end)
	end
end

astral.events.on(astral.Event.AppBackground, fn()
	in_background = active()
	local span = setting("keep_alive_for", "30")
	if in_background and span != "off" then
		keep_alive_for(tonumber(span))
	end
end)

astral.events.on(astral.Event.AppForeground, fn()
	in_background = false
	stop_keeping_alive()
end)

astral.events.on(astral.Event.Gateway, fn(event)
	local data = event.data
	if event.type == astral.DispatchType.Ready then
		remember_status(data.sessions)
	elseif event.type == astral.DispatchType.SessionsReplace then
		remember_status(data)
	elseif event.type == astral.DispatchType.MessageAck then
		read_on(data)
	elseif event.type == astral.DispatchType.MessageDelete then
		astral.ui.dismiss_notifications({ id = data.id })
	elseif in_background and wanted(data) then
		astral.ui.notify(title_of(data), body_of(data), {
			channel_id = data.channel_id,
			message_id = data.id,
			id = data.id,
			group = data.channel_id,
			image = picture_of(data.author),
			reply = reply_options(),
		})
	end
	return nil
end, {
	astral.DispatchType.Ready,
	astral.DispatchType.SessionsReplace,
	astral.DispatchType.MessageCreate,
	astral.DispatchType.MessageAck,
	astral.DispatchType.MessageDelete,
})

local fn announce_failure(event)
	astral.ui.notify(t("REPLY_FAILED"), astral.text.truncate(event.text, MAXIMUM_BODY), {
		channel_id = event.channel_id,
		message_id = event.message_id,
		group = event.channel_id,
		reply = reply_options(),
	})
end

astral.events.on(astral.Event.NotificationReply, fn(event)
	local body = { content = event.text }
	if event.message_id then
		body.message_reference = { message_id = event.message_id, channel_id = event.channel_id }
	end
	astral.discord.request(
		{ method = "POST", path = $"/channels/{event.channel_id}/messages", body = body },
		fn(response)
			if not response.ok then
				astral.log($"Failed to send a reply to channel {event.channel_id}:", response.status, response.error)
				announce_failure(event)
			end
		end
	)
end)
