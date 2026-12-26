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
	if setting("mentions", true) and astral.discord.mentions_me(data) then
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

local fn readable(data)
	return astral.discord.readable(data, { user = t("SOMEONE"), role = t("A_ROLE"), channel = t("A_CHANNEL") })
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

local fn announce(data)
	if not in_background or not wanted(data) then
		return
	end
	astral.ui.notify(title_of(data), body_of(data), {
		channel_id = data.channel_id,
		message_id = data.id,
		id = data.id,
		group = data.channel_id,
		image = picture_of(data.author),
		reply = reply_options(),
	})
end

astral.events.gateway({
	READY = fn(data)
		remember_status(data.sessions)
	end,
	SESSIONS_REPLACE = remember_status,
	MESSAGE_CREATE = announce,
	MESSAGE_ACK = read_on,
	MESSAGE_DELETE = fn(data)
		astral.ui.dismiss_notifications({ id = data.id })
	end,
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
