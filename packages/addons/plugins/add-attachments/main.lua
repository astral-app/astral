local MAX_ATTACHMENTS = 10
local EDITABLE_TYPES = { [0] = true, [19] = true }
local VOICE_MESSAGE = 8192
local EXTENSIONS = { "png", "jpg", "jpeg", "gif", "webp", "heic", "mp4", "mov", "webm", "mp3", "m4a", "wav", "pdf", "txt", "zip", "json" }
local ICON = "res://ic_mana_attachment"
local t = astral.i18n.t

local fn has_flag(flags, flag)
	return math.floor((tonumber(flags) or 0) / flag) % 2 == 1
end

local fn editable(node)
	local message = node:message()
	local me = astral.discord.me()
	return type(message) == "table"
		and me != nil
		and type(message.author) == "table"
		and message.author.id == me
		and EDITABLE_TYPES[tonumber(message.type) or 0] == true
		and not has_flag(message.flags, VOICE_MESSAGE)
end

local fn fail(step, id, detail, message)
	astral.log($"Failed to {step} for message {id}:", detail)
	astral.ui.toast(t(message or "NOT_ADDED"))
end

local fn attachment_count(node)
	local message = node:message()
	local attachments = type(message) == "table" and message.attachments
	return type(attachments) == "table" and #attachments or 0
end

local fn attach(channel, id, uploaded, name)
	astral.discord.request({ method = "GET", path = $"/channels/{channel}/messages?around={id}&limit=1" }, fn(response)
		local found = response.ok and astral.json.decode(response.body or "")
		local message = type(found) == "table" and found[1]
		if type(message) != "table" or message.id != id then
			return fail("read the message", id, response.status)
		end
		local attachments = {}
		for _, existing in ipairs(message.attachments or {}) do
			attachments[#attachments + 1] = { id = existing.id }
		end
		if #attachments >= MAX_ATTACHMENTS then
			return astral.ui.toast(t("LIMIT_REACHED"))
		end
		attachments[#attachments + 1] = { id = uploaded.id, filename = name, uploaded_filename = uploaded.upload_filename }
		astral.discord.request({
			method = "PATCH",
			path = $"/channels/{channel}/messages/{id}",
			body = { attachments = attachments },
		}, fn(edited)
			if not edited.ok then
				return fail("attach the upload", id, edited.status)
			end
			astral.ui.toast(t("ATTACHMENTS_ADDED"))
		end)
	end)
end

local fn upload(channel, id, file)
	astral.ui.toast(t("UPLOADING"))
	astral.discord.request({
		method = "POST",
		path = $"/channels/{channel}/attachments",
		body = { files = { { id = "0", filename = file.name, file_size = #file.data, is_clip = false } } },
	}, fn(response)
		local slots = response.ok and astral.json.decode(response.body or "")
		local slot = type(slots) == "table" and type(slots.attachments) == "table" and slots.attachments[1]
		if type(slot) != "table" or type(slot.upload_url) != "string" then
			return fail("reserve an upload", id, response.status, "UPLOAD_FAILED")
		end
		astral.net.request({
			method = "PUT",
			url = slot.upload_url,
			headers = { ["content-type"] = "application/octet-stream" },
			body_base64 = astral.base64.encode(file.data),
			timeout_ms = 30000,
		}, fn(put)
			if not put or not put.ok then
				return fail("upload the file", id, put?.status, "UPLOAD_FAILED")
			end
			attach(channel, id, slot, file.name)
		end)
	end)
end

astral.ui.message_action(t("ADD"), fn(node)
	local channel, id = node.channel_id, node.message_id
	if attachment_count(node) >= MAX_ATTACHMENTS then
		return astral.ui.toast(t("LIMIT_REACHED"))
	end
	astral.files.pick(EXTENSIONS, fn(file, reason)
		if not file then
			if reason and reason != "cancelled" then
				astral.ui.toast(t("PICKER_FAILED"))
			end
			return
		end
		upload(channel, id, file)
	end)
end, { icon = ICON, when = editable })
