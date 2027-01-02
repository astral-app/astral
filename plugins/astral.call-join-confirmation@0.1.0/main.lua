local t = astral.i18n.t

local VOICE_STATE = 4

astral.settings.switch("voiceChannels", t("VOICE_CHANNELS"), true, { subtitle = t("VOICE_CHANNELS_SUBTITLE") })
astral.settings.switch("calls", t("CALLS"), true, { subtitle = t("CALLS_SUBTITLE") })

local current_channel

local fn person_name(user)
	return type(user) == "table" and (user.global_name or user.username) or nil
end

local fn channel_name(channel, fallback)
	if type(channel) != "table" then
		return fallback
	end
	if type(channel.name) == "string" and channel.name != "" then
		return channel.name
	end
	local names = {}
	for _, user in ipairs(channel.recipients or {}) do
		names[#names + 1] = person_name(user)
	end
	return #names > 0 and table.concat(names, ", ") or fallback
end

local fn with_channel_name(id, done)
	astral.discord.request({ method = "GET", path = $"/channels/{id}" }, fn(response)
		local channel = response.ok and astral.json.decode(response.body or "")
		done(channel_name(channel, id))
	end)
end

local fn asks_for(data)
	if type(data) != "table" or type(data.channel_id) != "string" or data.channel_id == current_channel then
		return false
	end
	if data.guild_id == nil then
		return astral.settings.get("calls", true) == true
	end
	return astral.settings.get("voiceChannels", true) == true
end

local fn ask(data)
	local is_call = data.guild_id == nil
	with_channel_name(data.channel_id, fn(name)
		local title
		if not is_call then
			title = t("JOIN_TITLE", { name = name })
		elseif data.self_video then
			title = t("CALL_VIDEO_TITLE", { name = name })
		else
			title = t("CALL_TITLE", { name = name })
		end
		astral.ui.confirm({ title = title, confirm = is_call and t("CALL") or t("JOIN") }, fn(accepted)
			if accepted then
				current_channel = data.channel_id
				astral.gateway.send(VOICE_STATE, data)
			end
		end)
	end)
end

astral.events.on(astral.Event.GatewaySend, fn(frame)
	local data = frame.data
	if not asks_for(data) then
		if type(data) == "table" then
			current_channel = type(data.channel_id) == "string" and data.channel_id or nil
		end
		return nil
	end
	ask(data)
	return false
end, { tostring(VOICE_STATE) })
