local IS_SPOILER = 8
local SPOILER_PREFIX = "SPOILER_"
local t = astral.i18n.t

local section = astral.settings.section(t("BLUR"))
section:switch("attachments", t("ATTACHMENTS"), true, t("ATTACHMENTS_SUBTITLE"))
section:switch("embeds", t("EMBEDS"), true, t("EMBEDS_SUBTITLE"))

local nsfw = {}
local parents = {}

local fn remember(channel)
	if type(channel) != "table" or not channel.id then
		return
	end
	nsfw[channel.id] = channel.nsfw == true or nil
	parents[channel.id] = channel.parent_id
end

local fn remember_guild(guild)
	if type(guild) != "table" then
		return
	end
	for _, list in ipairs({ guild.channels or {}, guild.threads or {} }) do
		for _position, channel in ipairs(list) do
			remember(channel)
		end
	end
end

local fn is_nsfw(channel)
	return channel != nil and (nsfw[channel] or nsfw[parents[channel] or ""]) == true
end

local fn has_flag(flags, flag)
	return math.floor((tonumber(flags) or 0) / flag) % 2 == 1
end

local fn spoil(attachment)
	if type(attachment) != "table" then
		return false
	end
	local changed = false
	if not has_flag(attachment.flags, IS_SPOILER) then
		attachment.flags = (tonumber(attachment.flags) or 0) + IS_SPOILER
		changed = true
	end
	if type(attachment.filename) == "string" and attachment.filename:sub(1, #SPOILER_PREFIX) != SPOILER_PREFIX then
		attachment.filename = SPOILER_PREFIX .. attachment.filename
		changed = true
	end
	return changed
end

local fn has_media(embed)
	return type(embed) == "table" and (embed.image != nil or embed.thumbnail != nil or embed.video != nil)
end

local fn spoiled_ranges(content)
	local ranges = {}
	local start = content:find("||", 1, true)
	while start do
		local finish = content:find("||", start + 2, true)
		if not finish then
			break
		end
		ranges[#ranges + 1] = { start, finish + 1 }
		start = content:find("||", finish + 2, true)
	end
	return ranges
end

local fn inside(ranges, first, last)
	for _, range in ipairs(ranges) do
		if first > range[1] and last < range[2] then
			return true
		end
	end
	return false
end

local fn spoil_url(content, url)
	local first, last = content:find(url, 1, true)
	if not first or inside(spoiled_ranges(content), first, last) then
		return content, false
	end
	return content:sub(1, first - 1) .. "||" .. url .. "||" .. content:sub(last + 1), true
end

local fn spoil_embeds(holder)
	if type(holder.content) != "string" then
		return false
	end
	local changed = false
	for _, embed in ipairs(type(holder.embeds) == "table" and holder.embeds or {}) do
		if has_media(embed) and type(embed.url) == "string" then
			local spoiled
			holder.content, spoiled = spoil_url(holder.content, embed.url)
			changed = spoiled or changed
		end
	end
	return changed
end

local fn spoil_attachments(holder)
	local changed = false
	for _, attachment in ipairs(type(holder.attachments) == "table" and holder.attachments or {}) do
		changed = spoil(attachment) or changed
	end
	return changed
end

local fn holders(message)
	local list = { message }
	for _, snapshot in ipairs(type(message.message_snapshots) == "table" and message.message_snapshots or {}) do
		if type(snapshot) == "table" and type(snapshot.message) == "table" then
			list[#list + 1] = snapshot.message
		end
	end
	return list
end

local fn blur(message)
	if type(message) != "table" or not is_nsfw(message.channel_id) then
		return false
	end
	local attachments, embeds = astral.settings.get("attachments", true), astral.settings.get("embeds", true)
	local changed = false
	for _, holder in ipairs(holders(message)) do
		changed = attachments and spoil_attachments(holder) or changed
		changed = embeds and spoil_embeds(holder) or changed
	end
	return changed
end

astral.events.on(astral.Event.Gateway, fn(event)
	local data = event.data
	if event.type == astral.DispatchType.Ready then
		for _, guild in ipairs(type(data) == "table" and data.guilds or {}) do
			remember_guild(guild)
		end
	elseif event.type == astral.DispatchType.GuildCreate then
		remember_guild(data)
	elseif
		event.type == astral.DispatchType.ChannelCreate
		or event.type == astral.DispatchType.ChannelUpdate
		or event.type == astral.DispatchType.ThreadCreate
		or event.type == astral.DispatchType.ThreadUpdate
	then
		remember(data)
	elseif event.type == astral.DispatchType.MessageCreate or event.type == astral.DispatchType.MessageUpdate then
		return blur(data) and data or nil
	end
	return nil
end, {
	astral.DispatchType.Ready,
	astral.DispatchType.GuildCreate,
	astral.DispatchType.ChannelCreate,
	astral.DispatchType.ChannelUpdate,
	astral.DispatchType.ThreadCreate,
	astral.DispatchType.ThreadUpdate,
	astral.DispatchType.MessageCreate,
	astral.DispatchType.MessageUpdate,
})

astral.net.intercept({
	method = "GET",
	path = "^/api/v%d+/guilds/%d+/channels$",
	response = fn(_, response)
		local channels = response.status == 200 and astral.json.decode(response.body)
		for _position, channel in ipairs(type(channels) == "table" and channels or {}) do
			remember(channel)
		end
		return nil
	end,
})

astral.net.intercept({
	method = "GET",
	path = "^/api/v%d+/channels/%d+/messages$",
	response = fn(request, response)
		if response.status != 200 or not is_nsfw(request.path:match("/channels/(%d+)/")) then
			return nil
		end
		local messages = astral.json.decode(response.body)
		if type(messages) != "table" then
			return nil
		end
		local changed = false
		for _, message in ipairs(messages) do
			message.channel_id = message.channel_id or request.path:match("/channels/(%d+)/")
			changed = blur(message) or changed
		end
		return changed and { body = astral.json.encode(messages) } or nil
	end,
})
