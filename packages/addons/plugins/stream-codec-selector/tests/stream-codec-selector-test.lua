local filter
local values = {}
astral = {
	Event = { VoiceGatewaySend = "voice_gateway.send" },
	i18n = { t = |key| -> key },
	settings = {
		choice = fn() end,
		option = |value, title| -> { value = value, title = title },
		get = fn(key, fallback)
			return values[key] or fallback
		end,
	},
	events = {
		on = fn(event, func, types)
			assert(event == "voice_gateway.send" and types[1] == "1")
			filter = func
		end,
	},
}
dofile(arg[1])

local AUDIO = "audio"
local VIDEO = "video"

local fn offered()
	return {
		codecs = {
			{ name = "opus", type = AUDIO, priority = 1000, payload_type = 120 },
			{ name = "H264", type = VIDEO, priority = 1000, payload_type = 101 },
			{ name = "VP8", type = VIDEO, priority = 2000, payload_type = 103 },
			{ name = "AV1", type = VIDEO, priority = 3000, payload_type = 105 },
		},
	}
end

assert(filter({ op = 1, data = offered() }) == nil, "automatic leaves the codecs alone")

values.codec = "AV1"
local changed = filter({ op = 1, data = offered() })
local names = {}
for _, codec in ipairs(changed.codecs) do
	names[#names + 1] = $"{codec.name}:{codec.priority}"
end
assert(table.concat(names, " ") == "opus:1000 AV1:1000 H264:2000 VP8:3000", table.concat(names, " "))

values.codec = "H265"
assert(filter({ op = 1, data = offered() }) == nil, "a codec the client does not offer changes nothing")
assert(filter({ op = 1, data = "garbage" }) == nil)
print("stream-codec-selector ok")
