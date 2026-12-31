local t = astral.i18n.t
local audio_length = require("lib.audio-length")

local IS_VOICE_MESSAGE = astral.MessageFlag.IsVoiceMessage
local FLAT_WAVEFORM = "AEtWPyUaGA4OEAcA"
local FALLBACK_SECONDS = 60
local BYTES_PER_KILOBIT = 125
local SPEEDS = { "1.0", "1.5", "2.0", "0.75" }
local CHAT_SPEEDS = "chatSpeeds"
local PLAY_BUTTONS = { "voice-message-play", "Play", "Pause" }
local USUAL_KILOBITS = { mp3 = 160, m4a = 128, ogg = 96, opus = 64, wav = 1411, aac = 128, flac = 900, caf = 128 }
local PILL_HEIGHT = 22
local PILL_BACKGROUND = 0x29FFFFFF
local PILL_TEXT = 0xFFF2F3F5
local REMEMBERED_VOICES = 200
local NEXT_LOOKAHEAD = 20
local REMEMBERED_UPLOADS = 50

local settings = astral.settings.section(t("SPEED"))
settings:choice("speed", t("SPEED"), {
	astral.settings.option("0.75", "0.75×"),
	astral.settings.option("1.0", "1×"),
	astral.settings.option("1.5", "1.5×"),
	astral.settings.option("2.0", "2×"),
}, "1.0", t("SPEED_SUBTITLE"))
settings:switch("perChat", t("PER_CHAT"), false, t("PER_CHAT_SUBTITLE"))
settings:switch("sendAudio", t("SEND_AUDIO"), true, t("SEND_AUDIO_SUBTITLE"))
settings:switch("showAudio", t("SHOW_AUDIO"), true, t("SHOW_AUDIO_SUBTITLE"))
settings:switch("autoplay", t("AUTOPLAY"), false, t("AUTOPLAY_SUBTITLE"))

local applied
local voices = {}
local upload_sizes = astral.cache.lru(REMEMBERED_UPLOADS)
local upload_seconds = astral.cache.lru(REMEMBERED_UPLOADS)

local fn next_speed(current)
	for index, speed in ipairs(SPEEDS) do
		if speed == current then
			return SPEEDS[index % #SPEEDS + 1]
		end
	end
	return SPEEDS[1]
end

local fn chat_speeds()
	local stored = astral.storage.get(CHAT_SPEEDS)
	return type(stored) == "table" and stored or {}
end

local fn speed_for(channel_id)
	local fallback = astral.settings.values.speed or "1.0"
	if not astral.settings.values.perChat or not channel_id then
		return fallback
	end
	return chat_speeds()[channel_id] or fallback
end

local fn apply(channel_id)
	local speed = speed_for(channel_id)
	if speed != applied then
		applied = speed
		astral.media.set_audio_rate(tonumber(speed) or 1)
	end
	return speed
end

local fn step(channel_id)
	local next = next_speed(speed_for(channel_id))
	if astral.settings.values.perChat and channel_id then
		local speeds = chat_speeds()
		speeds[channel_id] = next != astral.settings.values.speed and next or nil
		astral.storage.set(CHAT_SPEEDS, speeds)
	else
		astral.settings.set("speed", next)
	end
	apply(channel_id)
	astral.ui.refresh({ element = PLAY_BUTTONS })
end

local fn label(speed)
	return (speed:gsub("%.0$", "")) .. "×"
end

local speed_supported = astral.media.set_audio_rate(1) != false

local fn pill(action, text, label_text)
	return {
		type = astral.InsertNodeType.View,
		row = true,
		align = astral.Align.Center,
		justify = astral.Justify.Center,
		height = PILL_HEIGHT,
		radius = PILL_HEIGHT / 2,
		background = PILL_BACKGROUND,
		padding = { 8, 0, 8, 0 },
		margin = { 6, 0, 0, 0 },
		fixed = true,
		action = action,
		label = label_text,
		children = {
			{ type = astral.InsertNodeType.Text, text = text, size = 12, weight = 600, color = PILL_TEXT },
		},
	}
end

local fn voice_file(node)
	local message = node.channel_id and node.message_id and astral.discord.raw_message(node.channel_id, node.message_id)
	local attachment = type(message) == "table" and type(message.attachments) == "table" and message.attachments[1]
	if type(attachment) != "table" or type(attachment.url) != "string" then
		return nil
	end
	return { url = attachment.url, name = type(attachment.filename) == "string" and attachment.filename or "voice-message.ogg" }
end

local fn download(node)
	local file = voice_file(node)
	if not file then
		astral.ui.toast(t("DOWNLOAD_FAILED"))
		return
	end
	local url, name = file.url, file.name
	astral.ui.toast(t("DOWNLOADING", { name = name }))
	astral.ui.share_file(url, name, fn(saved)
		if not saved then
			astral.ui.toast(t("DOWNLOAD_FAILED"))
		end
	end)
end

local fn pills(node)
	local items = {}
	if speed_supported then
		local speed = apply(node.channel_id)
		items[#items + 1] = pill("speed", label(speed), t("SPEED_BUTTON", { speed = label(speed) }))
	end
	if node.message_id then
		items[#items + 1] = pill("download", "↓", t("DOWNLOAD"))
	end
	return #items > 0 and items or nil
end

for _, control in ipairs(PLAY_BUTTONS) do
	astral.ui.insert({ id = control, path = "^" }, pills, fn(node, action)
		if action == "speed" then
			step(node.channel_id)
		elseif action == "download" then
			download(node)
		end
	end)
end

local fn usual_kilobits(name)
	local extension = type(name) == "string" and name:match("%.([%w]+)$")
	return extension and USUAL_KILOBITS[extension:lower()] or nil
end

local fn audio_name(name)
	return usual_kilobits(name) != nil
end

local fn likely_seconds(name, bytes)
	local kilobits = usual_kilobits(name)
	if not kilobits or not bytes then
		return FALLBACK_SECONDS
	end
	return math.max(1, math.floor(bytes / (kilobits * BYTES_PER_KILOBIT) + 0.5))
end

local fn give_voice_details(attachment, bytes, seconds)
	attachment.duration_secs = attachment.duration_secs or seconds or likely_seconds(attachment.filename, bytes)
	attachment.waveform = attachment.waveform or FLAT_WAVEFORM
end

local fn is_audio(attachment)
	local kind = attachment.content_type
	return (type(kind) == "string" and kind:sub(1, 6) == "audio/") or audio_name(attachment.filename)
end

local fn as_voice(message)
	if type(message) != "table" or astral.flags.any(message.flags, IS_VOICE_MESSAGE) then
		return false
	end
	local attachments = message.attachments
	if type(attachments) != "table" or #attachments != 1 or not is_audio(attachments[1]) then
		return false
	end
	message.flags = astral.flags.with(message.flags, IS_VOICE_MESSAGE)
	give_voice_details(attachments[1], tonumber(attachments[1].size))
	return true
end

local fn snowflake(id)
	return math.tointeger(tonumber(id or "")) or 0
end

local fn remember_voice(message)
	if type(message) != "table" or not astral.flags.any(message.flags, IS_VOICE_MESSAGE) then
		return
	end
	local attachment = type(message.attachments) == "table" and message.attachments[1]
	local channel = message.channel_id
	if not attachment or not attachment.url or not channel then
		return
	end
	local known = voices[channel] or {}
	voices[channel] = known
	for _, voice in ipairs(known) do
		if voice.attachment == attachment.id then
			voice.url = attachment.url
			return
		end
	end
	known[#known + 1] = { message = snowflake(message.id), attachment = attachment.id, url = attachment.url }
	if #known > REMEMBERED_VOICES then
		table.remove(known, 1)
	end
end

local fn voice_after(channel, attachment)
	local known = voices[channel] or {}
	local finished = astral.list.find(known, |voice| -> voice.attachment == attachment)
	local bound = finished?.message or snowflake(attachment)
	local following
	for _, voice in ipairs(known) do
		local later = voice.message > bound and voice.attachment != attachment
		if later and (not following or voice.message < following.message) then
			following = voice
		end
	end
	return following
end

local fn sendable_as_voice(message)
	local attachments = type(message) == "table" and message.attachments
	if type(attachments) != "table" or #attachments != 1 or (message.flags or 0) != 0 then
		return false
	end
	if type(message.content) == "string" and message.content:match("%S") then
		return false
	end
	return audio_name(attachments[1].filename)
end

local fn voice_allowed(channel)
	local guild = astral.discord.channel_guild(channel)
	if not guild then
		return true
	end
	local me = astral.discord.me()
	local granted = me and astral.discord.permissions(guild, me, channel)
	return astral.permissions.any(granted, astral.Permission.ADMINISTRATOR, astral.Permission.SEND_VOICE_MESSAGES)
end

local fn measure_upload(uploaded, size)
	audio_length.measure(size, fn(offset, length, answer)
		if not astral.files.read_upload(uploaded, answer, { offset = offset, length = length }) then
			answer(nil)
		end
	end, fn(seconds)
		upload_seconds:set(uploaded, math.floor(seconds * 100 + 0.5) / 100)
	end)
end

local fn remember_sizes(asked, given)
	for index, file in ipairs(asked) do
		local uploaded = type(given[index]) == "table" and given[index].upload_filename
		if uploaded and audio_name(file.filename) then
			local size = tonumber(file.file_size)
			upload_sizes:set(uploaded, size)
			if size and #asked == 1 and astral.settings.values.sendAudio then
				measure_upload(uploaded, size)
			end
		end
	end
end

astral.net.intercept({
	method = "POST",
	path = "^/api/v%d+/channels/%d+/attachments$",
	response = fn(request, response)
		local asked = astral.json.decode(request.body or "")
		local given = response.status == 200 and astral.json.decode(response.body or "")
		if type(asked?.files) == "table" and given and type(given.attachments) == "table" then
			remember_sizes(asked.files, given.attachments)
		end
	end,
})

astral.net.intercept({
	method = "POST",
	path = "^/api/v%d+/channels/%d+/messages$",
	request = fn(request)
		if not astral.settings.values.sendAudio then
			return nil
		end
		local ok, message = pcall(astral.json.decode, request.body or "")
		if not ok or not sendable_as_voice(message) or not voice_allowed(request.path:match("/channels/(%d+)/")) then
			return nil
		end
		message.flags = IS_VOICE_MESSAGE
		local attachment = message.attachments[1]
		local uploaded = attachment.uploaded_filename or ""
		give_voice_details(attachment, upload_sizes:get(uploaded), upload_seconds:get(uploaded))
		return { body = astral.json.encode(message) }
	end,
})

astral.net.intercept({
	method = "GET",
	path = "^/api/v%d+/channels/%d+/messages$",
	response = fn(_, response)
		if response.status != 200 then
			return nil
		end
		local ok, messages = pcall(astral.json.decode, response.body or "")
		if not ok or type(messages) != "table" then
			return nil
		end
		if not astral.settings.values.showAudio then
			for _position, message in ipairs(messages) do
				remember_voice(message)
			end
			return nil
		end
		local changed = false
		for _position, message in ipairs(messages) do
			changed = as_voice(message) or changed
			remember_voice(message)
		end
		return changed and { body = astral.json.encode(messages) } or nil
	end,
})

astral.events.on(astral.Event.Gateway, fn(event)
	local changed = astral.settings.values.showAudio and as_voice(event.data)
	remember_voice(event.data)
	return changed and event.data or nil
end, { astral.DispatchType.MessageCreate, astral.DispatchType.MessageUpdate })

astral.events.on(astral.Event.AudioPlayback, fn(playback)
	if playback.state != "finish" or not astral.settings.values.autoplay then
		return
	end
	local channel = playback.url:match("/attachments/(%d+)/")
	if not channel then
		return
	end
	local fn play(following)
		astral.audio.stream(following.url, { id = following.attachment, title = playback.title })
	end
	local following = voice_after(channel, playback.id)
	if following then
		return play(following)
	end
	local path = $"/channels/{channel}/messages?after={playback.id}&limit={NEXT_LOOKAHEAD}"
	astral.discord.request({ path = path }, fn(response)
		local ok, messages = pcall(astral.json.decode, response.ok and response.body or "")
		if not ok or type(messages) != "table" then
			return
		end
		for _position, message in ipairs(messages) do
			remember_voice(message)
		end
		local fetched = voice_after(channel, playback.id)
		if fetched then
			play(fetched)
		end
	end)
end)

astral.settings.on_change("speed", fn()
	applied = nil
	astral.ui.refresh({ element = PLAY_BUTTONS })
end)
