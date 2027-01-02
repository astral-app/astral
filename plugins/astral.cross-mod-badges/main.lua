local t = astral.i18n.t

local API = "https://api.domi-btnr.dev/clientmodbadges"
local ICON_NAME = "astral-cross-mod-"
local ICON_PREFIX = $"https://cdn.discordapp.com/badge-icons/{ICON_NAME}"
-- Numbers from here up are addons' badges. Discord drops a dragged badge in the wrong place when its number is large: 15000 works, 40000 doesn't.
local ADDON_NUMBERS = 10000
local FIRST_NUMBER = 12000
local LAYOUT_KEY = "layout"
-- Badges nobody has arranged yet go behind Discord's.
local UNPLACED = math.huge
local REQUEST_TIMEOUT_MS = 10000
local LONGEST_WAIT_MS = 1500
local HTTP_NOT_FOUND = 404

local number_by_id, id_by_number = {}, {}
local next_number = FIRST_NUMBER
local unsaved
-- The numbers of Discord's own badges this account shows, in order, and hides, as last heard from Discord.
local discord_shown, discord_hidden
-- The badges of addons whose hooks run before this one's.
local earlier = {}
local can_reorder = true
local offered = {}
local account

local fn follow_account()
	local current = astral.discord.me()
	if account != current then
		account = current
		discord_shown, discord_hidden, earlier, offered = nil, nil, {}, {}
		can_reorder = true
	end
end

-- Discord keeps a profile between launches and shows it before this addon has asked for its badges, so the icon's name carries the picture's address.
local fn icon_name(url)
	return ICON_NAME .. url:gsub(".", |byte| -> string.format("%02x", byte:byte()))
end

local fn icon_url(name)
	local url = name:gsub("%x%x", |pair| -> string.char(tonumber(pair, 16)))
	return url:startswith("https://") and url or nil
end

local fn badge_url(mod, entry, name)
	if type(entry) == "table" and type(entry.badge) == "string" then
		return entry.badge
	end
	return name and ($"{API}/badges/{mod}/{name}") or nil
end

local fn badges_from(body)
	local badges, copies = {}, {}
	if type(body) != "table" then
		return badges
	end
	for mod, list in body do
		for _, entry in ipairs(type(list) == "table" and list or {}) do
			local name = type(entry) == "string" and entry or (type(entry) == "table" and entry.name)
			local image = type(name) == "string" and badge_url(mod, entry, name)
			if image then
				local id = $"astral-cross-mod-{mod}-{tostring(name)}"
				copies[id] = (copies[id] or 0) + 1
				badges[#badges + 1] = {
					id = copies[id] > 1 and $"{id}-{copies[id]}" or id,
					description = (t("BADGE"):gsub("{mod}", mod):gsub("{name}", tostring(name))),
					icon = icon_name(image),
					image = image,
				}
			end
		end
	end
	return badges
end

local badges_by_user = astral.cache.lookup({
	at_once = 2,
	load = fn(users, done)
		local user = users[1]
		astral.net.request({ url = $"{API}/users/{user}", timeout_ms = REQUEST_TIMEOUT_MS }, fn(response)
			if response?.ok or response?.status == HTTP_NOT_FOUND then
				done({ [user] = badges_from(response.ok and response.json) })
			else
				done(nil, response)
			end
		end)
	end,
})

local fn hold_for(user, request)
	if user and badges_by_user:wait(user, || -> astral.net.release(request.id), LONGEST_WAIT_MS) then
		return astral.net.HOLD
	end
	return nil
end

astral.ui.image_rewrite(ICON_PREFIX, fn(url)
	local name = url:match("^" .. ICON_PREFIX:gsub("%p", "%%%0") .. "(%x+)")
	return name and icon_url(name) or nil
end)

local fn number_of(id)
	if not number_by_id[id] then
		number_by_id[id] = next_number
		id_by_number[next_number] = id
		next_number += 1
	end
	return number_by_id[id]
end

--- How this account arranged the badges added here: `shown` in order, each with the count of badges before it, and `hidden` as a set.
local fn layout_of(user)
	if user == astral.discord.me() then
		local ok, saved = pcall(astral.storage.account.get, LAYOUT_KEY)
		if ok and type(saved) == "table" then
			return saved
		end
	end
	return { shown = {}, hidden = {} }
end

--- The visible badges grouped by how many badges come before them, then the hidden ones. A badge the layout doesn't know comes last.
local fn arranged(user, extra)
	local layout = layout_of(user)
	local by_id, placed = {}, {}
	local groups, hidden = { [UNPLACED] = {} }, {}
	for _, badge in ipairs(extra) do
		by_id[badge.id] = badge
	end
	for _, place in ipairs(layout.shown) do
		placed[place.id] = true
	end
	for _, badge in ipairs(extra) do
		if layout.hidden[badge.id] then
			hidden[#hidden + 1] = badge
		elseif not placed[badge.id] then
			table.insert(groups[UNPLACED], badge)
		end
	end
	for _, place in ipairs(layout.shown) do
		if by_id[place.id] then
			groups[place.before] ??= {}
			table.insert(groups[place.before], by_id[place.id])
		end
	end
	return groups, hidden
end

--- Puts each group in front of the badge it belongs to. `counts(badge)` tells which badges the groups were counted by.
local fn merge(list, groups, counts, entry)
	local merged = astral.json.array()
	local passed = 0
	local fn add_group(before)
		for _, badge in ipairs(groups[before] or {}) do
			merged[#merged + 1] = entry(badge)
		end
		groups[before] = nil
	end
	add_group(0)
	for _, badge in ipairs(list) do
		merged[#merged + 1] = badge
		if counts(badge) then
			passed += 1
			add_group(passed)
		end
	end
	local rest = {}
	for before in groups do
		rest[#rest + 1] = before
	end
	table.sort(rest)
	for _, before in ipairs(rest) do
		add_group(before)
	end
	return merged
end

astral.net.intercept({
	method = "GET",
	path = "^/api/v%d+/users/%d+/profile$",
	request = |request| -> hold_for(request.path:match("/users/(%d+)/profile"), request),
	response = fn(request, response)
		local user = request.path:match("/users/(%d+)/profile")
		local extra = user and badges_by_user:peek(user)
		local has_extra = extra and #extra > 0
		local is_own = user == astral.discord.me()
		if response.status != 200 or not (has_extra or is_own) then
			return nil
		end
		local profile = astral.json.decode(response.body)
		if type(profile) != "table" then
			return nil
		end
		if is_own then
			follow_account()
			can_reorder = (profile.premium_type or 0) != 0
		end
		if not has_extra then
			return nil
		end
		local groups = arranged(user, extra)
		profile.badges = merge(type(profile.badges) == "table" and profile.badges or {}, groups, || -> true, |badge| -> {
			id = badge.id,
			description = badge.description,
			icon = badge.icon,
		})
		return { body = astral.json.encode(profile) }
	end,
})

local fn remember(badges)
	discord_shown, discord_hidden, earlier = {}, {}, {}
	for _, badge in ipairs(badges) do
		if badge.badge_id >= ADDON_NUMBERS then
			earlier[badge.badge_id] = true
		elseif badge.owned then
			table.insert(badge.hidden and discord_hidden or discord_shown, badge.badge_id)
		end
	end
end

local fn catalog_entry(badge, is_hidden)
	return {
		badge_id = number_of(badge.id),
		name = badge.description,
		description = t("CATALOG_DESCRIPTION"),
		rarity = 1,
		owned = true,
		hidden = is_hidden,
		has_updates = false,
		is_earnable = false,
		simple_icon_url = badge.image,
		simple_icon_raster_url = badge.image,
	}
end

local fn with_collection(user, extra, body)
	local has_extra = extra and #extra > 0
	local is_own = user == astral.discord.me()
	if is_own then
		follow_account()
		offered = {}
	elseif not has_extra then
		return nil
	end
	local collection = astral.json.decode(body)
	if type(collection) != "table" or type(collection.badges) != "table" then
		return nil
	end
	if is_own then
		remember(collection.badges)
	end
	if not has_extra then
		return nil
	end
	if is_own then
		for _, badge in ipairs(extra) do
			offered[badge.id] = true
		end
	end
	local groups, hidden = arranged(user, extra)
	collection.badges = merge(collection.badges, groups, |badge| -> badge.owned and not badge.hidden, |badge| -> catalog_entry(badge, false))
	for _, badge in ipairs(hidden) do
		collection.badges[#collection.badges + 1] = catalog_entry(badge, true)
	end
	return { body = astral.json.encode(collection) }
end

astral.net.intercept({
	method = "GET",
	path = "^/api/v%d+/users/@me/badges$",
	request = |request| -> hold_for(astral.discord.me(), request),
	response = fn(_, response)
		local user = astral.discord.me() or ""
		local extra = badges_by_user:peek(user)
		return response.status == 200 and with_collection(user, extra, response.body) or nil
	end,
})

--- Splits a list of badge numbers Discord is about to save into its own, in order, and this addon's as `{ id, before }`. The third value tells whether an addon that runs later has badges in it.
local fn split(numbers)
	local theirs, ours = astral.json.array(), {}
	local before, has_later = 0, false
	for _, number in ipairs(numbers) do
		local id = id_by_number[number]
		if id then
			offered[id] = true
			ours[#ours + 1] = { id = id, before = before }
		elseif number < ADDON_NUMBERS then
			theirs[#theirs + 1] = number
			before += 1
		elseif earlier[number] then
			before += 1
		else
			has_later = true
		end
	end
	return theirs, ours, has_later
end

--- Whether Discord's own badges stay in the order it knows. It refuses any order from an account without Nitro, so there a badge that was hidden doesn't count as a change.
local fn keeps_order(order)
	local last = 0
	for _, number in ipairs(order) do
		local position = table.contains(discord_shown or {}, number)
		if (position and position <= last) or (not position and can_reorder) then
			return false
		end
		last = position or last
	end
	return discord_shown != nil
end

local fn keeps_hidden(hidden)
	if not discord_hidden or #hidden != #discord_hidden then
		return false
	end
	for _, number in ipairs(hidden) do
		if not table.contains(discord_hidden, number) then
			return false
		end
	end
	return true
end

--- This addon's part of an arrangement; Discord sends only the lists that changed, so the other one stays as saved.
local fn new_layout(shown, hidden)
	local saved = layout_of(astral.discord.me())
	local layout = { shown = {}, hidden = {} }
	for id in saved.hidden do
		layout.hidden[id] = not (hidden and offered[id]) or nil
	end
	for _, place in ipairs(shown or {}) do
		layout.hidden[place.id] = nil
	end
	for _, place in ipairs(hidden or {}) do
		layout.hidden[place.id] = true
	end
	local fn keep(place)
		if not layout.hidden[place.id] then
			layout.shown[#layout.shown + 1] = place
		end
	end
	for _, place in ipairs(saved.shown) do
		if not (shown and offered[place.id]) then
			keep(place)
		end
	end
	for _, place in ipairs(shown or {}) do
		keep(place)
	end
	return layout
end

local fn list(value)
	return type(value) == "table" and value or nil
end

local fn restored(asked, answered)
	for _, number in ipairs(asked and list(answered) or {}) do
		if number >= ADDON_NUMBERS and not table.contains(asked, number) then
			return answered
		end
	end
	return asked or answered
end

-- Discord refuses a whole arrangement that names an addon's badge, so the last addon with badges in it takes all of them out.
-- The request is never answered here: every addon keeps its layout only once Discord has agreed.
astral.net.intercept({
	method = "PATCH",
	path = "^/api/v%d+/users/@me/badges/settings$",
	request = fn(request)
		unsaved = nil
		follow_account()
		local extra = badges_by_user:peek(astral.discord.me() or "")
		local settings = astral.json.decode(request.body or "")
		if not extra or #extra == 0 or type(settings) != "table" then
			return nil
		end
		local asked = { display_order = list(settings.display_order), hidden_badges = list(settings.hidden_badges) }
		local order, shown, later_shown, hidden, ours_hidden, later_hidden
		if asked.display_order then
			order, shown, later_shown = split(asked.display_order)
			settings.display_order = not keeps_order(order) and order or nil
		end
		if asked.hidden_badges then
			hidden, ours_hidden, later_hidden = split(asked.hidden_badges)
			settings.hidden_badges = not keeps_hidden(hidden) and hidden or nil
		end
		if not order and not hidden then
			return nil
		end
		unsaved = { request = request.id, asked = asked, order = order, hidden = hidden, layout = new_layout(shown, ours_hidden) }
		if later_shown or later_hidden then
			return nil
		end
		return { body = next(settings) == nil and "{}" or astral.json.encode(settings) }
	end,
	response = fn(request, response)
		local change = unsaved
		if change?.request != request.id or response.status // 100 != 2 then
			return nil
		end
		unsaved = nil
		local kept, problem = pcall(astral.storage.account.set, LAYOUT_KEY, change.layout)
		if not kept then
			astral.log("Failed to keep the badge arrangement:", problem)
		end
		discord_shown = change.order or discord_shown
		discord_hidden = change.hidden or discord_hidden
		local settings = astral.json.decode(response.body or "")
		if type(settings) != "table" then
			return nil
		end
		settings.display_order = restored(change.asked.display_order, settings.display_order)
		settings.hidden_badges = restored(change.asked.hidden_badges, settings.hidden_badges)
		return { body = astral.json.encode(settings) }
	end,
})
