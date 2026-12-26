sent = "nothing"
local posted = {}

local fn post(body)
	sent = "nothing"

	astral.discord.request({ method = "POST", path = $"/channels/{astral.ui.composer_channel()}/messages", body = body }, fn(response)
		sent = response.ok ? "sent" : response.body

		if response.ok then
			posted[#posted + 1] = response.json
		end
	end)
end

function post_poll()
	post({
		poll = {
			question = { text = "astral e2e: tea or coffee?" },
			answers = { { poll_media = { text = "Tea" } }, { poll_media = { text = "Coffee" } } },
			duration = 1,
			allow_multiselect = false,
			layout_type = 1,
		},
	})
end

local VOICE_FLAG = 8192
local CLIP_NAME = "voice-message.ogg"
local CLIP_BYTES = 976
local CLIP = require("clip")

local fn send_clip(uploaded)
	post({
		flags = VOICE_FLAG,
		attachments = {
			{
				id = "0",
				filename = CLIP_NAME,
				uploaded_filename = uploaded,
				duration_secs = 1,
				waveform = "ECBQeKCwoHhQKBAgUHigsKB4UCgQIFB4oLCgeFAoECBQeKCwoHhQKA==",
			},
		},
	})
end

function post_voice()
	sent = "nothing"

	astral.discord.request({
		method = "POST",
		path = $"/channels/{astral.ui.composer_channel()}/attachments",
		body = { files = { { id = "0", filename = CLIP_NAME, file_size = CLIP_BYTES } } },
	}, fn(response)
		if not response.ok then
			sent = response.body
			return
		end

		local slot = response.json.attachments[1]

		astral.net.request({
			method = "PUT",
			url = slot.upload_url,
			headers = { ["content-type"] = "audio/ogg" },
			body_base64 = CLIP,
		}, fn(stored)
			if stored.ok then
				send_clip(slot.upload_filename)
			else
				sent = $"upload {stored.status} {stored.error}"
			end
		end)
	end)
end

function take_back()
	local waiting = #posted

	for _, message in ipairs(posted) do
		astral.discord.request({
			method = "DELETE",
			path = $"/channels/{message.channel_id}/messages/{message.id}",
		}, fn()
			waiting -= 1
			sent = waiting == 0 ? "taken back" : sent
		end)
	end

	posted = {}
end

function show_buttons()
	return astral.messages.send_local(astral.ui.composer_channel(), {
		content = "astral e2e: buttons",
		components = {
			{
				type = 1,
				components = {
					{ type = 2, style = 1, label = "e2e yes", custom_id = "yes" },
					{ type = 2, style = 4, label = "e2e no", custom_id = "no" },
				},
			},
		},
	})
end
