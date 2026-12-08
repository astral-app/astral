local t = astral.i18n.t

local API = "https://api.astral.llc/v1/users/"
local ICON_FALLBACK = "https://api.astral.llc/v1/badges/"
local ICON_VERSION = 2
local ICON_PREFIX = "https://cdn.discordapp.com/badge-icons/astral-badge-"
local CATALOG_ID_BASE = 2100000000

local badges_by_user = {}
local icons = {}
local waiting = {}

local fn badges_from(body)
	local badges = {}
	local list = type(body) == "table" and body.badges
	for _, entry in ipairs(type(list) == "table" and list or {}) do
		if type(entry) == "table" and type(entry.id) == "string" and type(entry.icon) == "string" then
			icons[entry.id] = entry.icon
			badges[#badges + 1] = {
				id = $"astral-{entry.id}",
				description = tostring(entry.description or entry.id),
				icon = $"astral-badge-{entry.id}_{ICON_VERSION}",
				image = entry.icon,
			}
		end
	end
	return badges
end

local fn load(user, request_id)
	if waiting[user] then
		waiting[user][#waiting[user] + 1] = request_id
		return
	end
	waiting[user] = { request_id }
	astral.net.request({ url = $"{API}{user}/badges" }, fn(response)
		badges_by_user[user] = badges_from(response and response.json)
		for _, id in ipairs(waiting[user]) do
			astral.net.release(id)
		end
		waiting[user] = nil
	end)
end

local fn hold_for(user, request)
	if not user or badges_by_user[user] then
		return nil
	end
	load(user, request.id)
	return astral.net.HOLD
end

astral.ui.image_rewrite(ICON_PREFIX, fn(url)
	local id = url:match("^" .. ICON_PREFIX:gsub("%p", "%%%0") .. "([%w%-]+)")
	return id and (icons[id] or $"{ICON_FALLBACK}{id}.png?v={ICON_VERSION}") or nil
end)

astral.net.intercept({
	method = "GET",
	path = "^/api/v%d+/users/%d+/profile$",
	request = |request| -> hold_for(request.path:match("/users/(%d+)/profile"), request),
	response = fn(request, response)
		local user = request.path:match("/users/(%d+)/profile")
		local extra = user and badges_by_user[user]
		if response.status != 200 or not extra or #extra == 0 then
			return nil
		end
		local profile = astral.json.decode(response.body)
		if type(profile) != "table" then
			return nil
		end
		local merged = astral.json.array()
		for _, badge in ipairs(extra) do
			merged[#merged + 1] = { id = badge.id, description = badge.description, icon = badge.icon }
		end
		for _, badge in ipairs(type(profile.badges) == "table" and profile.badges or {}) do
			merged[#merged + 1] = badge
		end
		profile.badges = merged
		return { body = astral.json.encode(profile) }
	end,
})

local fn with_collection(extra, body)
	local collection = astral.json.decode(body)
	if type(collection) != "table" or type(collection.badges) != "table" then
		return nil
	end
	for index, badge in ipairs(extra) do
		collection.badges[#collection.badges + 1] = {
			badge_id = CATALOG_ID_BASE + index,
			name = badge.description,
			description = t("CATALOG_DESCRIPTION"),
			rarity = 1,
			owned = true,
			hidden = false,
			has_updates = false,
			is_earnable = false,
			simple_icon_url = badge.image,
			simple_icon_raster_url = badge.image,
		}
	end
	return { body = astral.json.encode(collection) }
end

local fn collection_owner(path)
	local user = path:match("/users/([^/]+)/badges")
	return user == "@me" and astral.discord.me() or user
end

astral.net.intercept({
	method = "GET",
	path = "^/api/v%d+/users/[^/]+/badges$",
	request = |request| -> hold_for(collection_owner(request.path), request),
	response = fn(request, response)
		local extra = badges_by_user[collection_owner(request.path) or ""]
		if response.status != 200 or not extra or #extra == 0 then
			return nil
		end
		return with_collection(extra, response.body)
	end,
})
