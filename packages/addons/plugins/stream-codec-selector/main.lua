local t = astral.i18n.t

local SELECT_PROTOCOL = 1
local AUTOMATIC = "automatic"
local VIDEO_CODEC = "video"

astral.settings.choice("codec", t("CODEC"), {
	astral.settings.option(AUTOMATIC, t("AUTOMATIC"), t("AUTOMATIC_SUBTITLE")),
	astral.settings.option("AV1", "AV1", t("AV1_SUBTITLE")),
	astral.settings.option("H265", "H.265", t("H265_SUBTITLE")),
	astral.settings.option("H264", "H.264", t("H264_SUBTITLE")),
	astral.settings.option("VP9", "VP9", t("VP9_SUBTITLE")),
	astral.settings.option("VP8", "VP8", t("VP8_SUBTITLE")),
}, AUTOMATIC, { subtitle = t("CODEC_SUBTITLE") })

local fn is_video(codec)
	return type(codec) == "table" and codec.type == VIDEO_CODEC and type(codec.priority) == "number"
end

local fn offers(codecs, wanted)
	for _, codec in ipairs(codecs) do
		if is_video(codec) and codec.name == wanted then
			return true
		end
	end
	return false
end

local fn video_order(codecs, wanted)
	local video = {}
	for _, codec in ipairs(codecs) do
		if is_video(codec) then
			video[#video + 1] = codec
		end
	end
	table.sort(video, fn(a, b)
		if (a.name == wanted) != (b.name == wanted) then
			return a.name == wanted
		end
		return a.priority < b.priority
	end)
	return video
end

local fn prefer(codecs, wanted)
	local priorities = {}
	for _, codec in ipairs(codecs) do
		if is_video(codec) then
			priorities[#priorities + 1] = codec.priority
		end
	end
	table.sort(priorities)
	for position, codec in ipairs(video_order(codecs, wanted)) do
		codec.priority = priorities[position]
	end
	table.sort(codecs, fn(a, b)
		if is_video(a) != is_video(b) then
			return not is_video(a)
		end
		return (a.priority or 0) < (b.priority or 0)
	end)
end

astral.events.on(astral.Event.VoiceGatewaySend, fn(frame)
	local wanted = astral.settings.get("codec", AUTOMATIC)
	local data = frame.data
	if wanted == AUTOMATIC or type(data) != "table" or type(data.codecs) != "table" then
		return nil
	end
	if not offers(data.codecs, wanted) then
		return nil
	end
	prefer(data.codecs, wanted)
	return data
end, { tostring(SELECT_PROTOCOL) })
