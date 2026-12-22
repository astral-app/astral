local t = astral.i18n.t
local build = astral.ui.build

local ROW_BACKGROUND = 0x14808080
local PICKED_BACKGROUND = 0x405865F2
local DROP_BACKGROUND = 0x0A808080

local KINDS = {
	composer = {
		title = "COMPOSER",
		groups = { { key = false, title = "IN_COMPOSER", stock = true, plugins = true }, { key = true, title = "IN_DOCK" } },
		field = "dock",
	},
	message_menu = {
		title = "MESSAGE_MENU",
		groups = {
			{ key = "top", title = "AT_TOP" },
			{ key = "before_delete", title = "ABOVE_DELETE" },
			{ key = "discord", title = "DISCORD_ROWS", stock = true },
			{ key = "hidden", title = "HIDDEN", stock = true, plugins = true },
		},
		field = "place",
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

local fn accepts(group, item)
	if group.stock and group.plugins then
		return true
	end
	return not group.stock == not item.stock
end

local fn group_named(kind, key)
	for _, group in ipairs(KINDS[kind].groups) do
		if group.key == key then
			return group
		end
	end
	return KINDS[kind].groups[1]
end

local fn move(items, from, to)
	local moved = table.remove(items, from)
	table.insert(items, to, moved)
	return items
end

local fn drop_before(kind, items, picked, target)
	local field = KINDS[kind].field
	if not accepts(group_named(kind, items[target][field]), items[picked]) then
		return nil
	end
	items[picked][field] = items[target][field]
	return move(items, picked, picked < target and target - 1 or target)
end

local fn drop_at_end(kind, items, picked, group)
	local spec = KINDS[kind]
	if not accepts(spec.groups[group], items[picked]) then
		return nil
	end
	items[picked][spec.field] = spec.groups[group].key
	local peers = members(kind, items, group)
	local last = 0
	for _, index in ipairs(peers) do
		if index != picked and index > last then
			last = index
		end
	end
	if last == 0 then
		return move(items, picked, #items)
	end
	return move(items, picked, picked < last and last or last + 1)
end

local STOCK_LABELS = { ["discord/expressions"] = "EMOJI_BUTTON" }

local fn label_of(item)
	if item.label != nil and item.label != "" then
		return item.label
	end
	return STOCK_LABELS[item.id] and t(STOCK_LABELS[item.id]) or item.id
end

local fn item_row(state, index)
	local item = state.items[index]
	local picked = state.picked == index
	local action = state.picked and not picked and $"drop:{index}" or $"pick:{index}"
	return build.row({
		spacing = 12,
		background = picked and PICKED_BACKGROUND or ROW_BACKGROUND,
		radius = 12,
		padding = 12,
		action = action,
	}, {
		build.icon("drag", {
			size = 22,
			color = picked and astral.SheetColor.Primary or astral.SheetColor.Muted,
		}),
		build.column({ grow = true, spacing = 2 }, {
			build.text(label_of(item), { bold = true, lines = 1 }),
			build.text(item.plugin, { color = astral.SheetColor.Muted, size = 13, lines = 1 }),
		}),
	})
end

local fn drop_slot(group_index)
	return build.row({ padding = 12, radius = 12, background = DROP_BACKGROUND, action = $"end:{group_index}" }, {
		build.text(t("DROP_HERE"), { color = astral.SheetColor.Muted, size = 13 }),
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
			if #peers == 0 and not state.picked then
				items[#items + 1] = build.text(t("EMPTY"), { color = astral.SheetColor.Muted })
			end
			for _, index in ipairs(peers) do
				items[#items + 1] = item_row(state, index)
			end
			if state.picked and accepts(group, state.items[state.picked]) then
				items[#items + 1] = drop_slot(group_index)
			end
		end
	end
	local hint = state.picked and t("PICKED_HINT") or t("HINT")
	return { title = t(spec.title), items = items, footer = { build.text(hint, { color = astral.SheetColor.Muted, size = 12 }) }, expanded = true }
end

local fn saved(state, items)
	astral.ui.arrange(state.kind, items)
	return { items = astral.ui.arrangement(state.kind) }
end

local fn pick(state, index)
	if state.picked == index then
		return { picked = false }
	end
	return { picked = index }
end

local fn dropped(state, items)
	local result = saved(state, items)
	result.picked = false
	return result
end

local ACTIONS = {
	pick = |state, _, index| -> pick(state, tonumber(index)),
	drop = fn(state, _, index)
		if not state.picked then
			return pick(state, tonumber(index))
		end
		local items = drop_before(state.kind, state.items, state.picked, tonumber(index))
		return items and dropped(state, items)
	end,
	["end"] = fn(state, _, group)
		if not state.picked then
			return nil
		end
		local items = drop_at_end(state.kind, state.items, state.picked, tonumber(group))
		return items and dropped(state, items)
	end,
}

local fn open(kind)
	astral.ui.mount(render, { kind = kind, items = astral.ui.arrangement(kind), picked = false }, ACTIONS)
end

astral.settings.button("composer", t("COMPOSER"), || -> open("composer"), { subtitle = t("COMPOSER_SUBTITLE"), icon = "res://ic_mana_chat" })
astral.settings.button("message_menu", t("MESSAGE_MENU"), || -> open("message_menu"), { subtitle = t("MESSAGE_MENU_SUBTITLE"), icon = "res://ic_mana_list_bullets" })

