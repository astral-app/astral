local names = astral.names
local t = astral.i18n.t

local STORE = "collections"
local MAX_NAME = 32
local GRID_COLUMNS = 3
local TILE_SIZE = 108
local BUTTON_BACKGROUND = 0x1FFFFFFF
local ICON_SIZE = 20
local ICON_COLOR = 0xFFB5BAC1

local fn clean_name(name)
	local trimmed = tostring(name or ""):gsub("%s+", " "):match("^%s*(.-)%s*$") or ""
	trimmed = astral.text.truncate(trimmed, MAX_NAME, "")
	return trimmed != "" and trimmed or nil
end

local fn collections()
	local stored = astral.storage.get(STORE)
	local valid = {}
	for _, collection in ipairs(type(stored) == "table" and stored or {}) do
		if type(collection) == "table" and type(collection.name) == "string" and type(collection.gifs) == "table" then
			valid[#valid + 1] = collection
		end
	end
	return valid
end

local fn find(list, name)
	local key = astral.i18n.fold(name)
	for index, collection in ipairs(list) do
		if astral.i18n.fold(collection.name) == key then
			return collection, index
		end
	end
	return nil, nil
end

local fn toggle(name, src)
	local list = collections()
	local collection = find(list, name)
	if not collection then
		collection = { name = name, gifs = {} }
		list[#list + 1] = collection
	end
	for index, gif in ipairs(collection.gifs) do
		if gif == src then
			table.remove(collection.gifs, index)
			astral.storage.set(STORE, list)
			return false
		end
	end
	table.insert(collection.gifs, 1, src)
	astral.storage.set(STORE, list)
	return true
end

local fn create(name)
	local list = collections()
	if find(list, name) then
		return false
	end
	list[#list + 1] = { name = name, gifs = {} }
	astral.storage.set(STORE, list)
	return true
end

local fn delete(name)
	local list = collections()
	local _, index = find(list, name)
	if index then
		table.remove(list, index)
		astral.storage.set(STORE, list)
	end
end

local fn collection_rows(kind, held_kind)
	local items = {}
	for index, collection in ipairs(collections()) do
		items[#items + 1] = {
			type = astral.SheetItemType.Row,
			background = BUTTON_BACKGROUND,
			radius = 12,
			padding = 14,
			action = names.make(kind, index),
			long_action = held_kind and names.make(held_kind, index),
			items = {
				{ type = astral.SheetItemType.Text, text = collection.name, bold = true, grow = true },
				{
					type = astral.SheetItemType.Text,
					text = t("GIF_COUNT", { count = #collection.gifs }),
					color = astral.SheetColor.Muted,
				},
			},
		}
	end
	return items
end

local fn note(text)
	return { type = astral.SheetItemType.Text, text = text, color = astral.SheetColor.Muted, size = 13 }
end

local fn gif_grid(gifs)
	local items = {}
	for index, src in ipairs(gifs) do
		if (index - 1) % GRID_COLUMNS == 0 then
			items[#items + 1] = { type = astral.SheetItemType.Row, spacing = 6, items = {} }
		end
		local tiles = items[#items].items
		tiles[#tiles + 1] = {
			type = astral.SheetItemType.Image,
			url = src,
			width = TILE_SIZE,
			height = TILE_SIZE,
			fit = "cover",
			radius = 8,
			action = names.make("gif", index),
			long_action = names.make("remove", index),
		}
	end
	return items
end

local fn send(channel_id, src)
	astral.discord.request({
		method = "POST",
		path = $"/channels/{channel_id}/messages",
		body = { content = src },
	}, fn(response)
		if not (response?.ok) then
			local why = response?.error or (response?.status and $"HTTP {response.status}")
			astral.toasts.error(t("SEND_FAILED"), { content = why })
		end
	end)
end

local open_collections

local fn collection_sheet(collection, editing)
	local items = gif_grid(collection.gifs)
	if #items == 0 then
		items[1] = note(t("EMPTY_COLLECTION"))
	else
		table.insert(items, 1, note(t(editing and "TAP_TO_REMOVE" or "HOLD_TO_REMOVE")))
	end
	local buttons = {
		{ label = editing and t("DONE") or t("EDIT"), action = "edit", style = astral.ButtonStyle.Secondary },
		{ label = t("DELETE"), action = "delete", style = astral.ButtonStyle.Danger },
	}
	return {
		title = collection.name,
		expanded = true,
		items = items,
		footer = { { type = astral.SheetItemType.Buttons, direction = astral.Direction.Row, buttons = buttons } },
	}
end

local fn open_collection(name, channel_id)
	local collection = find(collections(), name)
	if not collection then
		return
	end
	local editing = false
	local sheet
	sheet = astral.ui.sheet(collection_sheet(collection, editing), fn(action)
		local index = names.read(action, "gif") or names.read(action, "remove")
		local src = index and collection.gifs[index]
		if src and (editing or names.kind(action) == "remove") then
			toggle(collection.name, src)
			collection = find(collections(), name) or collection
			sheet:update(collection_sheet(collection, editing))
		elseif src and channel_id then
			send(channel_id, src)
			sheet:close()
			astral.ui.dismiss()
		elseif action == "edit" then
			editing = not editing
			sheet:update(collection_sheet(collection, editing))
		elseif action == "delete" then
			sheet:close()
			astral.ui.confirm({
				title = t("DELETE_COLLECTION", { name = collection.name }),
				message = t("DELETE_COLLECTION_BODY"),
				confirm = t("DELETE"),
				destructive = true,
			}, fn(accepted)
				if accepted then
					delete(collection.name)
				end
				open_collections(channel_id)
			end)
		end
	end)
end

local fn collections_sheet()
	local items = collection_rows("open", "delete")
	if #items == 0 then
		items[1] = note(t("EMPTY"))
	else
		table.insert(items, 1, note(t("HOLD_TO_DELETE")))
	end
	return {
		title = t("COLLECTIONS"),
		items = items,
		footer = {
			{
				type = astral.SheetItemType.Input,
				placeholder = t("NEW_COLLECTION_PLACEHOLDER"),
				submit_label = t("CREATE"),
				action = "create",
			},
		},
	}
end

fn open_collections(channel_id)
	local sheet
	sheet = astral.ui.sheet(collections_sheet(), fn(action, value)
		local open = names.read(action, "open")
		local held = names.read(action, "delete")
		local collection = collections()[open or held or 0]
		if open and collection then
			sheet:close()
			open_collection(collection.name, channel_id)
		elseif held and collection then
			sheet:close()
			astral.ui.confirm({
				title = t("DELETE_COLLECTION", { name = collection.name }),
				message = t("DELETE_COLLECTION_BODY"),
				confirm = t("DELETE"),
				destructive = true,
			}, fn(accepted)
				if accepted then
					delete(collection.name)
				end
				open_collections(channel_id)
			end)
		elseif action == "create" then
			local name = clean_name(value)
			if name and create(name) then
				sheet:update(collections_sheet())
			end
		end
	end)
end

local fn choose_collection(src)
	local items = collection_rows("add")
	if #items == 0 then
		items[1] = note(t("NO_COLLECTIONS"))
	end
	local sheet
	sheet = astral.ui.sheet({
		title = t("ADD_TO_COLLECTION"),
		items = items,
		footer = {
			{
				type = astral.SheetItemType.Input,
				placeholder = t("NEW_COLLECTION_PLACEHOLDER"),
				submit_label = t("CREATE"),
				action = "create",
			},
		},
	}, fn(action, value)
		local index = names.read(action, "add")
		local existing = index and collections()[index]
		local name = existing?.name or (action == "create" and clean_name(value)) or nil
		if not name then
			return
		end
		local added = toggle(name, src)
		astral.ui.toast(t(added and "ADDED_TO" or "REMOVED_FROM", { name = name }))
		sheet:close()
	end)
end

local fn current_gif()
	return astral.ui.media_under("gif-sheet")[1]
end

astral.ui.insert({ id = "gif-sheet-copy-link", path = "^" }, fn()
	if not current_gif() then
		return nil
	end
	return {
		type = astral.InsertNodeType.View,
		row = true,
		fill = true,
		justify = astral.Justify.Center,
		align = astral.Align.Center,
		height = 44,
		radius = 8,
		background = BUTTON_BACKGROUND,
		action = "add",
		children = {
			{ type = astral.InsertNodeType.Text, text = t("ADD_TO_COLLECTION"), size = 15, weight = 600 },
		},
	}
end, fn()
	local src = current_gif()
	if src then
		choose_collection(src)
	end
end)

astral.ui.insert({ id = "gif-favorites-search-open", path = ">" }, fn()
	return {
		type = astral.InsertNodeType.View,
		row = true,
		position = astral.InsertPosition.Start,
		align = astral.Align.Center,
		justify = astral.Justify.Center,
		width = 28,
		height = 28,
		fixed = true,
		margin = { 0, 0, 12, 0 },
		action = "collections",
		children = {
			{
				type = astral.InsertNodeType.Image,
				icon = "res://ic_mana_folder",
				width = ICON_SIZE,
				height = ICON_SIZE,
				color = ICON_COLOR,
			},
		},
	}
end, fn(node)
	open_collections(node.channel_id)
end)
