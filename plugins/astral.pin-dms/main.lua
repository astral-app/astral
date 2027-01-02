local t = astral.i18n.t
local build = astral.ui.build
local values = astral.settings.values

local ROW = "dm.row:"
local DIRECT_MESSAGES = "direct"
-- Without pins, a key no DM has keeps the first row drawn, and with it the header above it.
local ALL_ROWS = { "none" }
local HEADER_HEIGHT = 40
local ROW_HEIGHT = 53
local ROW_MARGIN = { 8, 4, 8, 1 }
local ROW_LAYERS = { "^>", "^>+", "^>++", "^>+++" }
local HEADER_PADDING = { 16, 0, 22, 0 }
local HEADER_TEXT_SIZE = 13
local HEADER_WEIGHT = 600
local ARROW_SIZE = 16
local DRAGGED_BACKGROUND = 0x33808080
-- How much of a neighbour the finger crosses before they swap, and the most rows of it that count.
local CROSSED = 0.6
local COUNTED_ROWS = 2
local SETTLE_MS = 300
local SHEET_CLOSES_WITHIN_MS = 400
local OPAQUE = 0xFF000000
local DEFAULT_COLOR = "#99aab5"
local SWATCH_SIZE = 26
local SWATCHES_PER_ROW = 10
local SWATCHES = {
	"#1abc9c", "#2ecc71", "#3498db", "#9b59b6", "#e91e63", "#f1c40f", "#e67e22", "#e74c3c", "#95a5a6", "#607d8b",
	"#11806a", "#1f8b4c", "#206694", "#71368a", "#ad1457", "#c27c0e", "#a84300", "#992d22", "#979c9f", "#546e7a",
}

-- Where each DM is drawn: { above = sections headed over it, below = sections headed under it, hidden }.
local places = {}
local headers = {}
local is_due = false
local close_sheet
local dragged

local fn index_of(items, wanted)
	for index, item in ipairs(items) do
		if item == wanted then
			return index
		end
	end
	return nil
end

local fn mapped(items, change)
	local results = {}
	for index, item in ipairs(items) do
		results[index] = change(item)
	end
	return results
end

local fn matching(items, matches)
	local results = {}
	for items as item do
		if matches(item) then
			results[#results + 1] = item
		end
	end
	return results
end

-- Discord draws the DMs it remembers before it signs in, so the last account's categories go with them.
local fn account()
	return astral.discord.me() or astral.storage.get("account", "")
end

local fn categories()
	return astral.storage.get($"categories:{account()}", {})
end

local fn is_collapsed()
	return astral.storage.get($"collapsed:{account()}", false)
end

local fn find(list, id)
	for index, category in ipairs(list) do
		if category.id == id then
			return category, index
		end
	end
	return nil
end

local fn category_of(list, channel)
	for list as category do
		local index = index_of(category.channels, channel)
		if index then
			return category, index
		end
	end
	return nil
end

local fn sorted(category, positions)
	local channels = table.move(category.channels, 1, #category.channels, 1, {})
	if values.order == "recent" then
		table.sort(channels, |a, b| -> (positions[a] or math.huge) < (positions[b] or math.huge))
	end
	return channels
end

local fn positions_of(keys)
	local positions = {}
	for index, key in ipairs(keys) do
		positions[key] = index
	end
	return positions
end

local fn sections_of(keys)
	local positions, pinned, sections = positions_of(keys), {}, {}
	for categories() as category do
		local channels = sorted(category, positions)
		for channels as channel do
			pinned[#pinned + 1] = channel
		end
		sections[#sections + 1] = {
			id = category.id,
			name = category.name,
			color = category.color,
			collapsed = category.collapsed,
			rows = matching(channels, |channel| -> positions[channel] != nil),
		}
	end
	sections[#sections + 1] = {
		id = DIRECT_MESSAGES,
		name = t("DIRECT_MESSAGES"),
		collapsed = is_collapsed(),
		rows = matching(keys, |key| -> index_of(pinned, key) == nil),
	}
	return sections, pinned
end

-- A category has no row of its own in Discord's list, so its header is drawn in the first row that follows it.
local fn place(sections)
	local placed, waiting, last = {}, {}, nil
	for sections as section do
		waiting[#waiting + 1] = section.id
		for section.rows as channel do
			placed[channel] = { above = waiting, below = {}, hidden = section.collapsed }
			waiting = {}
			last = channel
		end
	end
	if last then
		placed[last].below = waiting
	end
	return placed
end

local fn arrange()
	is_due = false
	local keys = astral.ui.row_keys(ROW)
	if #keys == 0 then
		places = {}
		return
	end
	local sections, pinned = sections_of(keys)
	headers = {}
	for sections as section do
		headers[section.id] = section
	end
	places = place(sections)
	astral.ui.order_rows(ROW, #pinned > 0 and pinned or ALL_ROWS)
	astral.ui.refresh({ element = ROW })
end

local fn arrange_soon(delay)
	if not is_due then
		is_due = true
		astral.time.after(delay, arrange)
	end
end

local fn change(edit)
	local list = categories()
	edit(list)
	astral.storage.set($"categories:{account()}", list)
	arrange()
end

local fn toggle(id)
	if id == DIRECT_MESSAGES then
		astral.storage.set($"collapsed:{account()}", not is_collapsed())
		arrange()
		return
	end
	change(fn(list)
		local category = find(list, id)
		if category then
			category.collapsed = not category.collapsed
		end
	end)
end

local fn shift(items, index, step)
	local other = index and index + step
	if other and items[index] and items[other] then
		items[index], items[other] = items[other], items[index]
	end
end

local fn section_height(id)
	local section = headers[id]
	local shown = section and not section.collapsed and #section.rows or 0
	return HEADER_HEIGHT + math.min(shown, COUNTED_ROWS) * ROW_HEIGHT
end

-- Moves a held category past its neighbours, so that its header stays near the finger.
local fn drag_category(id, drag)
	if drag.done then
		dragged = nil
		arrange()
		return
	end
	if dragged?.id != id then
		dragged = { id = id, from = 0 }
		astral.ui.haptic("medium")
		arrange()
		return
	end
	local list = categories()
	local _, index = find(list, id)
	local from, start = dragged.from, index
	while index do
		local distance = drag.offset - from
		local step = distance < 0 and -1 or 1
		local neighbour = list[index + step]
		if not neighbour then
			break
		end
		local height = section_height(neighbour.id)
		if math.abs(distance) < height * CROSSED then
			break
		end
		shift(list, index, step)
		index += step
		from += step * height
	end
	if index != start then
		dragged.from = from
		change(fn(changed)
			table.move(list, 1, #list, 1, changed)
		end)
	end
end

local fn unpin(list, channel)
	local category, index = category_of(list, channel)
	if category then
		table.remove(category.channels, index)
	end
end

local fn pin(list, channel, id)
	unpin(list, channel)
	local category = find(list, id)
	if category then
		category.channels[#category.channels + 1] = channel
	end
end

local fn new_id(list)
	local number = #list + 1
	while find(list, $"pin-{number}") do
		number += 1
	end
	return $"pin-{number}"
end

local fn close()
	if close_sheet then
		close_sheet()
		close_sheet = nil
	end
end

-- `open` shows a sheet and returns how to close it. Discord shows one at a time.
local fn present(open)
	if not close_sheet then
		close_sheet = open()
		return
	end
	close()
	astral.time.after(SHEET_CLOSES_WITHIN_MS, || -> present(open))
end

local fn present_view(render, actions)
	actions.closed = fn()
		close_sheet = nil
	end
	present(fn()
		local view = astral.ui.mount(render, {}, actions)
		return || -> view.close()
	end)
end

local fn button(label, action, style, disabled)
	return build.button(label, action, { style = style or astral.ButtonStyle.Secondary, disabled = disabled })
end

local fn input(key, value, change_action)
	return { type = astral.SheetItemType.Input, key = key, value = value, change_action = change_action }
end

local fn is_color(text)
	return text:match("^#%x%x%x%x%x%x$") != nil
end

local fn swatches(chosen)
	local rows = {}
	for index, color in ipairs(SWATCHES) do
		if index % SWATCHES_PER_ROW == 1 then
			rows[#rows + 1] = {}
		end
		local row = rows[#rows]
		row[#row + 1] = build.column({
			action = color,
			label = t("COLOR_LABEL", { color = color }),
			background = color,
			border = color == chosen and "#ffffff" or color,
			border_width = 3,
			padding = 0,
			radius = SWATCH_SIZE / 2,
		}, { build.row({ build.spacer(SWATCH_SIZE) }) })
	end
	return mapped(rows, |row| -> build.row({ spacing = 8 }, row))
end

local fn save_category(id, channel, name, color)
	change(fn(list)
		local category = find(list, id)
		if not category then
			category = { id = new_id(list), collapsed = false, channels = {} }
			list[#list + 1] = category
		end
		category.name = name
		category.color = color
		if channel then
			pin(list, channel, category.id)
		end
	end)
end

local fn delete_category(id)
	change(fn(list)
		local _, index = find(list, id)
		if index then
			table.remove(list, index)
		end
	end)
end

local fn edit_category(id, channel)
	local list = categories()
	local category = find(list, id)
	local name = category?.name or t("DEFAULT_NAME", { number = #list + 1 })
	local color = category?.color or DEFAULT_COLOR
	local picked = 0

	local fn spec()
		local items = { build.heading(t("NAME")), input("name", name, "name"), build.heading(t("COLOR")) }
		items[#items + 1] = input($"color {picked}", color, "color")
		for swatches(color) as row do
			items[#items + 1] = row
		end
		items[#items + 1] = button(t("SAVE"), "save", astral.ButtonStyle.Primary)
		if id then
			items[#items + 1] = button(t("DELETE_CATEGORY"), "delete", astral.ButtonStyle.Danger)
		end
		return { title = t(id and "EDIT_CATEGORY" or "NEW_CATEGORY"), expanded = true, items = items }
	end

	local fn save()
		local trimmed = name:strip()
		if trimmed == "" or not is_color(color) then
			astral.ui.toast(t(trimmed == "" and "ENTER_NAME" or "ENTER_COLOR"))
			return
		end
		close()
		save_category(id, channel, trimmed, color)
	end

	present(fn()
		local sheet
		sheet = astral.ui.sheet(spec(), fn(action, value)
			-- Drawing the sheet again would take the keyboard away, so typing only remembers the text.
			if action == "name" then
				name = value
			elseif action == "color" then
				color = value:strip():lower()
			elseif action == "save" then
				save()
			elseif action == "delete" then
				close()
				delete_category(id)
			elseif action == "closed" then
				close_sheet = nil
			else
				color = action
				picked += 1
				sheet:update(spec())
			end
		end)
		return || -> sheet:close()
	end)
end

local fn open_category(id)
	local fn move(step)
		change(fn(list)
			local _, index = find(list, id)
			shift(list, index, step)
		end)
		return {}
	end
	present_view(fn()
		local list = categories()
		local category, index = find(list, id)
		if not category then
			return { title = t("CATEGORIES"), compact = true, items = {} }
		end
		return {
			title = category.name,
			compact = true,
			items = {
				button(t("EDIT_CATEGORY"), "edit", astral.ButtonStyle.Primary),
				button(t(category.collapsed and "EXPAND" or "COLLAPSE"), "toggle"),
				button(t("MOVE_UP"), "up", nil, index == 1),
				button(t("MOVE_DOWN"), "down", nil, index == #list),
				button(t("DELETE_CATEGORY"), "delete", astral.ButtonStyle.Danger),
			},
		}
	end, {
		edit = || -> edit_category(id),
		toggle = fn()
			toggle(id)
			return {}
		end,
		up = || -> move(-1),
		down = || -> move(1),
		delete = fn()
			close()
			delete_category(id)
		end,
	})
end

local fn open_channel(channel, name)
	local fn move(step)
		change(fn(list)
			local category, index = category_of(list, channel)
			if category then
				shift(category.channels, index, step)
			end
		end)
		return {}
	end
	present_view(fn()
		local list = categories()
		local category, index = category_of(list, channel)
		local items = {}
		if category then
			items[#items + 1] = button(t("UNPIN"), "unpin", astral.ButtonStyle.Primary)
			items[#items + 1] = button(t("EDIT_NAMED", { name = category.name }), "edit")
			if values.order == "custom" then
				items[#items + 1] = button(t("MOVE_UP"), "up", nil, index == 1)
				items[#items + 1] = button(t("MOVE_DOWN"), "down", nil, index == #category.channels)
			end
		end
		for list as other do
			if other != category then
				items[#items + 1] = button(t("PIN_IN", { name = other.name }), $"pin:{other.id}")
			end
		end
		items[#items + 1] = button(t("NEW_CATEGORY"), "new")
		return { title = name, compact = true, items = items }
	end, {
		unpin = fn()
			close()
			change(|list| -> unpin(list, channel))
		end,
		edit = fn()
			local category = category_of(categories(), channel)
			if category then
				edit_category(category.id)
			end
		end,
		up = || -> move(-1),
		down = || -> move(1),
		pin = fn(_state, _value, id)
			close()
			change(|list| -> pin(list, channel, id))
		end,
		new = || -> edit_category(nil, channel),
	})
end

local fn open_categories()
	present_view(fn()
		local items = mapped(categories(), |category| -> button(category.name, $"open:{category.id}"))
		items[#items + 1] = button(t("NEW_CATEGORY"), "new", astral.ButtonStyle.Primary)
		return { title = t("CATEGORIES"), compact = true, items = items }
	end, {
		open = |_state, _value, id| -> open_category(id),
		new = || -> edit_category(),
	})
end

astral.settings.choice("order", t("ORDER"), {
	astral.settings.option("recent", t("ORDER_RECENT")),
	astral.settings.option("custom", t("ORDER_CUSTOM")),
}, "recent")
astral.settings.button("categories", t("CATEGORIES"), open_categories, { subtitle = t("CATEGORIES_SUBTITLE") })
astral.settings.on_change("order", arrange)

local fn header(id)
	local section = headers[id]
	return {
		type = astral.InsertNodeType.View,
		row = true,
		fill = true,
		height = HEADER_HEIGHT,
		padding = HEADER_PADDING,
		align = astral.Align.Center,
		action = $"toggle {id}",
		long_action = id != DIRECT_MESSAGES and $"open {id}" or nil,
		drag_action = id != DIRECT_MESSAGES and $"drag {id}" or nil,
		background = dragged?.id == id and DRAGGED_BACKGROUND or nil,
		label = section.name,
		children = {
			{
				type = astral.InsertNodeType.View,
				fill = true,
				children = {
					{
						type = astral.InsertNodeType.Text,
						text = section.name:upper(),
						size = HEADER_TEXT_SIZE,
						weight = HEADER_WEIGHT,
						color = section.color and OPAQUE | tonumber(section.color:sub(2), 16) or "text",
					},
				},
			},
			{
				type = astral.InsertNodeType.Image,
				icon = section.collapsed and "res://ic_mana_chevron_small_right" or "res://ic_mana_chevron_small_down",
				width = ARROW_SIZE,
				height = ARROW_SIZE,
				fixed = true,
				color = "text",
			},
		},
	}
end

local fn header_stack(ids, is_under)
	return {
		type = astral.InsertNodeType.View,
		absolute = true,
		fill = true,
		fill_height = is_under,
		justify = is_under and astral.Justify.End or nil,
		children = mapped(ids, header),
	}
end

local fn heights(spot)
	return #spot.above * HEADER_HEIGHT, spot.hidden and 0 or ROW_HEIGHT, #spot.below * HEADER_HEIGHT
end

astral.ui.patch({ id = ROW, path = "^" }, fn(row)
	local spot = places[row.key]
	if not spot then
		return nil
	end
	local above, own, below = heights(spot)
	local height = above + own + below
	return height == 0 and { hidden = true } or { props = { height = height } }
end)

for ROW_LAYERS as layer do
	astral.ui.patch({ id = ROW, path = layer }, fn(row)
		local spot = places[row.key]
		if not spot then
			return nil
		end
		if spot.hidden then
			return { hidden = true }
		end
		local above, _own, below = heights(spot)
		local left, top, right, bottom = table.unpack(ROW_MARGIN)
		return { props = { margin = { left, top + above, right, bottom + below } } }
	end)
end

astral.ui.insert({ id = ROW, path = "^" }, fn(row)
	local spot = places[row.key]
	if not spot then
		arrange_soon(0)
		return nil
	end
	local stacks = {}
	if #spot.below > 0 then
		stacks[1] = header_stack(spot.below, true)
	end
	if #spot.above > 0 then
		stacks[#stacks + 1] = header_stack(spot.above, false)
	end
	return #stacks > 0 and stacks or nil
end, fn(_row, pressed, drag)
	local action, id = pressed:match("^(%a+) (.+)$")
	if action == "toggle" then
		toggle(id)
	elseif action == "drag" then
		drag_category(id, drag)
	else
		open_category(id)
	end
end)

astral.ui.menu_action(t("PIN_DMS"), fn(menu)
	open_channel(menu.channel_id, menu.title == "" and t("PIN_DMS") or menu.title)
end, {
	icon = "res://ic_mana_pin",
	after = "res://ic_mana_pin",
	menus = { "channel", "user", "menu" },
	when = fn(menu)
		return menu.channel_id != nil and menu.guild_id == nil
	end,
})

-- Discord moves a DM to the top once its message is there, and tells nobody.
astral.events.on(astral.Event.Gateway, fn(event)
	if event.type == astral.DispatchType.Ready then
		close()
		places = {}
		astral.storage.set("account", astral.discord.me())
	end
	if event.data?.guild_id == nil then
		arrange_soon(SETTLE_MS)
	end
end, {
	astral.DispatchType.Ready,
	astral.DispatchType.MessageCreate,
	astral.DispatchType.ChannelCreate,
	astral.DispatchType.ChannelDelete,
})
