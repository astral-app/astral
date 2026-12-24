local links = require("lib.links")
local sources = require("lib.sources")
local t = astral.i18n.t

local HEAD_TIMEOUT_MS = 10000

local clips = {}
local loading = {}
local layer

local fn file_stem(name)
	local stem = tostring(name):gsub("[/\\:%c]", "_"):match("^%s*(.-)%s*$")
	return stem != "" and stem or t("PREVIEW")
end

local fn preview_attachment(message_id, index, clip)
	return {
		id = tostring(math.tointeger(tonumber(message_id)) - index),
		filename = file_stem(clip.title) .. (clip.content_type == "audio/mpeg" and ".mp3" or ".m4a"),
		url = clip.url,
		proxy_url = clip.url,
		content_type = clip.content_type,
		size = clip.size or 0,
		description = t("PREVIEW"),
	}
end

local fn measured(clip, done)
	astral.net.request({ url = clip.url, method = "HEAD", timeout_ms = HEAD_TIMEOUT_MS }, fn(response)
		local headers = response?.headers or {}
		clip.size = tonumber(headers["content-length"] or headers["Content-Length"] or "")
		done(clip)
	end)
end

local fn load(href, link, id)
	local waiting = loading[href]
	if waiting then
		waiting[#waiting + 1] = id
		return
	end
	loading[href] = { id }
	sources.load_clip(link, fn(clip)
		local fn finish(found)
			clips[href] = found or false
			local ids = loading[href]
			loading[href] = nil
			if found then
				layer:redraw(ids)
			end
		end
		if clip then
			measured(clip, finish)
		else
			finish(nil)
		end
	end)
end

local fn add_previews(message)
	if not tonumber(message.id) then
		return nil
	end
	local attachments = type(message.attachments) == "table" and message.attachments or {}
	local added = false
	for index, link in ipairs(links.in_message(message)) do
		if clips[link.href] == nil then
			load(link.href, link, message.id)
		end
		if clips[link.href] then
			attachments[#attachments + 1] = preview_attachment(message.id, index, clips[link.href])
			added = true
		end
	end
	message.attachments = attachments
	return added and message or nil
end

layer = astral.messages.layer(add_previews)
