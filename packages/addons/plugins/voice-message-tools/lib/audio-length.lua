local CHUNK = 64 * 1024
local TAG_HEADER = 10
local LARGEST_BOX_WALK = 64
local MPEG_1 = 3
local LAYER_3 = 1
local MONO = 3
local OPUS_RATE = 48000
local AAC_FRAME_SAMPLES = 1024
local XING_HAS_FRAMES = 1
local VBRI_OFFSET = 36
local KILOBITS_1 = { 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320 }
local KILOBITS_2 = { 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160 }
local MP3_RATES = { [3] = { 44100, 48000, 32000 }, [2] = { 22050, 24000, 16000 }, [0] = { 11025, 12000, 8000 } }
local AAC_RATES = { 96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350 }

local fn wav_length(_, head, size)
	local at, bytes_per_second = 13, nil
	while at + 8 <= #head do
		local kind, length = head:sub(at, at + 3), string.unpack("<I4", head, at + 4)
		if kind == "fmt " and at + 19 <= #head then
			bytes_per_second = string.unpack("<I4", head, at + 16)
		elseif kind == "data" and bytes_per_second and bytes_per_second > 0 then
			return math.min(length, size - at - 7) / bytes_per_second
		end
		at += 8 + length + length % 2
	end
	return nil
end

local fn flac_length(_, head)
	if #head < 26 then
		return nil
	end
	local packed = string.unpack(">I8", head, 19)
	local rate, samples = packed >> 44, packed & 0xFFFFFFFFF
	return rate > 0 and samples / rate or nil
end

local fn ogg_clock(head)
	local opus = head:find("OpusHead", 1, true)
	if opus and #head >= opus + 11 then
		return OPUS_RATE, string.unpack("<I2", head, opus + 10)
	end
	local vorbis = head:find("\1vorbis", 1, true)
	if vorbis and #head >= vorbis + 15 then
		return string.unpack("<I4", head, vorbis + 12), 0
	end
	return nil
end

local fn ogg_length(get, head, size)
	local rate, skipped = ogg_clock(head)
	if not rate or rate == 0 then
		return nil
	end
	local tail = size > CHUNK and get(size - CHUNK, CHUNK) or head
	local at, last = 1, nil
	while true do
		at = tail:find("OggS", at, true)
		if not at or at + 13 > #tail then
			break
		end
		local samples = string.unpack("<i8", tail, at + 6)
		last = samples >= 0 and samples or last
		at += 4
	end
	return last and (last - skipped) / rate or nil
end

local fn caf_length(get, _, size)
	local at = 8
	local rate, packet_bytes, packet_frames
	for _step = 1, LARGEST_BOX_WALK do
		local chunk = at + 12 < size and get(at, 44) or ""
		if #chunk < 28 then
			return nil
		end
		local kind, length = chunk:sub(1, 4), string.unpack(">i8", chunk, 5)
		if kind == "desc" and #chunk >= 44 then
			rate = string.unpack(">d", chunk, 13)
			packet_bytes, packet_frames = string.unpack(">I4I4", chunk, 29)
		elseif kind == "pakt" and rate and rate > 0 then
			return string.unpack(">i8", chunk, 21) / rate
		elseif kind == "data" and rate and rate > 0 and packet_bytes > 0 then
			local bytes = length < 0 and size - at - 16 or length - 4
			return bytes / packet_bytes * packet_frames / rate
		end
		if length < 0 then
			return nil
		end
		at += 12 + length
	end
	return nil
end

local fn box_at(get, at)
	local header = get(at, 16)
	if #header < 8 then
		return nil
	end
	local length, kind = string.unpack(">I4", header), header:sub(5, 8)
	if length == 1 and #header == 16 then
		return kind, string.unpack(">I8", header, 9), 16
	end
	return kind, length, 8
end

local fn find_box(get, wanted, at, limit)
	for _ = 1, LARGEST_BOX_WALK do
		if at + 8 > limit then
			return nil
		end
		local kind, length, header = box_at(get, at)
		if kind == wanted then
			return at + header, length == 0 and limit or at + length
		end
		if not kind or length < header then
			return nil
		end
		at += length
	end
	return nil
end

local fn mp4_length(get, _, size)
	local movie, movie_end = find_box(get, "moov", 0, size)
	local header = movie and find_box(get, "mvhd", movie, movie_end)
	local body = header and get(header, 32) or ""
	if #body < 32 then
		return nil
	end
	local rate, length
	if body:byte(1) == 1 then
		rate, length = string.unpack(">I4I8", body, 21)
	else
		rate, length = string.unpack(">I4I4", body, 13)
	end
	return rate > 0 and length > 0 and length / rate or nil
end

local fn mp3_frame(data, at)
	local sync, second, third, fourth = data:byte(at, at + 3)
	if not fourth or sync != 0xFF or second & 0xE0 != 0xE0 then
		return nil
	end
	local version, layer = second >> 3 & 3, second >> 1 & 3
	local rate = (MP3_RATES[version] or {})[(third >> 2 & 3) + 1]
	local kilobits = (version == MPEG_1 and KILOBITS_1 or KILOBITS_2)[third >> 4]
	if layer != LAYER_3 or not rate or not kilobits then
		return nil
	end
	local samples = version == MPEG_1 and 1152 or 576
	local side = version == MPEG_1 and 32 or 17
	if fourth >> 6 == MONO then
		side = version == MPEG_1 and 17 or 9
	end
	return { bytes = samples * kilobits * 125 // rate + (third >> 1 & 1), samples = samples, rate = rate, side = side }
end

local fn aac_frame(data, at)
	local bytes = { data:byte(at, at + 6) }
	if #bytes < 7 or bytes[1] != 0xFF or bytes[2] & 0xF6 != 0xF0 then
		return nil
	end
	local rate = AAC_RATES[(bytes[3] >> 2 & 15) + 1]
	local length = (bytes[4] & 3) << 11 | bytes[5] << 3 | bytes[6] >> 5
	return rate and length >= 7 and { bytes = length, samples = AAC_FRAME_SAMPLES, rate = rate } or nil
end

local fn counted_frames(data, at, first)
	local tag = at + 4 + (first.side or 0)
	local name = data:sub(tag, tag + 3)
	if (name == "Xing" or name == "Info") and #data >= tag + 11 and data:byte(tag + 7) & XING_HAS_FRAMES != 0 then
		return string.unpack(">I4", data, tag + 8)
	end
	local vbri = at + VBRI_OFFSET
	if data:sub(vbri, vbri + 3) == "VBRI" and #data >= vbri + 17 then
		return string.unpack(">I4", data, vbri + 14)
	end
	return nil
end

local fn first_frame(data, parse)
	for at = 1, #data - 7 do
		local frame = data:byte(at) == 0xFF and parse(data, at)
		if frame and (at + frame.bytes > #data - 7 or parse(data, at + frame.bytes)) then
			return at, frame
		end
	end
	return nil
end

local fn framed_length(get, size, start, parse)
	local data = get(start, CHUNK)
	local at, first = first_frame(data, parse)
	if not at then
		return nil
	end
	local counted = parse == mp3_frame and counted_frames(data, at, first)
	if counted then
		return counted * first.samples / first.rate
	end
	local bytes, frames, frame = 0, 0, first
	local position = at
	while frame do
		bytes += frame.bytes
		frames += 1
		position += frame.bytes
		frame = parse(data, position)
	end
	return (size - start - at + 1) / (bytes / frames) * first.samples / first.rate
end

local fn tag_end(head)
	if head:sub(1, 3) != "ID3" or #head < TAG_HEADER then
		return 0
	end
	local a, b, c, d = head:byte(7, 10)
	local footer = head:byte(6) & 0x10 != 0 and TAG_HEADER or 0
	return TAG_HEADER + (a << 21 | b << 14 | c << 7 | d) + footer
end

local fn framed(get, head, size)
	local start = tag_end(head)
	return framed_length(get, size, start, mp3_frame) or framed_length(get, size, start, aac_frame)
end

local fn reader_for(head)
	local start = head:sub(1, 4)
	if start == "RIFF" and head:sub(9, 12) == "WAVE" then
		return wav_length
	elseif start == "fLaC" then
		return flac_length
	elseif start == "OggS" then
		return ogg_length
	elseif start == "caff" then
		return caf_length
	elseif head:sub(5, 8) == "ftyp" then
		return mp4_length
	end
	return framed
end

local fn waiting_reader(read)
	return fn(offset, length)
		local task = coroutine.running()
		local answered, data, waiting = false, nil, false
		read(offset, length, fn(bytes)
			answered, data = true, bytes
			if waiting then
				coroutine.resume(task)
			end
		end)
		if not answered then
			waiting = true
			coroutine.yield()
		end
		return data or ""
	end
end

local audio_length = {}

fn audio_length.measure(size, read, done)
	coroutine.wrap(fn()
		local get = waiting_reader(read)
		local head = get(0, CHUNK)
		local seconds = head != "" and reader_for(head)(get, head, size)
		if seconds and seconds > 0 then
			done(seconds)
		end
	end)()
end

return audio_length
