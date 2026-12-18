local t = astral.i18n.t
local build = astral.ui.build

local ROW_BACKGROUND = 0x14808080

local KINDS = {
	composer = {
		title = "COMPOSER",
		groups = { { key = false, title = "IN_COMPOSER", move = "TO_DOCK" }, { key = true, title = "IN_DOCK", move = "TO_COMPOSER" } },
		field = "dock",
	},
	message_menu = {
		title = "MESSAGE_MENU",
		groups = {
			{ key = "top", title = "AT_TOP", move = "TO_DELETE" },
			{ key = "before_delete", title = "ABOVE_DELETE", move = "TO_TOP" },
			{ key = "hidden", title = "HIDDEN", move = "SHOW" },
		},
		field = "place",
		hide = "hidden",
	},
}

local fn group_of(kind, item)
	for index, group in ipairs(KINDS[kind].groups) do
		if item[KINDS[kind].field] == group.key then
			return index
		end
	end
	return 1
end

local fn members(kind, items, group)
	local found = {}
	for index, item in ipairs(items) do
		if group_of(kind, item) == group then
			found[#found + 1] = index
		end
	end
	return found
end

local fn move(items, from, to)
	local moved = table.remove(items, from)
	table.insert(items, to, moved)
	return items
end

local fn shift(kind, items, index, step)
	local group = group_of(kind, items[index])
	local peers = members(kind, items, group)
	for position, at in ipairs(peers) do
		if at == index then
			local neighbour = peers[position + step]
			if neighbour then
				items[index], items[neighbour] = items[neighbour], items[index]
			end
			break
		end
	end
	return items
end

local fn switch_group(kind, items, index)
	local spec = KINDS[kind]
	local item = items[index]
	local next_group = group_of(kind, item) == 1 and 2 or 1
	item[spec.field] = spec.groups[next_group].key
	return move(items, index, #items)
end

local fn hide(kind, items, index)
	items[index][KINDS[kind].field] = KINDS[kind].hide
	return move(items, index, #items)
end

local fn item_buttons(kind, item, index, group)
	local buttons = { { label = t(group.move), action = $"switch:{index}", style = astral.ButtonStyle.Secondary } }
	local hidden_key = KINDS[kind].hide
	if hidden_key and item[KINDS[kind].field] != hidden_key then
		buttons[#buttons + 1] = { label = t("HIDE"), action = $"hide:{index}", style = astral.ButtonStyle.Secondary }
	end
	return buttons
end

local fn arrow(icon, action, enabled)
	return build.icon(icon, {
		size = 22,
		color = enabled and astral.SheetColor.Primary or astral.SheetColor.Muted,
		action = enabled and action or nil,
	})
end

local fn item_row(kind, items, index, position, count)
	local item = items[index]
	local group = KINDS[kind].groups[group_of(kind, item)]
	return build.row({ spacing = 10, background = ROW_BACKGROUND, radius = 12, padding = 10 }, {
		build.icon(item.icon ~= "" and item.icon or "res://ic_mana_puzzle_piece", { size = 20 }),
		build.column({ grow = true, spacing = 2 }, {
			build.text(item.label, { bold = true, lines = 1 }),
			build.text(item.plugin, { color = astral.SheetColor.Muted, size = 13, lines = 1 }),
		}),
		build.buttons(item_buttons(kind, item, index, group)),
		arrow("res://ic_mana_chevron_small_up", $"up:{index}", position > 1),
		arrow("res://ic_mana_chevron_small_down", $"down:{index}", position < count),
	})
end

local fn render(state)
	local spec = KINDS[state.kind]
	local items = {}
	if #state.items == 0 then
		items[#items + 1] = build.text(t("NONE"), { color = astral.SheetColor.Muted })
	end
	for group_index, group in ipairs(spec.groups) do
		if #state.items > 0 then
			local peers = members(state.kind, state.items, group_index)
			items[#items + 1] = build.heading(t(group.title))
			if #peers == 0 then
				items[#items + 1] = build.text(t("EMPTY"), { color = astral.SheetColor.Muted })
			end
			for position, index in ipairs(peers) do
				items[#items + 1] = item_row(state.kind, state.items, index, position, #peers)
			end
		end
	end
	return { title = t(spec.title), items = items, footer = { build.text(t("HINT"), { color = astral.SheetColor.Muted, size = 12 }) }, expanded = true }
end

local fn saved(state, items)
	astral.ui.arrange(state.kind, items)
	return { items = astral.ui.arrangement(state.kind) }
end

local ACTIONS = {
	up = |state, _, index| -> saved(state, shift(state.kind, state.items, tonumber(index), -1)),
	down = |state, _, index| -> saved(state, shift(state.kind, state.items, tonumber(index), 1)),
	switch = |state, _, index| -> saved(state, switch_group(state.kind, state.items, tonumber(index))),
	hide = |state, _, index| -> saved(state, hide(state.kind, state.items, tonumber(index))),
}

local fn open(kind)
	astral.ui.mount(render, { kind = kind, items = astral.ui.arrangement(kind) }, ACTIONS)
end

astral.settings.button("composer", t("COMPOSER"), || -> open("composer"), { subtitle = t("COMPOSER_SUBTITLE"), icon = "res://ic_mana_chat" })
astral.settings.button("message_menu", t("MESSAGE_MENU"), || -> open("message_menu"), { subtitle = t("MESSAGE_MENU_SUBTITLE"), icon = "res://ic_mana_list_bullets" })

