local t = astral.i18n.t
local settings = astral.settings.values

local HOME = "home-shell"
local SCREEN = "main-screen"
local MESSAGES_ROW = "navigation.messages"
local SERVER_ROW = "navigation.server:"
local ADD_SERVER_ROW = "navigation.add_server"
local YOU_BAR = "you-bar-card"
local PANEL = "channel-list-panel"
local NEW_MESSAGE = "messages.new"

local DOCK_PADDING = 40
local DOCK_GAP = 10
local DOCK_REST = 6
local DOCK_MARGIN = 16
local TARGET_SIZE = 48
local FIXED_SLOTS = 2
local YOU_BAR_HEIGHT = 60
local TOP_GAP = 32
local RADIUS = 24
local HANDLE_HEIGHT = 16
local GRIP_HEIGHT = 24
local HEADER_HEIGHT = 50
local SEARCH_HEIGHT = 104
local ICON_SIZE = 52
local TILE_WIDTH = 64
local TILE_HEIGHT = 82
local TILE_GAP = 12
local SIDE_PADDING = 16
local LIST_PADDING = 10
local LIST_HEIGHT = 68
local LIST_GAP = 4
local GRID_TOP = 14
local BOTTOM_PADDING = 40
local MINI_ICONS = 4
local MINI_INSET = 6
local FOLDER_SHIFT = 24
local MENU_WIDTH = 220
local MENU_TITLE = 44
local MENU_RULE = 4
local MENU_ROW = 45
local MENU_GAP = 8
local MENU_EDGE = 12

local HOLD_MS = 500
local SETTLE_MS = 30
local AFTER_SWIPE_MS = 200
local FADE_MS = 200
local MOST_TRIES = 8
local PAGE_SLOP = 4
local MOVE_DWELL_MS = 120
local MERGE_DWELL_MS = 350
local SLOP = 10
local FLING = 500
local MOST_BADGE = 99
local SERVERS = "servers"
local DMS = "dms"
local GRID = "grid"
local LIST = "list"
local ALL = "all"
local UNREAD = "unread"
local GUILD = "guild"
local FOLDER = "folder"
local DM = "dm"
local DIRECT = 1
local GROUP = 3
local WHITE = 0xFFFFFFFF
local CLEAR = 0x00000000
local DIM = 0x4C000000
local MENU_BORDER = 0x1F97979F
local BLUR_AMOUNT = 0.25
local OPAQUE = 0xFF000000
local SELECTED_TINT = 0x24000000
local COLOR_BITS = 0xFFFFFF
local HIDDEN_CHANNEL = 1 << 17
local SUBTLE = { mass = 1, stiffness = 300, damping = 34 }
local BOUNCE = { mass = 4, stiffness = 300, damping = 40 }
local QUICK = { mass = 1, stiffness = 700, damping = 50 }

local appearance = astral.settings.section(t("APPEARANCE"))
appearance:switch("animateAvatars", t("ANIMATE"), true, { subtitle = t("ANIMATE_SUBTITLE") })
appearance:switch("preferFriendNicknames", t("NICKNAMES"), true, { subtitle = t("NICKNAMES_SUBTITLE") })
local gestures = astral.settings.section(t("GESTURES"))
gestures:switch("softDockGestures", t("SOFT"), false, { subtitle = t("SOFT_SUBTITLE") })
gestures:switch("carousel", t("CAROUSEL"), false, { subtitle = t("CAROUSEL_SUBTITLE") })
gestures:switch("haptics", t("HAPTICS"), false, { subtitle = t("HAPTICS_SUBTITLE") })
gestures:switch("pullToMarkRead", t("PULL"), false, { subtitle = t("PULL_SUBTITLE") })

local session = astral.storage.get("session", {})
local ui = {
	expanded = false,
	view = session.view == DMS and DMS or SERVERS,
	folder = session.folder,
	filter = ALL,
	query = "",
	renaming = false,
	-- A new number draws the search field again, which empties it.
	search = 0,
}
-- How far each list is scrolled, and how far it was without a search or a filter.
local scrolls = {}
local kept_scrolls = session.offsets or {}
-- Where each list on screen started. A new number has Phoenix put them there again.
local starts = {}
local placed = 1
-- A new number has Phoenix bring the page of the view on screen again.
local turned = { seq = 1, animated = false }
local nearing = { left = 0 }

local region
local nodes = {}
local folders = {}
local counts = {}
local people = {}
local selected = {}
local position
local offset = 0
local drag
local is_due = false
local changed

local servers = astral.live({ from = astral.LiveSource.Servers, on_change = || -> changed() })
local channels = astral.live({ from = astral.LiveSource.PrivateChannels, on_change = || -> changed() })

local fn clamp(value, least, most)
	return math.max(least, math.min(most, value))
end

local fn index_of(list, wanted)
	for index, value in ipairs(list) do
		if value == wanted then
			return index
		end
	end
	return nil
end

local fn trimmed(text)
	return text:match("^%s*(.-)%s*$")
end

local fn haptic()
	if settings.haptics then
		astral.ui.haptic("light")
	end
end

-- Kept for each account, and there is none until Discord has signed in.
local fn kept(key)
	local is_read, value = pcall(astral.storage.account.get, key)
	return is_read and value or {}
end

local fn keep(key, value)
	pcall(astral.storage.account.set, key, value)
end

-- Sizes, by the same rules as the original: 48 point targets, five to seven of them.
local fn dock_sizes(width)
	local dock = clamp(width - DOCK_MARGIN * 2, 80, 454)
	local fn scale_for(count)
		return (dock - DOCK_GAP * (count - 1) - DOCK_PADDING) / (TARGET_SIZE * count)
	end
	local count = 5
	for more = 6, 7 do
		if math.abs(1 - scale_for(more)) < math.abs(1 - scale_for(count)) then
			count = more
		end
	end
	local item = math.max(1, math.floor(TARGET_SIZE * scale_for(count) + 0.5))
	return { width = dock, item = item, height = item + 32, slots = count - FIXED_SLOTS }
end

local fn sizes()
	local screen = astral.ui.screen()
	if not screen then
		return nil
	end
	local dock = dock_sizes(screen.width)
	local bottom = screen.insets.bottom + YOU_BAR_HEIGHT
	local room = screen.height - bottom - screen.insets.top
	local rest = dock.height - DOCK_REST
	local drawer = math.max(dock.height, room - TOP_GAP)
	return {
		screen = screen,
		dock = dock,
		left = math.max(0, math.floor((screen.width - dock.width) / 2 + 0.5)),
		top = screen.insets.top,
		room = room,
		rest = rest,
		drawer = drawer,
		distance = drawer - rest,
		page = drawer - HANDLE_HEIGHT - HEADER_HEIGHT,
	}
end

local fn layout_of(view)
	local layout = astral.storage.get("layout", GRID)
	return view == DMS and astral.storage.get("dmLayout", layout) or layout
end

local fn is_at_top(scope)
	return (scrolls[scope] or 0) <= 0
end

local fn list_key(page, scope)
	return $"list:{scope}:{layout_of(page)}"
end

local fn placing(size, layout)
	if layout == LIST then
		return {
			columns = 1,
			left = LIST_PADDING,
			top = LIST_PADDING,
			across = 0,
			down = LIST_HEIGHT + LIST_GAP,
			width = size.dock.width - LIST_PADDING * 2,
			height = LIST_HEIGHT,
		}
	end
	local content = size.dock.width - SIDE_PADDING * 2
	local columns = math.max(3, math.floor((content + TILE_GAP) / (TILE_WIDTH + TILE_GAP)))
	return {
		columns = columns,
		left = SIDE_PADDING,
		top = GRID_TOP,
		across = math.max(TILE_WIDTH + TILE_GAP, (content - TILE_WIDTH) / (columns - 1)),
		down = TILE_HEIGHT + TILE_GAP,
		width = TILE_WIDTH,
		height = TILE_HEIGHT,
	}
end

-- What the drawer shows.
local fn badge_of(id)
	return counts[id] or { mentions = 0, unread = false }
end

local fn server(id, folder)
	local row = servers:get(id)
	if not row then
		return nil
	end
	local badge = badge_of(id)
	local picture = { id = id, icon = row.icon }
	return {
		kind = GUILD,
		id = id,
		name = row.name,
		folder = folder,
		picture = astral.discord.image_url("server_icon", picture, { size = 128 }),
		moving = (row.icon or ""):startswith("a_") and astral.discord.image_url("server_icon", picture, { size = 128, animated = true }) or nil,
		mentions = badge.mentions,
		unread = badge.unread or badge.mentions > 0,
	}
end

local fn server_nodes()
	local found, listed = {}, {}
	for folders as entry do
		local children, mentions, unread = {}, 0, false
		for entry.guild_ids as id do
			listed[id] = true
			local item = server(id, entry.id and tostring(entry.id) or nil)
			if item then
				children[#children + 1] = item
				mentions += item.mentions
				unread = unread or item.unread
			end
		end
		if entry.id and #children > 0 then
			found[#found + 1] = {
				kind = FOLDER,
				id = tostring(entry.id),
				name = entry.name,
				color = entry.color,
				children = children,
				mentions = mentions,
				unread = unread,
			}
		elseif not entry.id then
			table.move(children, 1, #children, #found + 1, found)
		end
	end
	-- Discord puts servers it has no place for yet on top, the newest first.
	local fresh, joined = {}, {}
	for servers:all() as row do
		if not listed[row.id] then
			fresh[#fresh + 1] = server(row.id)
			joined[row.id] = astral.discord.stored("guilds", row.id)?.joined_at_ms or 0
		end
	end
	table.sort(fresh, |left, right| -> joined[left.id] > joined[right.id])
	return table.move(found, 1, #found, #fresh + 1, fresh)
end

local fn name_of(user)
	local nickname = settings.preferFriendNicknames and astral.discord.nickname(user.id)
	return nickname or user.global_name or user.username
end

local fn message_item(row)
	local ids, names, first = row.recipient_ids or people[row.id] or {}, {}, nil
	for ids as id do
		local user = astral.discord.user(id)
		if user then
			first = first or user
			names[#names + 1] = name_of(user)
		end
	end
	local picture, moving
	if row.type == DIRECT and first then
		picture = astral.discord.avatar_url(first, { size = 128 })
		moving = (first.avatar or ""):startswith("a_") and astral.discord.avatar_url(first, { size = 128, animated = true }) or nil
	elseif row.icon then
		picture = $"https://cdn.discordapp.com/channel-icons/{row.id}/{row.icon}.webp?size=128"
	end
	local state = astral.discord.read_state(row.id)
	return {
		kind = DM,
		id = row.id,
		name = row.name or (#names > 0 and table.concat(names, ", ")) or t("DIRECT_MESSAGE"),
		picture = picture,
		moving = moving,
		mentions = state?.mention_count or 0,
		unread = state?.unread or false,
		last = state?.last_message_id or row.id,
	}
end

local fn is_newer(left, right)
	return #left == #right and left > right or #left > #right
end

local fn message_nodes()
	local items, places = {}, {}
	for channels:all() as row do
		if (row.type == DIRECT or row.type == GROUP) and not row.is_message_request and not row.is_spam then
			items[#items + 1] = message_item(row)
		end
	end
	for index, id in ipairs(kept("dmOrder")) do
		places[id] = index
	end
	table.sort(items, fn(left, right)
		local first, second = places[left.id], places[right.id]
		if first and second then
			return first < second
		end
		if first or second then
			return first != nil
		end
		return left.last != right.last and is_newer(left.last, right.last)
	end)
	return items
end

local fn matches(item)
	local query = astral.i18n.fold(trimmed(ui.query))
	return (query == "" or astral.i18n.fold(item.name):find(query, 1, true) != nil) and (ui.filter == ALL or item.unread)
end

local fn filtered(items)
	local query = trimmed(ui.query)
	if query == "" and ui.filter == ALL then
		return items
	end
	local found = {}
	for items as item do
		if item.kind != FOLDER then
			if matches(item) then
				found[#found + 1] = item
			end
		else
			local children = {}
			for item.children as child do
				if matches(child) then
					children[#children + 1] = child
				end
			end
			if query != "" then
				table.move(children, 1, #children, #found + 1, found)
			elseif #children > 0 then
				local copy = table.clone(item)
				copy.children = children
				found[#found + 1] = copy
			end
		end
	end
	return found
end

local fn folder_of(items, id)
	for items as item do
		if item.kind == FOLDER and item.id == id then
			return item
		end
	end
	return nil
end

-- How it is drawn.
local tokens

local fn view(fields)
	fields.type = astral.InsertNodeType.View
	return fields
end

local fn words(text, size, color, fields)
	local node = fields or {}
	node.type, node.text, node.size, node.color = astral.InsertNodeType.Text, text, size, color
	node.max_lines = 1
	return node
end

local fn icon(name, size, color)
	return { type = astral.InsertNodeType.Image, icon = $"res://{name}", width = size, height = size, color = color }
end

-- A view that lets fingers through to what is behind it, or takes none itself.
local fn phoenix(props, fields)
	fields.type, fields.kind, fields.props = astral.InsertNodeType.Native, "view", props
	return fields
end

local fn initials(name)
	local letters = {}
	for word in name:gmatch("%S+") do
		if #letters < 2 then
			letters[#letters + 1] = astral.text.truncate(word, 1, "")
		end
	end
	return #letters > 0 and table.concat(letters):upper() or "?"
end

local fn badge(item, size, is_small)
	if item.mentions > 0 then
		local text = item.mentions > MOST_BADGE and $"{MOST_BADGE}+" or tostring(item.mentions)
		local height = is_small and 18 or 20
		local width = math.max(height, 10 + 6 * #text)
		return view({
			absolute = true,
			margin = { size - width + 5, size - height + 4, 0, 0 },
			width = width,
			height = height,
			radius = height / 2,
			background = tokens.BACKGROUND_BASE_LOWEST,
			justify = astral.Justify.Center,
			align = astral.Align.Center,
			children = { view({
				width = width - 4,
				height = height - 4,
				radius = height / 2 - 2,
				background = tokens.STATUS_DANGER,
				justify = astral.Justify.Center,
				align = astral.Align.Center,
				children = { words(text, is_small and 9 or 10, WHITE, { weight = 800 }) },
			}) },
		})
	end
	if item.unread then
		local outer = is_small and 13 or 14
		return view({
			absolute = true,
			margin = { size - outer + 3, size - outer + 3, 0, 0 },
			width = outer,
			height = outer,
			radius = outer / 2,
			background = tokens.BACKGROUND_BASE_LOWEST,
			justify = astral.Justify.Center,
			align = astral.Align.Center,
			children = { view({ width = outer - 4, height = outer - 4, radius = outer / 2 - 2, background = tokens.TEXT_DEFAULT }) },
		})
	end
	return nil
end

local fn radius_of(item, size)
	if item.kind == DM then
		return size / 2
	end
	return size >= 44 and 16 or math.max(5, math.floor(size * 0.28 + 0.5))
end

local fn fill_of(item)
	if item.kind == FOLDER then
		return item.color and OPAQUE | (item.color & COLOR_BITS) or tokens.GUILD_FOLDER_BACKGROUND
	end
	return item.kind == GUILD and tokens.BACKGROUND_BRAND or tokens.BACKGROUND_BASE_LOWER
end

local artwork
artwork = fn(item, size, fields)
	local radius, children = radius_of(item, size), {}
	if item.kind == FOLDER then
		local mini = math.floor(size * 0.34)
		for index = 1, math.min(MINI_ICONS, #item.children) do
			local far = size - mini - MINI_INSET
			children[index] = artwork(item.children[index], mini, {
				absolute = true,
				margin = { index % 2 == 1 and MINI_INSET or far, index <= 2 and MINI_INSET or far, 0, 0 },
			})
		end
	elseif item.picture then
		children[1] = {
			type = astral.InsertNodeType.Image,
			uri = fields?.moves and item.moving or item.picture,
			animated = fields?.moves and item.moving != nil or nil,
			width = size,
			height = size,
			radius = radius,
			cover = true,
		}
	else
		children[1] = words(initials(item.name), math.max(10, math.floor(size * 0.34 + 0.5)), item.kind == GUILD and WHITE or tokens.TEXT_DEFAULT, { weight = 700 })
	end
	local tile = {
		width = size,
		height = size,
		radius = radius,
		background = (item.kind == FOLDER or not item.picture) and fill_of(item) or nil,
		justify = astral.Justify.Center,
		align = astral.Align.Center,
		fixed = true,
		children = children,
	}
	for name, value in fields or {} do
		if name != "moves" then
			tile[name] = value
		end
	end
	return view(tile)
end

local fn label_of(item)
	local name = item.name or t("FOLDER")
	if item.mentions > 0 then
		return $"{name}, {t("MENTIONS", { count = item.mentions })}"
	end
	return item.unread and $"{name}, {t("UNREAD")}" or name
end

local fn is_selected(item)
	return item.kind != FOLDER and item.id == (item.kind == GUILD and selected.server or selected.channel)
end

local fn with(list, extra)
	list[#list + 1] = extra
	return list
end

-- The dock.
local fn dock_tile(item, size, left, key)
	local children = {}
	if is_selected(item) then
		children[1] = phoenix({ borderWidth = 3, borderColor = tokens.TEXT_MUTED }, {
			absolute = true,
			width = size + 6,
			height = size + 6,
			radius = size / 3 + 3,
		})
	end
	with(children, artwork(item, size, { absolute = true, margin = { 3, 3, 0, 0 } }))
	local mark = badge(item, size, true)
	if mark then
		mark.margin[1] += 3
		mark.margin[2] += 3
		with(children, mark)
	end
	return view({
		key = key,
		absolute = true,
		margin = { left - 3, 0, 0, 0 },
		width = size + 6,
		height = size + 6,
		action = astral.names.make("open", item.kind, item.id),
		long_action = astral.names.make("menu", item.kind, item.id),
		label = label_of(item),
		children = children,
	})
end

local fn message_badge(items)
	local total = { mentions = 0, unread = false }
	for items as item do
		total.mentions += item.mentions
		total.unread = total.unread or item.unread
	end
	return total
end

local fn has_carousel(dock, items)
	return settings.carousel and #items > dock.slots
end

local fn dock_face(size, items, messages)
	local dock, item = size.dock, size.dock.item
	local step = item + DOCK_GAP
	local tiles = {}
	local is_carousel = has_carousel(dock, items)
	for index = 1, is_carousel and #items or math.min(dock.slots, #items) do
		tiles[index] = dock_tile(items[index], item, DOCK_PADDING / 2 + (is_carousel and 0 or (index - 1) * step), $"dock:{items[index].id}")
	end
	local after = DOCK_PADDING / 2 + dock.slots * step
	local total = message_badge(messages)
	local more = math.max(10, math.floor((item * 0.8 - 5) / 2)) * 2 + 5
	local children = {
		view({
			absolute = true,
			margin = { (dock.width - 38) / 2, 6, 0, 0 },
			width = 38,
			height = 5,
			radius = 3,
			background = tokens.TEXT_MUTED,
		}),
		phoenix({ clip = true }, {
			absolute = true,
			margin = { 0, HANDLE_HEIGHT - 3, 0, 0 },
			width = is_carousel and after - DOCK_GAP / 2 or dock.width,
			height = item + 6,
			children = tiles,
		}),
		view({
			absolute = true,
			margin = { after - DOCK_GAP / 2, HANDLE_HEIGHT + item * 0.15, 0, 0 },
			width = 1,
			height = math.floor(item * 0.7 + 0.5),
			background = tokens.BORDER_SUBTLE,
		}),
		view({
			absolute = true,
			margin = { after, HANDLE_HEIGHT, 0, 0 },
			width = item,
			height = item,
			radius = 16,
			background = tokens.BACKGROUND_SECONDARY_ALT,
			justify = astral.Justify.Center,
			align = astral.Align.Center,
			action = "messages",
			label = label_of({ name = t("DIRECT_MESSAGES"), mentions = total.mentions, unread = total.unread }),
			children = { icon("ic_mana_chat", 24, tokens.ICON_SUBTLE), badge(total, item, true) },
		}),
		view({
			absolute = true,
			margin = { after + step, HANDLE_HEIGHT, 0, 0 },
			width = item,
			height = item,
			justify = astral.Justify.Center,
			align = astral.Align.Center,
			action = "expand",
			label = t("VIEW_ALL"),
			children = { icon("ic_mana_grid_square", more, tokens.ICON_SUBTLE) },
		}),
	}
	return phoenix({ pointerEvents = ui.expanded and "none" or "auto" }, {
		key = "dock",
		absolute = true,
		width = dock.width,
		height = size.rest,
		children = { view({
			key = "dock_touch",
			width = dock.width,
			height = size.rest,
			touch = true,
			action = "dock",
			label = t("DOCK"),
			children = children,
		}) },
	})
end

-- The open drawer.
local fn place_of(index, place)
	return place.left + ((index - 1) % place.columns) * place.across, place.top + ((index - 1) // place.columns) * place.down
end

local fn item_face(item, place, moves, fields)
	local is_list = place.columns == 1
	local is_chosen = is_selected(item) or fields?.is_target
	local picture = artwork(item, ICON_SIZE, { moves = moves })
	local mark = badge(item, ICON_SIZE, false)
	local picture_view = view({ width = ICON_SIZE, height = ICON_SIZE, fixed = true, children = { picture, mark } })
	local name = words(item.name or t("FOLDER"), is_list and 16 or 12, is_selected(item) and tokens.TEXT_BRAND or tokens.TEXT_DEFAULT, {
		weight = is_selected(item) and 700 or 500,
		grow = is_list,
	})
	if is_list then
		return {
			row = true,
			align = astral.Align.Center,
			width = place.width,
			height = place.height,
			radius = 12,
			padding = { LIST_PADDING, 0, LIST_PADDING, 0 },
			background = is_chosen and SELECTED_TINT | (tokens.TEXT_BRAND & COLOR_BITS) or CLEAR,
			children = {
				picture_view,
				view({ width = 14, height = 1, fixed = true }),
				name,
				item.kind == FOLDER and icon("ic_mana_chevron_small_right", 24, tokens.TEXT_MUTED) or nil,
			},
		}
	end
	return {
		align = astral.Align.Center,
		width = place.width,
		height = place.height,
		children = {
			phoenix({ borderWidth = 3, borderColor = is_chosen and tokens.TEXT_BRAND or CLEAR }, {
				width = 62,
				height = 62,
				radius = item.kind == DM and 31 or 20,
				justify = astral.Justify.Center,
				align = astral.Align.Center,
				children = { picture_view },
			}),
			view({ width = place.width, height = 18, margin = { 0, 2, 0, 0 }, align = astral.Align.Center, children = { name } }),
		},
	}
end

local fn empty_text(page)
	if trimmed(ui.query) != "" then
		return t("NO_MATCHES")
	end
	if ui.filter == UNREAD then
		return t("CAUGHT_UP")
	end
	return t(page == SERVERS and "NO_SERVERS" or "NO_MESSAGES")
end

local fn item_list(page, items, size, scope, height)
	local place = placing(size, layout_of(page))
	local tiles = {}
	for index, item in ipairs(items) do
		local left, top = place_of(index, place)
		local tile = item_face(item, place, ui.expanded and ui.view == page and settings.animateAvatars)
		tile.key = $"{scope}:{item.id}"
		tile.absolute = true
		tile.margin = { left, top, 0, 0 }
		tile.label = label_of(item)
		tile.action = astral.names.make("open", item.kind, item.id)
		tile.long_action = item.kind != DM and astral.names.make("menu", item.kind, item.id) or nil
		tile.drag_action = astral.names.make("drag", scope, item.id)
		tiles[index] = view(tile)
	end
	if #items == 0 then
		tiles[1] = view({
			width = size.dock.width,
			height = 180,
			justify = astral.Justify.Center,
			align = astral.Align.Center,
			children = { words(empty_text(page), 16, tokens.TEXT_DEFAULT, { weight = 600 }) },
		})
	end
	local rows = math.ceil(#items / place.columns)
	local content = math.max(height, place.top + rows * place.down + BOTTOM_PADDING)
	local key = list_key(page, scope)
	starts[key] = starts[key] or kept_scrolls[scope] or 0
	-- Phoenix brings this on screen once, which puts a new list where it was left.
	with(tiles, phoenix({ reveal = { seq = placed, animated = false }, pointerEvents = "none" }, {
		key = "left_at",
		absolute = true,
		margin = { 0, clamp(starts[key], 0, content - height), 0, 0 },
		width = 1,
		height = height,
	}))
	return {
		type = astral.InsertNodeType.Native,
		kind = "scroll",
		key = key,
		-- At its top the list stands still for a finger going down, which closes the drawer.
		props = { scrollIndicator = false, bounces = not is_at_top(scope), scrollLocked = ui.pulling },
		scroll_action = astral.names.make("scrolled", scope),
		absolute = true,
		width = size.dock.width,
		height = height,
		children = { view({
			width = size.dock.width,
			height = content,
			children = tiles,
		}) },
	}
end

local fn pill(text, action, is_on)
	return view({
		height = 30,
		padding = { 14, 0, 14, 0 },
		radius = 15,
		justify = astral.Justify.Center,
		align = astral.Align.Center,
		background = is_on and tokens.BACKGROUND_SECONDARY_ALT or CLEAR,
		action = action,
		label = text,
		children = { words(text, 14, is_on and tokens.TEXT_DEFAULT or tokens.TEXT_MUTED, { weight = 600 }) },
	})
end

local fn search_row(page, size)
	return view({
		key = $"search:{page}",
		width = size.dock.width,
		height = SEARCH_HEIGHT,
		padding = { 14, 10, 14, 10 },
		children = {
			view({
				row = true,
				align = astral.Align.Center,
				fill = true,
				height = 40,
				radius = 20,
				padding = { 12, 0, 12, 0 },
				background = tokens.BACKGROUND_SECONDARY_ALT,
				children = {
					icon("ic_mana_magnifying_glass", 18, tokens.TEXT_MUTED),
					{
						type = astral.InsertNodeType.Input,
						key = $"query:{page}:{ui.search}",
						width = size.dock.width - 28 - 24 - 26,
						height = 40,
						margin = { 8, 0, 0, 0 },
						size = 16,
						color = tokens.TEXT_DEFAULT,
						placeholder = t(page == SERVERS and "SEARCH_SERVERS" or "SEARCH_MESSAGES"),
						action = "searched",
						change_action = "search",
					},
				},
			}),
			view({
				row = true,
				height = 34,
				margin = { 0, 10, 0, 0 },
				radius = 17,
				padding = 2,
				background = tokens.BACKGROUND_BASE_LOWER,
				children = {
					pill(t("ALL"), astral.names.make("filter", ALL), ui.filter == ALL),
					pill(t("UNREADS"), astral.names.make("filter", UNREAD), ui.filter == UNREAD),
				},
			}),
		},
	})
end

local fn button(name, label, action, size)
	return view({
		width = 44,
		height = 44,
		justify = astral.Justify.Center,
		align = astral.Align.Center,
		fixed = true,
		action = action,
		label = label,
		children = { icon(name, size or 24, size and tokens.TEXT_DEFAULT or tokens.TEXT_MUTED) },
	})
end

local fn tab(text, page, width)
	local is_on = ui.view == page
	return view({
		width = width,
		height = 44,
		justify = astral.Justify.Center,
		align = astral.Align.Center,
		action = astral.names.make("view", page),
		label = text,
		children = {
			words(text, 14, is_on and tokens.TEXT_DEFAULT or tokens.TEXT_MUTED, { weight = 600 }),
			view({ width = width - 24, height = 3, radius = 2, margin = { 0, 8, 0, 0 }, background = is_on and tokens.TEXT_BRAND or CLEAR }),
		},
	})
end

local fn header(size, folder)
	local is_grid = layout_of(ui.view) == GRID
	local width = size.dock.width - 24 - 88
	local children
	if folder and ui.view == SERVERS then
		local title = ui.renaming
				and {
					type = astral.InsertNodeType.Input,
					key = $"rename:{folder.id}",
					width = width - 44,
					height = 40,
					size = 20,
					color = tokens.TEXT_DEFAULT,
					value = folder.name or "",
					placeholder = t("FOLDER_NAME"),
					action = "rename",
				}
			or view({
				width = width - 44,
				height = 40,
				justify = astral.Justify.Center,
				action = "renaming",
				label = t("RENAME", { name = folder.name or t("FOLDER") }),
				children = { words(folder.name or t("FOLDER"), 20, tokens.TEXT_DEFAULT, { weight = 700 }) },
			})
		children = { button("ic_mana_arrow_small_left", t("BACK"), "back", 30), title }
	else
		children = { tab(t("SERVERS"), SERVERS, width / 2), tab(t("DIRECT_MESSAGES"), DMS, width / 2) }
	end
	with(children, button(is_grid and "ic_mana_list_view" or "ic_mana_grid_square", t(is_grid and "LIST_VIEW" or "GRID_VIEW"), "layout"))
	with(children, button("ic_mana_plus_large", t(ui.view == SERVERS and "CREATE_SERVER" or "CREATE_MESSAGE"), "create"))
	return view({
		key = "header",
		row = true,
		align = astral.Align.Center,
		width = size.dock.width,
		height = HEADER_HEIGHT,
		padding = { 12, 0, 12, 0 },
		children = children,
	})
end

local fn drawer_face(size, items, messages, folder)
	local height = size.page - SEARCH_HEIGHT
	local fn page(name, list, scope)
		return phoenix({ reveal = ui.view == name and turned or nil }, {
			key = $"page:{name}",
			width = size.dock.width,
			height = size.page,
			fixed = true,
			children = {
				search_row(name, size),
				view({
					width = size.dock.width,
					height = height,
					children = { item_list(name, filtered(list), size, scope, height) },
				}),
			},
		})
	end
	-- Hidden until `place_at` shows it, also when Discord draws its screen anew.
	return phoenix({ opacity = 0, pointerEvents = ui.expanded and "auto" or "none", clip = true }, {
		key = "drawer",
		absolute = true,
		margin = { 0, HANDLE_HEIGHT, 0, 0 },
		width = size.dock.width,
		height = size.drawer - HANDLE_HEIGHT,
		children = {
			header(size, folder),
			-- Without this an empty part of a list dims everything while a finger is on it.
			phoenix({ pressFeedback = "none" }, {
				key = "pages",
				watch = true,
				action = "pages",
				label = t(ui.view == SERVERS and "SERVERS" or "DIRECT_MESSAGES"),
				width = size.dock.width,
				height = size.page,
				-- Discord's own swipe to the chat leaves a finger on a list that goes sideways alone.
				children = { {
					type = astral.InsertNodeType.Native,
					kind = "hscroll",
					key = "pager",
					props = { paging = true, scrollIndicator = false, bounces = true, alwaysBounce = true },
					scroll_action = "turned",
					width = size.dock.width,
					height = size.page,
					children = { view({
						row = true,
						align = astral.Align.Start,
						width = size.dock.width * 2,
						height = size.page,
						children = {
							page(SERVERS, folder?.children or items, folder?.id or SERVERS),
							page(DMS, messages, DMS),
						},
					}) },
				} },
			}),
		},
	})
end

local fn grip(size)
	return view({
		key = "grip",
		absolute = true,
		width = size.dock.width,
		height = GRIP_HEIGHT,
		align = astral.Align.Center,
		touch = true,
		action = "grip",
		label = t("COLLAPSE"),
		children = { view({ width = 38, height = 5, radius = 3, margin = { 0, 6, 0, 0 }, background = tokens.TEXT_MUTED }) },
	})
end

local fn preview()
	if not drag?.moved then
		return nil
	end
	local place = drag.place
	local face = item_face(drag.source, place, false)
	face.key = "preview"
	face.absolute = true
	face.radius = place.columns == 1 and 14 or 20
	face.background = tokens.BACKGROUND_SECONDARY_ALT
	return phoenix({ pointerEvents = "none", borderWidth = 1, borderColor = tokens.BORDER_SUBTLE }, face)
end

local fn exit_target(size)
	if not (drag?.moved and drag.source.folder and ui.folder) then
		return nil
	end
	return view({
		key = "exit",
		absolute = true,
		margin = { size.screen.width / 2 - 28, size.top + size.room - 80, 0, 0 },
		width = 56,
		height = 56,
		radius = 28,
		background = tokens.BACKGROUND_SECONDARY_ALT,
		justify = astral.Justify.Center,
		align = astral.Align.Center,
		label = t("MOVE_OUT"),
		children = { icon("ic_mana_undo", 32, drag.outside and tokens.TEXT_BRAND or tokens.TEXT_DEFAULT) },
	})
end

local fn tree()
	local size = sizes()
	if not size then
		return nil
	end
	local theme = astral.ui.theme(YOU_BAR)
	tokens, nodes.scheme = theme.tokens, theme.scheme
	local items, messages = server_nodes(), message_nodes()
	nodes.servers, nodes.messages, nodes.size = items, messages, size
	local folder = folder_of(items, ui.folder)
	local panel = phoenix({ borderWidth = 1, borderColor = tokens.BORDER_SUBTLE, clip = true }, {
		key = "panel",
		absolute = true,
		margin = { 0, size.room - size.rest, 0, 0 },
		width = size.dock.width,
		height = size.drawer,
		radius = { RADIUS, RADIUS, 0, 0 },
		background = tokens.BACKGROUND_BASE_LOWEST,
		children = { drawer_face(size, items, messages, folder), grip(size), dock_face(size, items, messages) },
	})
	return phoenix({ pointerEvents = "box-none" }, {
		key = "root",
		absolute = true,
		width = size.screen.width,
		height = size.top + size.room,
		children = {
			phoenix({ pointerEvents = "box-none", clip = true }, {
				absolute = true,
				margin = { size.left, size.top, 0, 0 },
				width = size.dock.width,
				height = size.room,
				radius = { 0, 0, RADIUS, RADIUS },
				children = { panel },
			}),
			preview(),
			exit_target(size),
		},
	})
end

-- The server list makes room for the channels, which end above the dock.
local fn widen()
	astral.ui.patch({ id = MESSAGES_ROW, path = "^^^^" }, { hidden = true })
	astral.ui.patch({ id = PANEL, path = "^^" }, { margin = 0, padding = { 0, nodes.size.top, 0, nodes.size.rest } })
	astral.ui.patch({ id = PANEL, path = "^" }, { radius = 0, padding = 0, border_width = 0 })
	astral.ui.patch(PANEL, { radius = 0 })
	-- A theme's gradient, which starts at the corner of the screen and not of the channels.
	astral.ui.patch({ id = PANEL, path = ">>" }, fn(node)
		local backdrop = node.node and astral.ui.node(node.node)
		return backdrop and #backdrop.children == 0 and { margin = { 0, -nodes.size.top, 0, 0 } } or nil
	end)
end

local pressed

local fn draw()
	is_due = false
	local drawn = tree()
	if not drawn then
		return
	end
	if region then
		region:update(drawn)
	else
		region = astral.ui.region(HOME, drawn, { on_press = |action, value| -> pressed(action, value) })
		position = nodes.size.distance
		widen()
	end
end

-- Has Discord draw the rows of every server, also those far down its list.
local fn draw_rows()
	local ids = {}
	for servers:all() as row do
		ids[#ids + 1] = row.id
	end
	table.sort(ids)
	local known = table.concat(ids, " ")
	if known != nodes.rows then
		nodes.rows = known
		astral.ui.order_rows(SERVER_ROW, ids)
	end
end

-- How it moves.
local fn move(key, values, spring, is_now)
	local node = region and region:node(key)
	return node != nil and astral.ui.animate(node, values, spring, is_now and values or nil)
end

local fn place_at(target, spring)
	local distance = nodes.size.distance
	local is_now = spring == nil or astral.ui.screen().reduced_motion == true
	position = target
	local is_moved = move("panel", { translate_y = target - distance }, spring or QUICK, is_now)
	local folded = clamp(target / distance, 0, 1)
	move("dock", { opacity = folded }, spring or QUICK, is_now)
	move("drawer", { opacity = 1 - folded }, spring or QUICK, is_now)
	return is_moved
end

local fn turn_page(is_animated)
	turned = { seq = turned.seq + 1, animated = is_animated and not astral.ui.screen().reduced_motion }
end

local fn carousel_length()
	return #nodes.servers * (nodes.size.dock.item + DOCK_GAP)
end

-- Icons past either end come back in at the other one, and fade while they do.
local fn place_carousel(spring)
	local dock = nodes.size.dock
	if not has_carousel(dock, nodes.servers) then
		for nodes.is_round and nodes.servers or {} as item do
			move($"dock:{item.id}", { translate_x = 0, opacity = 1 }, QUICK, true)
		end
		nodes.is_round, offset = false, 0
		return
	end
	nodes.is_round = true
	local step, length = dock.item + DOCK_GAP, carousel_length()
	for index, item in ipairs(nodes.servers) do
		local left = (offset + index * step) % length - step
		local is_seen = left > -step and left < dock.slots * step
		local opacity = is_seen and clamp(math.min((left + step) / step, (dock.slots * step - left) / step), 0, 1) or 0
		local target = { translate_x = is_seen and left or dock.width, opacity = opacity }
		move($"dock:{item.id}", target, spring or QUICK, spring == nil or not is_seen)
	end
end

changed = fn()
	if not is_due and not drag then
		is_due = true
		astral.time.after(0, fn()
			draw()
			draw_rows()
			if region and (settings.carousel or nodes.is_round) then
				astral.time.after(SETTLE_MS, || -> place_carousel())
			end
		end)
	end
end

-- The region is on screen a frame after it was drawn, and nothing moves before.
local fn settle(spring, attempt)
	if not place_at(ui.expanded and 0 or nodes.size.distance, spring) then
		local tries = attempt or 1
		if tries < MOST_TRIES then
			astral.time.after(SETTLE_MS * tries, || -> settle(spring, tries + 1))
		end
		return
	end
	place_carousel(spring)
end

-- Puts the lists where the person left them, also those Discord drew anew or that were still loading.
local fn place_lists()
	starts = {}
	placed += 1
end

local fn save()
	astral.storage.set("session", { view = ui.view, folder = ui.folder, offsets = kept_scrolls })
end

local fn scrolled(scope, place)
	local was_at_top = is_at_top(scope)
	scrolls[scope] = place.offset
	if ui.expanded and ui.query == "" and ui.filter == ALL then
		kept_scrolls[scope] = math.max(0, place.offset)
		if place.done then
			save()
		end
	end
	if was_at_top != is_at_top(scope) then
		draw()
	end
end

local fn set_open(is_open)
	if ui.expanded != is_open then
		haptic()
	end
	if is_open then
		-- Discord may have drawn its screen anew since the page was last shown.
		turn_page(false)
		place_lists()
	else
		ui.query, ui.renaming = "", false
		ui.search += 1
	end
	ui.expanded = is_open
	draw()
	place_at(is_open and 0 or nodes.size.distance, settings.softDockGestures and not is_open and BOUNCE or SUBTLE)
end

local fn show_view(name, is_swiped)
	if ui.view != name then
		ui.view, ui.query, ui.renaming = name, "", false
		ui.search += 1
	end
	if not is_swiped then
		turn_page(ui.expanded)
	end
	save()
	draw()
end

-- A list that goes sideways does not tell when it rests, so a page counts once it comes near its place.
local fn page_turned(place)
	local name = place.offset < place.viewport / 2 and SERVERS or DMS
	local left = math.abs(place.offset - (name == DMS and place.viewport or 0))
	local is_nearing = name != nearing.page or left < nearing.left
	nearing.page, nearing.left = name, left
	if ui.expanded and ui.view != name and is_nearing and left <= PAGE_SLOP then
		show_view(name, true)
	end
end

-- A folder comes in from below, and the servers come back from above.
local fn show_folder(id)
	ui.folder, ui.renaming = id, false
	save()
	place_lists()
	draw()
	local from = id and FOLDER_SHIFT or -FOLDER_SHIFT
	local node = region and region:node(list_key(SERVERS, id or SERVERS))
	if node and not astral.ui.screen().reduced_motion then
		astral.ui.animate(node, { translate_y = 0, opacity = 1 }, SUBTLE, { translate_y = from, opacity = 0 })
	end
end

-- Discord's own server list stays where it is, out of sight, and opens servers and their menus.
local fn rail_rows()
	local row = nodes.messages_row and astral.ui.node(nodes.messages_row)
	local list = row?.parent and astral.ui.node(row.parent)
	local rows = {}
	for place, id in ipairs(list?.children or {}) do
		local node = astral.ui.node(id)
		if node?.identifier then
			rows[node.identifier] = place - 1
		end
	end
	return list, rows
end

local fn send_row(event, identifier)
	local list, rows = rail_rows()
	local index = rows[identifier]
	if not index then
		return false
	end
	return astral.ui.send_event(list.id, event, { index = index, epoch = 0 })
end

local fn failed(key)
	haptic()
	astral.toasts.error(t(key))
end

-- Where the person was last in a server, or its first text channel.
local fn channel_in(server_id)
	local known = kept("channels")[server_id]
	if known and astral.discord.stored("channels", $"{server_id}:{known}") then
		return known
	end
	local first
	for astral.discord.stored_scan("channels", server_id, 200) as row do
		local channel = row.value
		if channel.type == 0 and (channel.flags or 0) & HIDDEN_CHANNEL == 0 and (not first or channel.position < first.position) then
			first = channel
		end
	end
	return first?.id
end

-- Folders come after the divider and have no id. They are in the order the drawer has them in.
local fn folder_place(server_id)
	local wanted, count = nil, 0
	for nodes.servers as item do
		if item.kind == FOLDER then
			count += 1
			for item.children as child do
				wanted = child.id == server_id and count or wanted
			end
		end
	end
	local list = rail_rows()
	local is_past, seen = false, 0
	for place, id in ipairs(wanted and list?.children or {}) do
		local node = astral.ui.node(id)
		if node?.type == astral.PatchNodeType.View then
			is_past = true
		elseif is_past and node and not node.identifier then
			seen += 1
			if seen == wanted then
				return list, place - 1
			end
		end
	end
	return nil
end

-- A server in a closed folder has no row, so the folder opens for it, out of sight, and closes again.
local fn in_open_folder(id, act)
	local list, place = folder_place(id)
	if not list or not astral.ui.send_event(list.id, "rowPress", { index = place, epoch = 0 }) then
		return false
	end
	local row = astral.ui.wait_for(SERVER_ROW .. id, { within = 1000 })
	local is_done = row != nil and act()
	astral.ui.send_event(list.id, "rowPress", { index = place, epoch = 0 })
	return is_done
end

local fn open_server(id)
	selected = { server = id }
	if send_row("rowPress", SERVER_ROW .. id) then
		return set_open(false)
	end
	set_open(false)
	astral.async(fn()
		if in_open_folder(id, || -> send_row("rowPress", SERVER_ROW .. id)) then
			return
		end
		local channel = channel_in(id)
		if not channel or not astral.ui.open_channel(channel) then
			failed("OPEN_FAILED")
		end
	end)
end

local fn open_message(id)
	if not astral.ui.open_channel(id) then
		return failed("OPEN_FAILED")
	end
	selected = { channel = id }
	set_open(false)
end

local fn open_item(kind, id)
	if kind == GUILD then
		return open_server(id)
	end
	if kind == DM then
		return open_message(id)
	end
	ui.view = SERVERS
	turn_page(ui.expanded)
	show_folder(id)
	if not ui.expanded then
		set_open(true)
	end
end

-- The menu of a held item, over everything else blurred and dimmed. Its rows are what Discord's own list offers.
local focus
local MENUS = {
	[GUILD] = {
		{ name = "mark-as-read", icon = "ic_mana_envelope", key = "MARK_READ" },
		{ name = "notifications", icon = "ic_mana_bell", key = "NOTIFICATIONS" },
		{ name = "more-options", icon = "ic_mana_settings", key = "MORE_OPTIONS" },
	},
	[FOLDER] = {
		{ name = "mark-as-read", icon = "ic_mana_envelope", key = "MARK_READ" },
		{ name = "folder-settings", icon = "ic_mana_settings", key = "FOLDER_SETTINGS" },
	},
}

local fn held_in_dock(index, item)
	local size = nodes.size
	local dock = size.dock
	local step = dock.item + DOCK_GAP
	local left = (index - 1) * step
	if has_carousel(dock, nodes.servers) then
		left = (offset + index * step) % carousel_length() - step
	end
	local face = artwork(item, dock.item)
	local mark = badge(item, dock.item, true)
	return {
		left = size.left + DOCK_PADDING / 2 + left,
		top = size.top + size.room - size.rest + HANDLE_HEIGHT,
		height = dock.item,
		face = { width = dock.item, height = dock.item, children = { face, mark } },
	}
end

local fn held_in_drawer(index, item)
	local size, place = nodes.size, placing(nodes.size, layout_of(ui.view))
	local left, top = place_of(index, place)
	local lists_top = size.top + size.room - size.drawer + HANDLE_HEIGHT + HEADER_HEIGHT + SEARCH_HEIGHT
	return {
		left = size.left + left,
		top = lists_top + top - math.max(0, scrolls[ui.folder or ui.view] or 0),
		height = place.height,
		face = item_face(item, place, false),
	}
end

local fn held_place(id)
	local folder = ui.expanded and folder_of(nodes.servers, ui.folder)
	local items = ui.expanded and filtered(folder?.children or nodes.servers) or nodes.servers
	for index, item in ipairs(items) do
		if item.id == id then
			return item, (ui.expanded and held_in_drawer or held_in_dock)(index, item)
		end
	end
	return nil
end

local fn menu_row(item, row, is_last)
	return phoenix({ borderWidth = is_last and 0 or 1, borderSides = { 0, 0, 1, 0 }, borderColor = MENU_BORDER }, {
		row = true,
		align = astral.Align.Center,
		width = MENU_WIDTH,
		height = MENU_ROW,
		padding = { 12, 0, 12, 0 },
		action = astral.names.make("act", row.name, item.id),
		label = t(row.key),
		children = {
			icon(row.icon, 18, tokens.TEXT_DEFAULT),
			view({ width = 8, height = 1, fixed = true }),
			words(t(row.key), 16, tokens.TEXT_DEFAULT, { weight = 500 }),
		},
	})
end

local fn focus_tree(item, held)
	local screen, rows = nodes.size.screen, MENUS[item.kind]
	local height = MENU_TITLE + MENU_RULE + MENU_ROW * #rows
	local below = held.top + held.height + MENU_GAP
	local is_below = below + height <= screen.height - screen.insets.bottom - MENU_EDGE
	local face = held.face
	face.absolute = true
	face.margin = { held.left, held.top, 0, 0 }
	local children = {
		words(item.name or t("FOLDER"), 16, tokens.TEXT_DEFAULT, { weight = 600, height = MENU_TITLE, padding = { 12, 12, 12, 12 } }),
		view({ width = MENU_WIDTH, height = MENU_RULE, background = MENU_BORDER }),
	}
	for index, row in ipairs(rows) do
		with(children, menu_row(item, row, index == #rows))
	end
	return phoenix({ opacity = 0 }, {
		key = "focus",
		absolute = true,
		width = screen.width,
		height = screen.height,
		children = {
			phoenix({ blur = { style = "ultraThin", theme = "default", amount = BLUR_AMOUNT, tint = DIM } }, {
				absolute = true,
				width = screen.width,
				height = screen.height,
				action = "unfocus",
				label = t("CLOSE_MENU"),
			}),
			phoenix({ pointerEvents = "none" }, face),
			phoenix({ borderWidth = 1, borderColor = MENU_BORDER, clip = true }, {
				key = "menu",
				absolute = true,
				margin = {
					clamp(held.left, MENU_EDGE, screen.width - MENU_EDGE - MENU_WIDTH),
					is_below and below or held.top - MENU_GAP - height,
					0,
					0,
				},
				width = MENU_WIDTH,
				radius = 16,
				background = tokens.BACKGROUND_SURFACE_HIGHEST,
				children = children,
			}),
		},
	})
end

local fn unfocus(is_now)
	local closing = focus
	if not closing then
		return
	end
	focus = nil
	local node = closing.region:node("focus")
	if is_now or not node then
		return closing.region:remove()
	end
	astral.ui.animate(node, { opacity = 0 }, QUICK)
	astral.time.after(FADE_MS, || -> closing.region:remove())
end

local fn show_focus(shown, attempt)
	if focus != shown then
		return
	end
	local node = shown.region:node("focus")
	if node and astral.ui.animate(node, { opacity = 1 }, QUICK, { opacity = 0 }) then
		return
	end
	if attempt < MOST_TRIES then
		astral.time.after(SETTLE_MS, || -> show_focus(shown, attempt + 1))
	else
		unfocus(true)
	end
end

local fn open_menu(kind, id)
	local item, held = held_place(id)
	if not item or not MENUS[kind] then
		return
	end
	unfocus(true)
	haptic()
	focus = { region = astral.ui.region(SCREEN, focus_tree(item, held), { on_press = |action, value| -> pressed(action, value) }) }
	show_focus(focus, 1)
end

local fn act(name, id)
	unfocus()
	local payload = { name = name }
	local folder = folder_of(nodes.servers, id)
	if folder then
		local list, place = folder_place(folder.children[1].id)
		if not list or not astral.ui.send_event(list.children[place + 1], "accessibilityAction", payload) then
			failed("OPEN_FAILED")
		end
		return
	end
	local send = || -> astral.ui.send_event(SERVER_ROW .. id, "accessibilityAction", payload)
	if not send() then
		astral.async(fn()
			if not in_open_folder(id, send) then
				failed("OPEN_FAILED")
			end
		end)
	end
end

local fn create()
	if ui.view == SERVERS then
		if not send_row("rowPress", ADD_SERVER_ROW) then
			return failed("OPEN_FAILED")
		end
		return set_open(false)
	end
	set_open(false)
	send_row("rowPress", MESSAGES_ROW)
	astral.async(fn()
		if not astral.ui.wait_for(|| -> astral.ui.press(NEW_MESSAGE)) then
			failed("OPEN_FAILED")
		end
	end)
end

-- Folders, which Discord keeps with the account.
local fn plain(value)
	return type(value) == "table" and value.value or value
end

local fn read_folders(synced)
	local found = {}
	for synced?.folders or {} as entry do
		found[#found + 1] = {
			id = plain(entry.id),
			name = plain(entry.name),
			color = plain(entry.color),
			guild_ids = table.clone(entry.guild_ids or {}),
		}
	end
	return found
end

local fn load_folders()
	astral.discord.synced_settings("preferences", fn(synced)
		if synced then
			folders = read_folders(synced.guild_folders)
			keep("folders", folders)
			changed()
		end
	end)
end

local fn change_folders(change)
	local is_found = false
	local before = folders
	folders = table.clone(folders, 4)
	is_found = change(folders)
	if not is_found then
		folders = before
		return failed("MOVE_FAILED")
	end
	draw()
	astral.discord.change_synced_settings("preferences", fn(synced)
		local entries = synced.guild_folders?.folders
		return entries != nil and change(entries)
	end, fn(_, problem)
		if problem then
			folders = before
			failed("MOVE_FAILED")
			load_folders()
		end
	end)
end

local fn is_entry(entry, id)
	local folder = plain(entry.id)
	if folder then
		return tostring(folder) == id
	end
	return entry.guild_ids[1] == id
end

local fn entry_of(entries, id)
	for index, entry in ipairs(entries) do
		if is_entry(entry, id) then
			return index, entry
		end
	end
	return nil
end

local fn holder_of(entries, id)
	for index, entry in ipairs(entries) do
		if plain(entry.id) and index_of(entry.guild_ids, id) then
			return index, entry
		end
	end
	return nil
end

local fn take_out(entries, id)
	local index, folder = holder_of(entries, id)
	if folder then
		table.remove(folder.guild_ids, index_of(folder.guild_ids, id))
		if #folder.guild_ids == 0 then
			table.remove(entries, index)
		end
		return true
	end
	index = entry_of(entries, id)
	if index then
		table.remove(entries, index)
	end
	return index != nil
end

-- A server Discord has no place for yet is in none of the entries, so it gets one first.
local fn ensure(entries, id)
	if servers:get(id) and not entry_of(entries, id) and not holder_of(entries, id) then
		table.insert(entries, 1, { guild_ids = { id } })
	end
end

local fn move_entry(entries, source, target)
	ensure(entries, target)
	ensure(entries, source)
	local _, folder = holder_of(entries, source)
	if folder then
		local from, to = index_of(folder.guild_ids, source), index_of(folder.guild_ids, target)
		if not to then
			return false
		end
		table.insert(folder.guild_ids, to, table.remove(folder.guild_ids, from))
		return true
	end
	local from, to = entry_of(entries, source), entry_of(entries, target)
	if not from or not to then
		return false
	end
	table.insert(entries, to, (table.remove(entries, from)))
	return true
end

local fn merge_entry(entries, source, target, new_id)
	ensure(entries, target)
	ensure(entries, source)
	local _, goal = entry_of(entries, target)
	if not goal or not take_out(entries, source) then
		return false
	end
	goal.id = goal.id or new_id
	goal.guild_ids[#goal.guild_ids + 1] = source
	return true
end

local fn exit_entry(entries, source)
	local index, folder = holder_of(entries, source)
	if not folder then
		return false
	end
	local place = #folder.guild_ids > 1 and index + 1 or index
	take_out(entries, source)
	table.insert(entries, place, { guild_ids = { source } })
	return true
end

local fn rename(name)
	local id = ui.folder
	ui.renaming = false
	change_folders(fn(entries)
		local _, entry = entry_of(entries, id)
		if entry then
			entry.name = trimmed(name)
		end
		return entry != nil
	end)
end

-- Holding an item and moving it. Its middle makes a folder, its edges and the gaps make room.
local fn shift_neighbours()
	local from, target, place = drag.from, drag.target, drag.place
	for index, item in ipairs(drag.items) do
		local slot = index
		if index != from then
			if from < target and index > from and index <= target then
				slot -= 1
			elseif target < from and index >= target and index < from then
				slot += 1
			end
		end
		local was_left, was_top = place_of(index, place)
		local left, top = place_of(slot, place)
		local is_goal = drag.is_ready and drag.merge == index
		move($"{drag.scope}:{item.id}", {
			translate_x = left - was_left,
			translate_y = top - was_top,
			scale = is_goal and 1.12 or 1,
			opacity = index == from and drag.moved and 0.08 or 1,
		}, QUICK)
	end
	move("preview", { scale = drag.is_ready and 0.8 or 1.05 }, QUICK)
end

local fn follow_finger()
	local size, place = nodes.size, drag.place
	local is_list = place.columns == 1
	move("preview", {
		translate_x = is_list and size.left + LIST_PADDING or drag.x - place.width / 2,
		translate_y = drag.y - (is_list and 41 or 48),
	}, QUICK, true)
	local is_outside = drag.source.folder != nil
		and math.abs(drag.x - size.screen.width / 2) <= 36
		and math.abs(drag.y - (size.top + size.room - 52)) <= 36
	if is_outside != (drag.outside or false) then
		drag.outside = is_outside
		draw()
	end
end

local fn after_dwell(name, wanted, delay, finish)
	if drag[name] == wanted then
		return
	end
	drag[name] = wanted
	if drag[name .. "_timer"] then
		astral.time.cancel(drag[name .. "_timer"])
		drag[name .. "_timer"] = nil
	end
	if wanted then
		local held = drag
		drag[name .. "_timer"] = astral.time.after(delay, fn()
			if drag == held then
				finish()
				shift_neighbours()
			end
		end)
	end
end

local fn seen_in(slot)
	local from, target = drag.from, drag.target
	if slot == target then
		return nil
	end
	if from < target and slot >= from and slot < target then
		return slot + 1
	end
	return target < from and slot > target and slot <= from and slot - 1 or slot
end

local fn can_merge(item)
	local source = drag.source
	if source.kind != GUILD or item.kind == DM then
		return false
	end
	if item.kind == FOLDER then
		return source.folder != item.id
	end
	return not source.folder or source.folder != item.folder
end

local fn hover()
	local place, from = drag.place, drag.from
	local is_grid = place.columns > 1
	local column = (from - 1) % place.columns + (is_grid and drag.across / place.across or 0)
	local row = (from - 1) // place.columns + drag.down / place.down
	local slot = clamp(math.floor(row + 0.5) * place.columns + clamp(math.floor(column + 0.5), 0, place.columns - 1), 0, #drag.items - 1)
	local beside = (column - slot % place.columns) * place.across
	local below = (row - slot // place.columns) * place.down
	local is_centred = math.abs(below) < (is_grid and 22 or 20) and (not is_grid or math.abs(beside) < 22)
	local index = not drag.outside and seen_in(slot + 1) or nil
	local merge = index and is_centred and can_merge(drag.items[index]) and index or nil
	if merge != drag.merge then
		drag.is_ready = false
		after_dwell("merge", merge, MERGE_DWELL_MS, fn()
			drag.is_ready = true
		end)
		shift_neighbours()
	end
	local target = drag.target
	if drag.outside then
		target = from
	elseif index and not merge then
		local is_before = (is_grid and beside or below) < 0
		target = is_before and (index > from and index - 1 or index) or (index > from and index or index + 1)
		target = clamp(target, 1, #drag.items)
	end
	after_dwell("pending", target != drag.target and target or nil, MOVE_DWELL_MS, fn()
		drag.target, drag.pending = drag.pending, nil
	end)
end

local fn rest_neighbours(held)
	for held.items as item do
		move($"{held.scope}:{item.id}", { translate_x = 0, translate_y = 0, scale = 1, opacity = 1 }, QUICK, true)
	end
end

local fn drop()
	local held = drag
	local target = held.pending or held.target
	drag = nil
	for { "merge_timer", "pending_timer" } as timer do
		if held[timer] then
			astral.time.cancel(held[timer])
		end
	end
	rest_neighbours(held)
	local source, goal = held.source, held.items[held.is_ready and held.merge or target]
	if source.kind == DM then
		if target != held.from then
			local order = {}
			for nodes.messages as item do
				order[#order + 1] = item.id
			end
			local to = index_of(order, goal.id)
			table.remove(order, index_of(order, source.id))
			table.insert(order, to, source.id)
			keep("dmOrder", order)
		end
		return draw()
	end
	if held.outside then
		return change_folders(|entries| -> exit_entry(entries, source.id))
	end
	if held.is_ready and held.merge then
		local new_id = math.random(1, 0x7FFFFFFF)
		return change_folders(|entries| -> merge_entry(entries, source.id, goal.id, new_id))
	end
	if target != held.from then
		return change_folders(|entries| -> move_entry(entries, source.id, goal.id))
	end
	draw()
end

local fn dragged(scope, id, finger)
	if not drag then
		if finger.done then
			return
		end
		local folder = folder_of(nodes.servers, ui.folder)
		local items = filtered(scope == DMS and nodes.messages or folder?.children or nodes.servers)
		for index, item in ipairs(items) do
			if item.id == id then
				drag = { scope = scope, items = items, from = index, target = index, source = item, place = placing(nodes.size, layout_of(ui.view)) }
			end
		end
		return
	end
	if finger.x then
		drag.x, drag.y, drag.across, drag.down = finger.x, finger.y, finger.across, finger.offset
		if not drag.moved and math.sqrt(finger.across ^ 2 + finger.offset ^ 2) > SLOP then
			drag.moved = true
			unfocus()
			draw()
			shift_neighbours()
		end
	end
	if not drag.moved then
		if finger.done then
			drag = nil
		end
		return
	end
	if finger.done then
		return drop()
	end
	follow_finger()
	hover()
end

-- Unread servers, counted from what Discord knows of their channels.
local TEXT_TYPES = { [0] = true, [2] = true, [5] = true, [10] = true, [11] = true, [12] = true, [13] = true }

local fn each_channel(server_id, visit)
	local after
	repeat
		local rows = astral.discord.stored_scan("channels", server_id, 200, after)
		for rows as row do
			local channel = row.value
			if TEXT_TYPES[channel.type] and (channel.flags or 0) & HIDDEN_CHANNEL == 0 then
				visit(channel)
			end
		end
		local last = rows[#rows]?.key
		local is_done = #rows < 200 or last == after
		after = last
	until is_done
end

local fn count(server_id)
	local found = { mentions = 0, unread = false }
	each_channel(server_id, fn(channel)
		local state = astral.discord.read_state(channel.id)
		if state then
			found.mentions += state.mention_count
			found.unread = found.unread or (state.unread and not astral.discord.muted(channel.id))
		end
	end)
	local known = counts[server_id]
	counts[server_id] = found
	return not known or known.mentions != found.mentions or known.unread != found.unread
end

local waiting = {}
local is_counting = false

local fn count_waiting()
	if is_counting then
		return
	end
	is_counting = true
	astral.async(fn()
		astral.sleep(300)
		local is_changed = false
		while next(waiting) do
			local id = next(waiting)
			waiting[id] = nil
			is_changed = count(id) or is_changed
			astral.task.yield()
		end
		is_counting = false
		if is_changed then
			changed()
		end
	end)
end

local fn recount(channel_id)
	local id = astral.discord.channel_guild(channel_id)
	if id then
		waiting[id] = true
		count_waiting()
	elseif channels:get(channel_id) then
		changed()
	end
end

local fn recount_all()
	for servers:all() as row do
		waiting[row.id] = true
	end
	count_waiting()
end

local fn mark_all_read()
	astral.async(fn()
		local states = {}
		local fn note(channel_id)
			local state = astral.discord.read_state(channel_id)
			if state?.last_message_id and (state.unread or state.mention_count > 0) then
				states[#states + 1] = { channel_id = channel_id, message_id = state.last_message_id, read_state_type = 0 }
			end
		end
		for channels:all() as row do
			note(row.id)
		end
		for servers:all() as row do
			each_channel(row.id, |channel| -> note(channel.id))
			astral.task.yield()
		end
		for first = 1, #states, 100 do
			local batch = table.move(states, first, math.min(first + 99, #states), 1, {})
			local response = astral.await(astral.discord.request, { method = "POST", path = "/read-states/ack-bulk", body = { read_states = batch } })
			if not response.ok then
				return failed("MARK_FAILED")
			end
			for batch as state do
				astral.gateway.dispatch(astral.DispatchType.MessageAck, {
					channel_id = state.channel_id,
					message_id = state.message_id,
					version = astral.time.now_ms() // 1000,
					mention_count = 0,
					flags = 0,
				})
			end
		end
		recount_all()
	end)
end

-- Fingers on the dock, and on the handle of the open drawer.
local touch

local fn dock_item(x)
	local dock = nodes.size.dock
	local step = dock.item + DOCK_GAP
	local slot = (x - DOCK_PADDING / 2 + DOCK_GAP / 2) // step
	if slot < 0 then
		return nil
	end
	if slot >= dock.slots then
		return slot == dock.slots and "messages" or "expand"
	end
	if not has_carousel(dock, nodes.servers) then
		return nodes.servers[slot + 1]
	end
	return nodes.servers[(slot - math.floor(offset / step + 0.5)) % #nodes.servers + 1]
end

local fn tap_dock(x, y)
	if y < HANDLE_HEIGHT - 4 then
		return set_open(true)
	end
	local item = dock_item(x)
	if item == "expand" then
		set_open(true)
	elseif item == "messages" then
		ui.filter = ALL
		show_view(DMS)
		set_open(true)
	elseif item then
		open_item(item.kind, item.id)
	end
end

local fn hold_dock()
	local held = touch
	return astral.time.after(HOLD_MS, fn()
		if touch == held and not held.mode then
			local item = dock_item(held.x)
			if type(item) == "table" then
				held.mode = "menu"
				open_menu(item.kind, item.id)
			end
		end
	end)
end

local fn choose_mode(across, down)
	if math.abs(across) > math.abs(down) then
		return touch.is_dock and has_carousel(nodes.size.dock, nodes.servers) and "carousel" or "none"
	end
	if touch.is_dock and down > 0 then
		return settings.pullToMarkRead and "pull" or "none"
	end
	return "lift"
end

local fn is_soft()
	return settings.softDockGestures and touch.is_dock
end

local fn touch_of(finger, is_dock)
	return {
		is_dock = is_dock,
		x = finger.x,
		y = finger.y,
		last_x = finger.x,
		last_y = finger.y,
		time = finger.time,
		speed = { 0, 0 },
		position = position,
		offset = offset,
	}
end

local fn finger_moved(finger)
	local across, down = finger.x - touch.x, finger.y - touch.y
	local distance = nodes.size.distance
	if not touch.mode then
		if math.max(math.abs(across), math.abs(down)) < SLOP then
			return
		end
		touch.mode = choose_mode(across, down)
		touch.from_x, touch.from_y = finger.x, finger.y
	end
	across, down = finger.x - touch.from_x, finger.y - touch.from_y
	if finger.time > touch.time then
		local share = 1000 / (finger.time - touch.time)
		touch.speed = { (finger.x - touch.last_x) * share, (finger.y - touch.last_y) * share }
		touch.time, touch.last_x, touch.last_y = finger.time, finger.x, finger.y
	end
	if touch.mode == "lift" then
		local target = clamp(touch.position + down, 0, distance)
		if is_soft() then
			local progress = math.min(1, math.max(0, -down) / (distance * 0.25))
			target = distance - distance * 0.125 * (1 - (1 - progress) ^ 2)
		end
		place_at(target)
	elseif touch.mode == "pull" then
		place_at(distance + math.min(math.max(1, nodes.size.rest - 8), math.max(0, down) * 0.75))
	elseif touch.mode == "carousel" then
		offset = touch.offset + across
		place_carousel()
	end
end

local fn finger_lifted(finger)
	local held, distance = touch, nodes.size.distance
	local speed = finger.time - held.time < 80 and held.speed or { 0, 0 }
	if held.mode == "lift" then
		local is_open = position < distance / 2
		if is_soft() then
			is_open = held.from_y - finger.y > distance * 0.25
		elseif math.abs(speed[2]) > FLING then
			is_open = speed[2] < 0
		end
		set_open(is_open)
	elseif held.mode == "pull" then
		local is_flat = position >= distance + math.max(1, nodes.size.rest - 8)
		place_at(distance, SUBTLE)
		if is_flat then
			haptic()
			mark_all_read()
		end
	elseif held.mode == "carousel" then
		local step = nodes.size.dock.item + DOCK_GAP
		offset = math.floor((offset + speed[1] / 4) / step + 0.5) * step
		place_carousel(SUBTLE)
	elseif not held.mode then
		if held.is_dock then
			tap_dock(held.x, held.y)
		else
			set_open(false)
		end
	end
end

-- A finger going down from the top of a list closes the drawer. Others turn the page, scroll or hold an item.
local swipe
local swiped_at = 0

local fn swipe_mode(across, down)
	local scope = ui.view == DMS and DMS or ui.folder or SERVERS
	return not drag and down > math.abs(across) and is_at_top(scope) and "pull" or "none"
end

local fn set_pulling(is_pulling)
	ui.pulling = is_pulling
	draw()
end

local fn swiped(touches)
	for touches as finger do
		if finger.finger != 1 then
			continue
		end
		if finger.phase == "down" then
			swipe = { x = finger.x, y = finger.y, touch = touch_of(finger, false) }
		elseif swipe and finger.phase == "move" then
			local across, down = finger.x - swipe.x, finger.y - swipe.y
			if not swipe.mode and math.max(math.abs(across), math.abs(down)) >= SLOP then
				swipe.mode = swipe_mode(across, down)
				if swipe.mode == "pull" then
					touch = swipe.touch
					set_pulling(true)
				end
			end
			if swipe.mode == "pull" then
				finger_moved(finger)
			end
		elseif swipe then
			if swipe.mode == "pull" then
				ui.pulling = false
				finger_lifted(finger)
				touch = nil
			end
			if swipe.mode then
				swiped_at = astral.time.now_ms()
			end
			swipe = nil
		end
	end
end

local fn touched(is_dock, touches)
	for touches as finger do
		if finger.finger == 1 then
			if finger.phase == "down" then
				touch = touch_of(finger, is_dock)
				touch.hold = is_dock and hold_dock() or nil
			elseif touch then
				if finger.phase == "move" then
					finger_moved(finger)
				else
					finger_lifted(finger)
					if touch?.hold then
						astral.time.cancel(touch.hold)
					end
					touch = nil
				end
			end
		end
	end
end

local ACTIONS = {
	dock = fn(touches)
		if type(touches) == "table" then
			touched(true, touches)
		else
			set_open(true)
		end
	end,
	grip = fn(touches)
		if type(touches) == "table" then
			touched(false, touches)
		else
			set_open(false)
		end
	end,
	pages = fn(touches)
		if type(touches) == "table" then
			swiped(touches)
		end
	end,
	messages = fn()
		ui.filter = ALL
		show_view(DMS)
		set_open(true)
	end,
	expand = || -> set_open(true),
	back = || -> show_folder(nil),
	create = create,
	unfocus = || -> unfocus(),
	renaming = fn()
		ui.renaming = true
		draw()
	end,
	rename = rename,
	layout = fn()
		local other = layout_of(ui.view) == GRID and LIST or GRID
		if ui.view == DMS then
			astral.storage.set("dmLayout", other)
		else
			astral.storage.set("dmLayout", layout_of(DMS))
			astral.storage.set("layout", other)
		end
		place_lists()
		draw()
	end,
	search = fn(text)
		ui.query = text
		draw()
	end,
	searched = || -> nil,
	turned = page_turned,
}

local NAMED = {
	open = open_item,
	menu = open_menu,
	view = show_view,
	filter = fn(filter)
		ui.filter = filter
		draw()
	end,
	drag = dragged,
	scrolled = scrolled,
	act = act,
}

pressed = fn(action, value)
	local plain_action = ACTIONS[action]
	if plain_action then
		return plain_action(value)
	end
	for name, run in NAMED do
		local first, second = astral.names.read(action, name)
		if first != nil then
			-- The finger that moved across the lists lifts from an item, which is no tap.
			if name == "open" and (swipe?.mode != nil or astral.time.now_ms() - swiped_at < AFTER_SWIPE_MS) then
				return
			end
			if name == "drag" then
				return run(first, second, value)
			end
			return run(first, second or value)
		end
	end
end

local fn load_people()
	astral.discord.request({ path = "/users/@me/channels" }, fn(response)
		if not response.ok then
			return
		end
		for response.json as channel do
			people[channel.id] = {}
			for index, user in ipairs(channel.recipients or {}) do
				people[channel.id][index] = user.id
			end
		end
		changed()
	end)
end

folders = kept("folders")
draw()

astral.ui.patch(MESSAGES_ROW, fn(node)
	nodes.messages_row = node.node
	return nil
end)
astral.ui.patch(YOU_BAR, fn()
	if astral.ui.theme(YOU_BAR).scheme != nodes.scheme then
		changed()
	end
	return nil
end)
astral.ui.patch(HOME, fn(node)
	if node.node != nodes.home then
		nodes.home = node.node
		astral.time.after(0, fn()
			if not region then
				draw()
			end
			if region then
				settle()
			end
		end)
	end
	return nil
end)

astral.events.on(astral.Event.Gateway, fn(event)
	recount(event.data.channel_id)
end, { astral.DispatchType.MessageCreate, astral.DispatchType.MessageAck })
astral.events.on(astral.Event.Gateway, load_folders, { astral.DispatchType.UserSettingsProtoUpdate })
astral.events.on(astral.Event.AppearanceChange, changed)
astral.events.on(astral.Event.MessagesVisible, fn(event)
	local id = event.channel_id
	if id == selected.channel then
		return
	end
	local server_id = astral.discord.channel_guild(id)
	selected = { channel = id, server = server_id }
	if server_id then
		local visited = kept("channels")
		visited[server_id] = id
		keep("channels", visited)
	end
	changed()
end)
astral.events.on(astral.Event.ScreenChange, fn()
	draw()
	if region then
		settle()
	end
end)
for { "animateAvatars", "preferFriendNicknames", "carousel" } as key do
	astral.settings.on_change(key, fn()
		draw()
		if region then
			settle()
		end
	end)
end

-- Without `discord.api` there are no folders, and the names of DMs only once Discord tells them.
local fn load()
	pcall(load_folders)
	pcall(load_people)
	astral.time.after(1000, recount_all)
end

astral.events.on(astral.Event.Gateway, load, { astral.DispatchType.Ready })
load()
