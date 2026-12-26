package.path = arg[1]:gsub("main.lua$", "?.lua;") .. package.path
local values, stored, rates, inserts, intercepts = {}, {}, {}, {}, {}
local gateway, refreshes, changes = nil, 0, {}
local toasts, shares, streams, playback, requests = {}, {}, {}, nil, {}

local files, waiting_reads = {}, {}

local section = {}
fn section.choice(_, key, _, _, default)
	values[key] = default
end
fn section.switch(_, key, _, default)
	values[key] = default
end

astral = {
	i18n = {
		t = |key, fields| -> fields and ($"{key}:{fields.speed}") or key,
	},
	settings = {
		values = values,
		section = || -> section,
		option = |value, title| -> { value = value, title = title },
		set = fn(key, value)
			values[key] = value
		end,
		on_change = fn(key, func)
			changes[key] = func
		end,
	},
	storage = {
		get = |key| -> stored[key],
		set = fn(key, value)
			stored[key] = value
		end,
	},
	media = {
		set_audio_rate = fn(rate)
			rates[#rates + 1] = rate
			return true
		end,
	},
	ui = {
		insert = fn(selector, build, press)
			inserts[selector.id] = { build = build, press = press }
		end,
		refresh = fn()
			refreshes += 1
		end,
		toast = fn(text)
			toasts[#toasts + 1] = text
		end,
		share_file = fn(url, name, callback)
			shares[#shares + 1] = { url = url, name = name }
			callback(false)
		end,
	},
	Permission = { ADMINISTRATOR = 8, SEND_VOICE_MESSAGES = 1 << 46 },
	MessageFlag = { IsVoiceMessage = 8192 },
	flags = {
		any = |bits, flag| -> (bits or 0) & flag != 0,
		with = |bits, flag| -> (bits or 0) | flag,
	},
	permissions = { any = |granted, first, second| -> granted != nil and granted & (first | second) != 0 },
	discord = {
		me = || -> "42",
		channel_guild = |channel| -> ({ ["20"] = "2", ["30"] = "3" })[channel],
		permissions = |guild| -> guild == "2" and 1 << 46 or 1 << 11,
		request = fn(options, callback)
			requests[#requests + 1] = options.path
			callback({
				ok = true,
				body = {
					{ id = "702", channel_id = "7", flags = 8192, attachments = { { id = "701", url = "https://cdn.discordapp.com/attachments/7/701/v.ogg" } } },
					{ id = "900", channel_id = "7", flags = 8192, attachments = { { id = "901", url = "https://cdn.discordapp.com/attachments/7/901/v.ogg" } } },
					{ id = "800", channel_id = "7", flags = 0, attachments = {} },
				},
			})
		end,
		raw_message = |channel, message| -> channel == "1" and message == "9" and {
			attachments = { { url = "https://cdn.discordapp.com/a/voice-message.ogg", filename = "voice-message.ogg" } },
		} or nil,
	},
	files = {
		read_upload = fn(name, callback, options)
			local data = files[name]
			if not data then
				return false
			end
			waiting_reads[#waiting_reads + 1] = || -> callback(data:sub(options.offset + 1, options.offset + options.length))
			return true
		end,
	},
	net = {
		intercept = fn(spec)
			local name = spec.path:find("attachments", 1, true) and "uploads" or spec.method
			intercepts[name] = spec
		end,
	},
	json = {
		decode = |value| -> value,
		encode = |value| -> value,
	},
	events = {
		on = fn(event, func)
			if event == "audio.playback" then
				playback = func
			else
				gateway = func
			end
		end,
	},
	audio = {
		stream = fn(url, options)
			streams[#streams + 1] = { url = url, id = options.id }
			return true
		end,
	},
	list = {
		find = fn(list, test)
			for _, item in ipairs(list) do
				if test(item) then
					return item
				end
			end
		end,
	},
	Event = { Gateway = "gateway", AudioPlayback = "audio.playback" },
	InsertNodeType = { View = "view", Text = "text" },
	Align = { Center = "center" },
	Justify = { Center = "center" },
}
dofile(arg[1])

local play = inserts.Play
assert(play and inserts.Pause)
assert(rates[1] == 1)
rates = {}
local pill = play.build({ channel_id = "1" })[1]
assert(pill.children[1].text == "1×" and rates[1] == 1)
play.press({ channel_id = "1" }, "speed")
assert(values.speed == "1.5" and rates[2] == 1.5 and refreshes == 1)
assert(play.build({ channel_id = "1" })[1].children[1].text == "1.5×")
local controls = play.build({ channel_id = "1", message_id = "9" })
assert(#controls == 2 and controls[2].action == "download")
play.press({ channel_id = "1", message_id = "9" }, "download")
assert(shares[1].url == "https://cdn.discordapp.com/a/voice-message.ogg" and shares[1].name == "voice-message.ogg")
assert(toasts[1]:find("^DOWNLOADING") and toasts[2] == "DOWNLOAD_FAILED")
play.press({ channel_id = "1", message_id = "8" }, "download")
assert(#shares == 1 and toasts[3] == "DOWNLOAD_FAILED")

values.perChat = true
play.press({ channel_id = "2" }, "speed")
assert(values.speed == "1.5" and stored.chatSpeeds["2"] == "2.0" and rates[#rates] == 2)
assert(play.build({ channel_id = "1" })[1].children[1].text == "1.5×" and rates[#rates] == 1.5)

local send = intercepts.POST.request
local fn send_files(channel, content, ...)
	return send({
		path = $"/api/v9/channels/{channel}/messages",
		body = { content = content, attachments = { ... } },
	})
end
intercepts.uploads.response({
	body = { files = { { filename = "clip.mp3", file_size = 4000000 }, { filename = "photo.png", file_size = 9 } } },
}, {
	status = 200,
	body = { attachments = { { upload_filename = "up/clip.mp3" }, { upload_filename = "up/photo.png" } } },
})
local voice = send_files("1", "", { id = "0", filename = "clip.mp3", uploaded_filename = "up/clip.mp3" })
assert(voice.body.flags == 8192 and voice.body.attachments[1].duration_secs == 200, "the length follows the file's size")

local wav = "RIFF" .. string.pack("<I4", 0) .. "WAVE" .. "fmt " .. string.pack("<I4I2I2I4I4I2I2", 16, 1, 1, 8000, 8000, 1, 8)
wav ..= "data" .. string.pack("<I4", 12345) .. ("\0"):rep(12345)
local fn upload(name, ...)
	local asked, given = {}, {}
	for index, data in ipairs({ ... }) do
		files[$"up{index}/{name}"] = data
		asked[index] = { filename = name, file_size = #data }
		given[index] = { upload_filename = $"up{index}/{name}" }
	end
	intercepts.uploads.response({ body = { files = asked } }, { status = 200, body = { attachments = given } })
end
local fn finish_reads()
	while #waiting_reads > 0 do
		table.remove(waiting_reads, 1)()
	end
end
upload("take.wav", wav)
finish_reads()
local measured = send_files("1", "", { filename = "take.wav", uploaded_filename = "up1/take.wav" })
assert(measured.body.attachments[1].duration_secs == 1.54, "the length comes from the file itself")
upload("pair.wav", wav, wav)
assert(#waiting_reads == 0, "two files never become a voice message")
upload("noise.wav", ("x"):rep(176375))
finish_reads()
local unread = send_files("1", "", { filename = "noise.wav", uploaded_filename = "up1/noise.wav" })
assert(unread.body.attachments[1].duration_secs == 1, "an unreadable header falls back to the size")

assert(send_files("1", "", { filename = "clip.mp3" }).body.attachments[1].duration_secs == 60)
assert(send_files("1", "hi", { filename = "clip.mp3" }) == nil)
assert(send_files("1", "", { filename = "photo.png" }) == nil)
assert(send_files("1", "", { filename = "a.mp3" }, { filename = "b.mp3" }) == nil, "Discord takes one file per voice message")
assert(send_files("20", "", { filename = "clip.mp3" }) != nil)
assert(send_files("30", "", { filename = "clip.mp3" }) == nil, "a server without voice messages gets the file")

local history = intercepts.GET.response({}, {
	status = 200,
	body = {
		{ flags = 0, attachments = { { content_type = "audio/mpeg", filename = "song.mp3" } } },
		{ flags = 0, attachments = { { content_type = "image/png", filename = "a.png" } } },
		{ flags = 0, attachments = { { filename = "a.mp3" }, { filename = "b.mp3" } } },
	},
})
assert(history.body[1].flags == 8192 and history.body[1].attachments[1].waveform)
assert(history.body[2].flags == 0)
assert(history.body[3].flags == 0, "a message with two songs shows both")

local live = gateway({ type = astral.DispatchType.MessageCreate, data = { flags = 0, attachments = { { filename = "memo.m4a" } } } })
assert(live and live.flags == 8192)
assert(gateway({ type = astral.DispatchType.MessageCreate, data = { flags = 0, attachments = {} } }) == nil)

local fn voice_message(id, attachment)
	return {
		id = id,
		channel_id = "5",
		flags = 8192,
		attachments = { { id = attachment, url = $"https://cdn.discordapp.com/attachments/5/{attachment}/v.ogg" } },
	}
end
intercepts.GET.response({}, { status = 200, body = { voice_message("300", "301"), voice_message("100", "101") } })
gateway({ type = astral.DispatchType.MessageCreate, data = voice_message("200", "201") })
local finished = { state = "finish", id = "101", url = "https://cdn.discordapp.com/attachments/5/101/v.ogg", title = "Voice Message" }
playback(finished)
assert(#streams == 0)
values.autoplay = true
playback({ state = "stop", id = "101", url = finished.url })
assert(#streams == 0)
playback(finished)
assert(streams[1].id == "201" and streams[1].url:find("/201/"))
playback({ state = "finish", id = "301", url = "https://cdn.discordapp.com/attachments/5/301/v.ogg" })
assert(#streams == 1 and requests[1]:find("^/channels/5/messages%?after=301"))
playback({ state = "finish", id = "701", url = "https://cdn.discordapp.com/attachments/7/701/v.ogg" })
assert(streams[2].id == "901")
playback({ state = "finish", id = "901", url = "https://cdn.discordapp.com/attachments/7/901/v.ogg" })
assert(#streams == 2)

changes.speed()
assert(refreshes >= 3)
print("voice-message-tools ok")
