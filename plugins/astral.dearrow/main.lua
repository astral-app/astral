local BRANDING_URL = "https://sponsor.ajay.app/api/branding/"
local THUMBNAIL_URL = "https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID=%s&time=%s"
local REMEMBERED = 500
local REMEMBERED_ANSWERS = 200
local HASH_PREFIX = 4
local REQUEST_TIMEOUT_MS = 10000
local REQUESTS_AT_ONCE = 6
local HTTP_OK, HTTP_NOT_FOUND = 200, 404
local t = astral.i18n.t

local section = astral.settings.section(t("REPLACE"))
section:choice("replace", t("REPLACE"), {
	astral.settings.option("all", t("REPLACE_ALL")),
	astral.settings.option("titles", t("REPLACE_TITLES")),
	astral.settings.option("thumbnails", t("REPLACE_THUMBNAILS")),
}, "all")
section:switch("by_default", t("DEARROW_BY_DEFAULT"), true, t("DEARROW_BY_DEFAULT_SUBTITLE"))
section:switch("show_toggle", t("SHOW_TOGGLE"), true, t("SHOW_TOGGLE_SUBTITLE"))

local branding, layer
local videos = astral.cache.lru(REMEMBERED)
local flipped = {}

local fn video_id(url)
	if type(url) != "string" then
		return nil
	end
	local host, path = url:match("^https?://([^/]+)(/[^#]*)")
	if not host then
		return nil
	end
	host = host:gsub("^www%.", ""):gsub("^m%.", ""):gsub("^music%.", "")
	local id
	if host == "youtu.be" then
		id = path:match("^/([%w_-]+)")
	elseif host == "youtube.com" or host == "youtube-nocookie.com" then
		id = path:match("^/embed/([%w_-]+)")
			or path:match("^/shorts/([%w_-]+)")
			or path:match("^/live/([%w_-]+)")
			or path:match("^/v/([%w_-]+)")
		if not id and path:match("^/watch%?") then
			id = path:match("[?&]v=([%w_-]+)")
		end
	end
	return id and #id == 11 and id or nil
end

local fn embed_video(embed)
	if type(embed) != "table" or type(embed.provider) != "table" or embed.provider.name != "YouTube" then
		return nil
	end
	return video_id(type(embed.video) == "table" and embed.video.url or nil) or video_id(embed.url)
end

local fn clean_title(title)
	return ($" {title}"):gsub("(%s)>(%S)", "%1%2"):sub(2)
end

local fn parse(id, response)
	local found = {}
	local title = type(response.titles) == "table" and response.titles[1]
	if
		type(title) == "table"
		and (tonumber(title.votes) or -1) >= 0
		and type(title.title) == "string"
		and title.title:match("%S")
	then
		found.title = clean_title(title.title)
	end
	local thumbnail = type(response.thumbnails) == "table" and response.thumbnails[1]
	if
		type(thumbnail) == "table"
		and (tonumber(thumbnail.votes) or -1) >= 0
		and not thumbnail.original
		and tonumber(thumbnail.timestamp)
	then
		found.thumbnail = THUMBNAIL_URL:format(id, tostring(thumbnail.timestamp))
	end
	return (found.title or found.thumbnail) and found or nil
end

local fn parse_all(answer)
	local found = {}
	for id, response in pairs(answer) do
		found[id] = type(response) == "table" and parse(id, response) or nil
	end
	return found
end

local fn hash_prefix(id)
	return astral.crypto.sha256(id):sub(1, HASH_PREFIX)
end

local fn wanted(message_id)
	local on = astral.settings.get("by_default", true) == true
	if flipped[message_id] then
		on = not on
	end
	return on
end

local fn apply(embed, found)
	local replace = astral.settings.get("replace", "all")
	local changed = false
	if found.title and replace != "thumbnails" and embed.title != found.title then
		embed.title = found.title
		changed = true
	end
	if
		found.thumbnail
		and replace != "titles"
		and type(embed.thumbnail) == "table"
		and embed.thumbnail.url != found.thumbnail
	then
		embed.thumbnail.url = found.thumbnail
		embed.thumbnail.proxy_url = found.thumbnail
		changed = true
	end
	return changed
end

local fn has_embedded_video(message)
	for _, embed in ipairs(type(message.embeds) == "table" and message.embeds or {}) do
		if embed_video(embed) then
			return true
		end
	end
	return false
end

local fn rebrand(message)
	if not message.id or not has_embedded_video(message) then
		return nil
	end
	videos:set(message.id, true)
	if not wanted(message.id) then
		return nil
	end
	local changed = false
	for _, embed in ipairs(message.embeds) do
		local id = embed_video(embed)
		local answer = id and branding:get(hash_prefix(id), message.id)
		local found = answer and answer[id]
		if found then
			changed = apply(embed, found) or changed
		end
	end
	return changed and message or nil
end

local fn load_branding(prefixes, done)
	local prefix = prefixes[1]
	astral.net.request({ url = BRANDING_URL .. prefix, timeout_ms = REQUEST_TIMEOUT_MS }, fn(response)
		if response?.status == HTTP_OK and type(response.json) == "table" then
			done({ [prefix] = parse_all(response.json) })
		elseif response?.status == HTTP_NOT_FOUND then
			done({})
		else
			done(nil, response)
		end
	end)
end

branding = astral.cache.lookup({
	load = load_branding,
	at_once = REQUESTS_AT_ONCE,
	capacity = REMEMBERED_ANSWERS,
	ready = |_, waiting| -> layer:redraw(waiting),
})

layer = astral.messages.layer(rebrand)

for _, setting in ipairs({ "replace", "by_default" }) do
	astral.settings.on_change(setting, || -> layer:redraw())
end

local fn flip(node)
	flipped[node.message_id] = not flipped[node.message_id]
	layer:redraw(node.message_id)
end

local fn has_video(node)
	return astral.settings.get("show_toggle", true) == true and videos:has(node.message_id)
end

astral.ui.message_action(t("SHOW_ORIGINAL_EMBED"), flip, {
	icon = "res://ic_mana_refresh",
	when = |node| -> has_video(node) and wanted(node.message_id),
})

astral.ui.message_action(t("DEARROW_EMBED"), flip, {
	icon = "res://ic_mana_image",
	when = |node| -> has_video(node) and not wanted(node.message_id),
})
