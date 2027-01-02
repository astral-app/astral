local t = astral.i18n.t

local FORMAT_IMAGE, FORMAT_VIDEO = 1, 2
local BUTTON_BACKGROUND = 0x8F000000
local BUTTON_PADDING = 10
local BUTTON_GAP = 8
local ICON_SIZE = 24

local fn is_gif(kind, url)
	return kind == "image/gif" or kind == "gifv" or (type(url) == "string" and url:lower():match("%.gif[%?]?") != nil)
end

local fn item_of(url, src, width, height, video)
	if type(url) != "string" or url == "" then
		return nil
	end
	return {
		url = url,
		src = type(src) == "string" and src != "" and src or url,
		width = math.tointeger(width) or 0,
		height = math.tointeger(height) or 0,
		format = video and FORMAT_VIDEO or FORMAT_IMAGE,
	}
end

local fn first_media(message)
	for _, attachment in ipairs(type(message.attachments) == "table" and message.attachments or {}) do
		local kind = type(attachment.content_type) == "string" and attachment.content_type or ""
		if kind:sub(1, 6) == "image/" or kind:sub(1, 6) == "video/" then
			if is_gif(kind, attachment.url) then
				return false
			end
			return item_of(
				attachment.url,
				attachment.proxy_url,
				attachment.width,
				attachment.height,
				kind:sub(1, 6) == "video/"
			)
		end
	end
	for _, embed in ipairs(type(message.embeds) == "table" and message.embeds or {}) do
		if embed.type == "gifv" then
			return false
		end
		local video, image = embed.video, embed.image or embed.thumbnail
		if type(video) == "table" and video.url then
			return item_of(video.url, video.proxy_url, video.width, video.height, true)
		end
		if type(image) == "table" and image.url then
			if is_gif(nil, image.url) then
				return false
			end
			return item_of(image.url, image.proxy_url, image.width, image.height, false)
		end
	end
	return false
end

local fn current()
	local target = astral.ui.last_message()
	local message = target and astral.discord.fetch("message", target)
	return message and first_media(message) or nil
end

local fn favorite(item)
	astral.discord.change_synced_settings("frecency", fn(settings)
		settings.favorite_gifs ??= {}
		settings.favorite_gifs.gifs ??= {}
		settings.favorite_gifs.gifs[item.url] = {
			format = item.format,
			src = item.src,
			width = item.width,
			height = item.height,
			order = astral.time.now_ms() // 1000,
		}
	end, fn(saved)
		if saved then
			astral.toasts.success(t("ADDED"))
		else
			astral.toasts.error(t("FAILED"))
		end
	end)
end

astral.ui.insert({ id = "viewer-more", path = "^" }, fn()
	if not current() then
		return nil
	end
	return {
		type = astral.InsertNodeType.View,
		row = true,
		position = astral.InsertPosition.Start,
		padding = BUTTON_PADDING,
		margin = { 0, 0, BUTTON_GAP, 0 },
		background = BUTTON_BACKGROUND,
		radius = ICON_SIZE / 2 + BUTTON_PADDING,
		action = "favorite",
		text = t("FAVORITE"),
		children = {
			{
				type = astral.InsertNodeType.Image,
				icon = "res://ic_mana_star",
				width = ICON_SIZE,
				height = ICON_SIZE,
				color = 0xFFFFFFFF,
			},
		},
	}
end, fn()
	local item = current()
	if item then
		favorite(item)
	end
end)
