local fn t(key, values)
	local text = astral.i18n.t(key)
	for name, value in values or {} do
		text = text:gsub($"\{{name}}", || -> value)
	end
	return text
end

local EMOJI_CDN = "https://cdn.discordapp.com/emojis/"
local STICKER_CDN = "https://media.discordapp.net/stickers/"
local LOTTIE = 3
local GIF = 4
local MENU = "Copy Emoji Image Link^"
local ROW_BACKGROUND = 0x1497979F
local DIVIDER = 0x1F97979F
local DIVIDER_INSET = 55
local FOREGROUND = 0xFFFBFBFB
local ADMINISTRATOR = 8
local MANAGE_EXPRESSIONS = 1073741824
local SHEET_CLOSES_WITHIN_MS = 1000
local SETTINGS_OPEN_WITHIN_MS = 10000
local SETTINGS_SETTLE_MS = 500

local current

local fn emoji_from_url(key)
	local id = key:match("^(%d+)%.")
	if not id or not key:find("size=160", 1, true) then
		return nil
	end
	return { id = id }
end

local fn describe(emoji)
	local found = astral.discord.emoji(emoji.id)
	if not found then
		return nil
	end
	return { id = emoji.id, name = found.name, animated = found.animated == true }
end

local fn markup(emoji)
	return string.format("<%s:%s:%s>", emoji.animated and "a" or "", emoji.name, emoji.id)
end

local fn divider()
	return {
		type = astral.InsertNodeType.View,
		background = ROW_BACKGROUND,
		padding = { DIVIDER_INSET, 0, 0, 0 },
		fill = true,
		children = { { type = astral.InsertNodeType.View, background = DIVIDER, height = 0.5, fill = true } },
	}
end

local fn menu_row(label, icon, action)
	return {
		type = astral.InsertNodeType.View,
		background = ROW_BACKGROUND,
		row = true,
		padding = 12,
		fill = true,
		action = action,
		children = {
			{
				type = astral.InsertNodeType.Image,
				icon = icon,
				width = 24,
				height = 24,
				margin = { 4, 4, 16, 4 },
				color = FOREGROUND,
			},
			{ type = astral.InsertNodeType.Text, text = label, size = 16, weight = 500, color = FOREGROUND },
		},
	}
end

local fn can_manage(guild, me)
	local granted = astral.discord.permissions(guild.id, me)
	return granted != nil and (granted & (ADMINISTRATOR | MANAGE_EXPRESSIONS)) != 0
end

local fn managed_guilds()
	local me = astral.discord.me()
	local list = {}
	for _, guild in ipairs(me and astral.discord.guilds() or {}) do
		if can_manage(guild, me) then
			list[#list + 1] = guild
		end
	end
	table.sort(list, |a, b| -> astral.i18n.compare(a.name, b.name) < 0)
	return list
end

local fn emoji_extension(emoji)
	return emoji.animated and "gif" or "png"
end

local fn emoji_url(emoji)
	return string.format("%s%s.%s?size=128&quality=lossless", EMOJI_CDN, emoji.id, emoji_extension(emoji))
end

local fn emoji_expression(emoji)
	return {
		name = emoji.name,
		url = emoji_url(emoji),
		filename = emoji.name .. "." .. emoji_extension(emoji),
		settings = "emoji",
		upload = "Upload Emoji",
		unavailable = "EMOJI_UPLOADS_UNAVAILABLE",
	}
end

local fn file_stem(name)
	local stem = name:gsub("[^%w_-]+", "_"):gsub("^_+", ""):gsub("_+$", "")
	return stem != "" and stem or "sticker"
end

local fn sticker_extension(sticker)
	return sticker.format_type == GIF and "gif" or "png"
end

local fn sticker_url(sticker)
	return STICKER_CDN .. sticker.id .. "." .. sticker_extension(sticker) .. "?size=320"
end

local fn sticker_expression(sticker)
	return {
		name = sticker.name,
		url = sticker_url(sticker),
		filename = file_stem(sticker.name) .. "." .. sticker_extension(sticker),
		settings = "stickers",
		upload = "Create Sticker",
		unavailable = "STICKER_UPLOADS_UNAVAILABLE",
	}
end

local fn copy_url(url)
	local copied = astral.ui.copy(url)
	astral.ui.toast(t("EXPRESSION_TOOLS"), copied == false and t("COULD_NOT_COPY") or t("URL_COPIED"))
end

local fn renamed(expression, name)
	local extension = expression.filename:match("%.(%w+)$") or "png"
	local stem = expression.settings == "stickers" and file_stem(name) or name:gsub("[^%w_]+", "_")
	return $"{stem}.{extension}"
end

local open_sheets = {}

astral.events.on(astral.Event.SheetChange, fn(sheet)
	open_sheets[sheet.node] = sheet.state == "open" or nil
end)

local fn open_upload(expression, guild)
	astral.ui.dismiss()
	astral.ui.wait_for(|| -> next(open_sheets) == nil, { within = SHEET_CLOSES_WITHIN_MS })
	open_sheets = {}
	astral.ui.open($"discord://-/guilds/{guild.id}/settings/{expression.settings}")
	if astral.ui.wait_for(expression.upload, { within = SETTINGS_OPEN_WITHIN_MS }) then
		astral.sleep(SETTINGS_SETTLE_MS)
		astral.ui.press(expression.upload)
	end
end

local fn upload(expression, guild, name)
	expression.filename = renamed(expression, name)
	expression.name = name
	astral.net.request({ url = expression.url, timeout_ms = 15000 }, fn(response)
		local bytes = response
			and response.status == 200
			and response.body_base64
			and astral.base64.decode(response.body_base64)
		if not bytes or bytes == "" then
			astral.ui.toast(t("EXPRESSION_TOOLS"), t("COULD_NOT_FETCH", { name = expression.name }))
			return
		end
		if not astral.media.offer_pick(bytes, expression.filename) then
			astral.ui.toast(t("EXPRESSION_TOOLS"), t(expression.unavailable))
			return
		end
		astral.ui.toast(t("EXPRESSION_TOOLS"), t("CLONING", { name = expression.name, guild = guild.name }))
		astral.async(open_upload, expression, guild)
	end)
end

local fn matching(guilds, query)
	local wanted = astral.i18n.fold(query)
	local found = {}
	for _, guild in ipairs(guilds) do
		if wanted == "" or astral.i18n.fold(guild.name):find(wanted, 1, true) then
			found[#found + 1] = guild
		end
	end
	return found
end

local fn clone_items(guilds, query, name, by_action)
	local items = {
		{ type = astral.SheetItemType.Heading, text = t("NAME") },
		{ type = astral.SheetItemType.Input, action = "name", value = name, placeholder = t("EXPRESSION_NAME_PLACEHOLDER"), submit_label = t("NAME") },
		{ type = astral.SheetItemType.Input, key = "search", value = query, placeholder = t("SEARCH_SERVERS"), submit_label = t("SEARCH"), action = "search" },
		{ type = astral.SheetItemType.Heading, text = t("YOUR_SERVERS") },
	}
	local shown = matching(guilds, query)
	if #guilds == 0 then
		items[#items + 1] = { type = astral.SheetItemType.Text, text = t("NO_OWNED_SERVERS") }
	elseif #shown == 0 then
		items[#items + 1] = { type = astral.SheetItemType.Text, text = t("NO_SERVERS_MATCH") }
	end
	for _, guild in ipairs(shown) do
		local action = $"guild:{guild.id}"
		by_action[action] = guild
		items[#items + 1] = {
			type = astral.SheetItemType.Row,
			action = action,
			items = { { type = astral.SheetItemType.Text, text = guild.name } },
		}
	end
	return items
end

local fn clone_sheet(expression)
	local guilds = managed_guilds()
	local by_action = {}
	local query, name = "", expression.name
	local fn spec()
		return { title = t("CLONE_TO_SERVER"), subtitle = expression.name, items = clone_items(guilds, query, name, by_action), expanded = true }
	end
	local sheet
	sheet = astral.ui.sheet(spec(), fn(action, value)
		if action == "search" then
			query = type(value) == "string" and value or ""
			sheet:update(spec())
			return
		end
		if action == "name" then
			name = type(value) == "string" and value or name
			sheet:update(spec())
			return
		end
		local guild = by_action[action]
		local trimmed = name:match("^%s*(.-)%s*$")
		if guild and trimmed != "" then
			sheet:close()
			upload(expression, guild, trimmed)
		end
	end)
end

astral.ui.insert($"image:{EMOJI_CDN}", fn(node)
	local emoji = emoji_from_url(node.key)
	if emoji then
		current = emoji
	end
	return nil
end)

astral.ui.patch("Copy Emoji Image Link", || -> current and { radius = 0 } or nil)

astral.ui.insert(MENU, fn()
	if not current then
		return nil
	end
	return {
		divider(),
		menu_row(t("COPY_URL"), "res://ic_mana_link", "url"),
		divider(),
		menu_row(t("COPY_MARKUP"), "res://ic_mana_copy", "markup"),
		divider(),
		menu_row(t("CLONE"), "res://ic_mana_circle_plus", "clone"),
	}
end, fn(_, action)
	local emoji = current and describe(current)
	if not emoji then
		astral.ui.toast(t("EXPRESSION_TOOLS"), t("UNKNOWN_EMOJI"))
		return
	end
	if action == "url" then
		copy_url(emoji_url(emoji))
	elseif action == "markup" then
		local copied = astral.ui.copy(markup(emoji))
		astral.ui.toast(t("EXPRESSION_TOOLS"), copied == false and t("COULD_NOT_COPY") or t("MARKUP_COPIED"))
	elseif action == "clone" then
		clone_sheet(emoji_expression(emoji))
	end
end)

local STICKER_ANCHOR = "sticker-view-more^"
local DISCORD_FAVORITE_ANCHOR = "sticker-favorite^"
local BUTTON_BACKGROUND = 0x1F97979F

local favorites
local loading = false
local stickers = {}

local fn favorite_ids(settings)
	return settings.favorite_stickers?.sticker_ids or {}
end

local fn refresh_favorites()
	if loading then
		return
	end
	loading = true
	astral.discord.synced_settings("frecency", fn(settings)
		loading = false
		if settings then
			favorites = favorite_ids(settings)
			astral.ui.refresh()
		end
	end)
end

local fn contains(ids, sticker)
	for _, id in ipairs(ids) do
		if id == sticker then
			return true
		end
	end
	return false
end

local fn is_favorite(sticker)
	return contains(favorites or {}, sticker)
end

local fn sticker_info(sticker)
	if stickers[sticker] == nil then
		stickers[sticker] = false
		astral.discord.request({ method = "GET", path = $"/stickers/{sticker}" }, fn(response)
			local ok, body = pcall(astral.json.decode, response.body or "")
			if response.ok and ok and type(body) == "table" and type(body.name) == "string" then
				stickers[sticker] = { id = sticker, name = body.name, format_type = tonumber(body.format_type) }
				astral.ui.refresh()
			end
		end)
	end
	return stickers[sticker] or nil
end

local fn sticker_name(sticker)
	local info = sticker_info(sticker)
	return info?.name or sticker
end

local fn pressed_sticker()
	local pressed = astral.ui.last_press()
	return pressed and pressed:match("^message%.sticker:(%d+)$") or nil
end

local fn toggled(ids, sticker, adding)
	local updated = adding and { sticker } or {}
	for _, id in ipairs(ids) do
		if id != sticker then
			updated[#updated + 1] = id
		end
	end
	return updated
end

local fn toggle_favorite(sticker)
	local name = sticker_name(sticker)
	local adding
	astral.discord.change_synced_settings("frecency", fn(settings)
		local ids = favorite_ids(settings)
		adding = not contains(ids, sticker)
		settings.favorite_stickers ??= {}
		settings.favorite_stickers.sticker_ids = toggled(ids, sticker, adding)
	end, fn(settings, problem)
		if not settings then
			astral.log($"Failed to update favorite sticker {sticker}: {problem}")
			astral.ui.toast(t("EXPRESSION_TOOLS"), t("FAVORITES_UNAVAILABLE"))
			return
		end
		favorites = favorite_ids(settings)
		local key = adding and "ADDED_TO_FAVORITES" or "REMOVED_FROM_FAVORITES"
		astral.ui.toast(t("EXPRESSION_TOOLS"), t(key, { name = name }))
		astral.ui.refresh()
	end)
end

local fn sticker_button(label, action, position)
	return {
		type = astral.InsertNodeType.View,
		row = true,
		align = astral.Align.Center,
		background = BUTTON_BACKGROUND,
		radius = 8,
		padding = { 21, 10, 21, 10 },
		margin = position == astral.InsertPosition.End and { 0, 8, 0, 0 } or { 0, 0, 0, 8 },
		fill = true,
		justify = astral.Justify.Center,
		action = action,
		children = {
			{ type = astral.InsertNodeType.Text, text = label, size = 14, weight = 600, color = FOREGROUND },
		},
		position = position,
	}
end

local fn sticker_tools(sticker, position)
	local info = sticker_info(sticker)
	if not info or info.format_type == LOTTIE then
		return {}
	end
	return {
		sticker_button(t("COPY_URL"), "url", position),
		sticker_button(t("CLONE_STICKER"), "clone", position),
	}
end

local fn press_sticker_tool(_, action)
	local sticker = pressed_sticker()
	local info = sticker and sticker_info(sticker)
	if action == "favorite" and sticker then
		toggle_favorite(sticker)
	elseif action == "url" and info then
		copy_url(sticker_url(info))
	elseif action == "clone" and info then
		clone_sheet(sticker_expression(info))
	end
end

astral.ui.insert(STICKER_ANCHOR, fn()
	local sticker = pressed_sticker()
	if not sticker then
		return nil
	end
	sticker_info(sticker)
	if favorites == nil then
		refresh_favorites()
	end
	local buttons = {
		sticker_button(is_favorite(sticker) and t("UNFAVORITE") or t("FAVORITE"), "favorite", astral.InsertPosition.Start),
	}
	for _, button in ipairs(sticker_tools(sticker, astral.InsertPosition.Start)) do
		buttons[#buttons + 1] = button
	end
	return buttons
end, press_sticker_tool)

astral.ui.insert(DISCORD_FAVORITE_ANCHOR, fn()
	local sticker = pressed_sticker()
	if not sticker then
		return nil
	end
	local tools = sticker_tools(sticker, astral.InsertPosition.End)
	return #tools > 0 and tools or nil
end, press_sticker_tool)
