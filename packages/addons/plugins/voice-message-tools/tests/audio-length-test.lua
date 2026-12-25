package.path = arg[1]:gsub("main.lua$", "?.lua;") .. package.path
local audio_length = require("lib.audio-length")

local fn length_of(data)
	local seconds
	audio_length.measure(#data, |offset, length, answer| -> answer(data:sub(offset + 1, offset + length)), fn(measured)
		seconds = measured
	end)
	return seconds
end

local fn box(kind, body)
	return string.pack(">I4", #body + 8) .. kind .. body
end

local fn page(samples, body)
	return "OggS\0\0" .. string.pack("<i8", samples) .. ("\0"):rep(13) .. body
end

local movie = box("moov", box("mvhd", ("\0"):rep(12) .. string.pack(">I4I4", 1000, 2500) .. ("\0"):rep(80)))
assert(length_of(box("ftyp", "M4A ") .. movie .. box("mdat", ("\0"):rep(99))) == 2.5)
assert(length_of(box("ftyp", "M4A ") .. box("mdat", ("\0"):rep(200000)) .. movie) == 2.5, "the header may come last")
assert(length_of(box("ftyp", "M4A ") .. box("mdat", ("\0"):rep(99))) == nil)

local stream = ("\0"):rep(10) .. string.pack(">I8", 44100 << 44 | 44100 * 3) .. ("\0"):rep(16)
assert(length_of("fLaC\0\0\0\34" .. stream) == 3)

local opus = page(0, "OpusHead\1\2" .. string.pack("<I2", 312) .. ("\0"):rep(7))
assert(length_of(opus .. page(48312, "a") .. page(96312, "b") .. page(-1, "c")) == 2)
assert(length_of(opus .. ("\0"):rep(100000) .. page(96312, "b")) == 2, "only the last part is read")

local mp3_header = "\xFF\xFB\x90\x00"
local mp3 = mp3_header .. ("\0"):rep(413)
assert(math.abs(length_of(mp3:rep(100)) - 100 * 1152 / 44100) < 0.001)
local cover = "ID3\4\0\0" .. string.char(0, 5, 0, 0) .. ("\xFF"):rep(5 << 14)
assert(math.abs(length_of(cover .. mp3:rep(100)) - 100 * 1152 / 44100) < 0.001, "a cover picture is skipped")
local info = mp3_header .. ("\0"):rep(32) .. "Xing\0\0\0\1" .. string.pack(">I4", 500) .. ("\0"):rep(369)
assert(math.abs(length_of(info .. mp3) - 500 * 1152 / 44100) < 0.001)

local aac = "\xFF\xF1\x50\x80" .. string.char(100 >> 3, (100 & 7) << 5, 0) .. ("\0"):rep(93)
assert(math.abs(length_of(aac:rep(50)) - 50 * 1024 / 44100) < 0.001)

local caf = "caff\0\1\0\0desc" .. string.pack(">i8dc4I4I4I4I4I4", 32, 8000, "lpcm", 0, 2, 1, 1, 16)
assert(length_of(caf .. "data" .. string.pack(">i8I4", 16004, 0) .. ("\0"):rep(16000)) == 1)

for _, broken in ipairs({ "", "RIFF", "RIFF\0\0\0\0WAVEdata", "OggS", "fLaC", "caff", "\0\0\0\8ftyp", "ID3", ("\xFF"):rep(64) }) do
	assert(length_of(broken) == nil)
end
print("audio-length ok")
