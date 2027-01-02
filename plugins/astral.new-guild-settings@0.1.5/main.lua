local SERVER_DEFAULT = "default"
local HIGHLIGHTS_DISABLED = 1
local HIGHLIGHTS_DEFAULT = 0
local OPT_IN_CHANNELS_OFF = 1 << 13
local OPT_IN_CHANNELS_ON = 1 << 14
local t = astral.i18n.t
local settings = astral.settings.values

local section = astral.settings.section(t("JOINING"))
section:switch("mute", t("MUTE"), true)
section:choice("messages", t("MESSAGES"), {
	astral.settings.option("0", t("MESSAGES_ALL")),
	astral.settings.option("1", t("MESSAGES_MENTIONS")),
	astral.settings.option("2", t("MESSAGES_NOTHING")),
	astral.settings.option(SERVER_DEFAULT, t("MESSAGES_DEFAULT")),
}, SERVER_DEFAULT)
section:switch("everyone", t("EVERYONE"), true)
section:switch("roles", t("ROLES"), true)
section:switch("highlights", t("HIGHLIGHTS"), true)
section:switch("events", t("EVENTS"), true, t("EVENTS_SUBTITLE"))
section:switch("showAllChannels", t("SHOW_ALL_CHANNELS"), true, t("SHOW_ALL_CHANNELS_SUBTITLE"))

local ready = false
local known = {}

local fn defaults()
	local body = {
		muted = settings.mute != false,
		suppress_everyone = settings.everyone != false,
		suppress_roles = settings.roles != false,
		mute_scheduled_events = settings.events != false,
		notify_highlights = settings.highlights != false and HIGHLIGHTS_DISABLED or HIGHLIGHTS_DEFAULT,
	}
	local messages = tonumber(settings.messages)
	if messages then
		body.message_notifications = messages
	end
	return body
end

local fn patch(guild_id, body, done)
	astral.discord.request({ method = "PATCH", path = $"/users/@me/guilds/{guild_id}/settings", body = body }, done)
end

local fn hidden_channels_flags(response)
	local ok, saved = pcall(astral.json.decode, response.body or "")
	local flags = ok and type(saved) == "table" and tonumber(saved.flags) or nil
	if not flags or flags & OPT_IN_CHANNELS_ON == 0 then
		return nil
	end
	return (flags & ~OPT_IN_CHANNELS_ON) | OPT_IN_CHANNELS_OFF
end

local fn show_all_channels(guild_id, response, done)
	local flags = settings.showAllChannels != false and hidden_channels_flags(response)
	if not flags then
		done(response)
		return
	end
	patch(guild_id, { flags = flags }, done)
end

local fn apply(guild_id, announce)
	patch(guild_id, defaults(), fn(applied)
		local fn finish(response)
			if not response.ok then
				astral.log($"Failed to apply settings to guild {guild_id}:", response.status, response.error)
			end
			if announce or not response.ok then
				astral.ui.toast(response.ok and t("APPLIED") or t("APPLY_FAILED"))
			end
		end
		if applied.ok then
			show_all_channels(guild_id, applied, finish)
		else
			finish(applied)
		end
	end)
end

-- Discord sends the server it opens in first, and leaves it out of the list in READY.
local FIRST_SERVER <const> = "INITIAL_GUILD"

astral.events.on(astral.Event.Gateway, fn(event)
	local data = event.data
	if event.type == FIRST_SERVER then
		if type(data) == "table" and data.id then
			known[data.id] = true
		end
	elseif event.type == astral.DispatchType.Ready then
		ready = true
		for _, guild in ipairs(type(data) == "table" and data.guilds or {}) do
			known[guild.id] = true
		end
	elseif event.type == astral.DispatchType.GuildCreate and type(data) == "table" and data.id then
		local fresh = ready and not known[data.id]
		known[data.id] = true
		if fresh then
			apply(data.id, false)
		end
	elseif event.type == astral.DispatchType.GuildDelete and type(data) == "table" and data.id and not data.unavailable then
		known[data.id] = nil
	end
	return nil
end, { FIRST_SERVER, astral.DispatchType.Ready, astral.DispatchType.GuildCreate, astral.DispatchType.GuildDelete })

astral.ui.menu_action(t("APPLY"), fn(menu)
	apply(menu.guild_id, true)
end, {
	icon = "res://ic_mana_bell",
	when = |menu| -> menu.guild_id != nil,
})
