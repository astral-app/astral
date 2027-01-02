local t = astral.i18n.t
local pickers = require("lib.ignore-pickers")
local kept_messages = require("lib.kept-messages")
local log_store = require("lib.log-store")

local MAXIMUM_ENTRIES = 500
local MAXIMUM_EDITS = 5
local MAXIMUM_RECENT = 500
local MAXIMUM_CHANNELS = 100
local DELETED = 0xFFF23F43
local EDITED = 0xFF949BA4
local HIGHLIGHT = "#26F23F43"
local HIGHLIGHT_BAR = "#F23F43"
local BAR_WIDTH = 2
local LISTED_MESSAGES = 100
local DISCORD_EPOCH_MS = 1420070400000
local REDRAW_DELAY_MS = 300
local waiting_redraws = {}

local fn redraw(id)
	astral.ui.refresh({ message = id })
end

local fn redraw_later(id)
	if waiting_redraws[id] then
		return
	end
	waiting_redraws[id] = true
	astral.time.after(REDRAW_DELAY_MS, fn()
		waiting_redraws[id] = nil
		redraw(id)
	end)
end

local logging = astral.settings.section(t("LOGGING"))
logging:switch("logDeletes", t("LOG_DELETES"), true, t("LOG_DELETES_SUBTITLE"))
logging:switch("logEdits", t("LOG_EDITS"), true, t("LOG_EDITS_SUBTITLE"))
logging:switch("logDeletedAttachments", t("LOG_DELETED_ATTACHMENTS"), true, t("LOG_DELETED_ATTACHMENTS_SUBTITLE"))
logging:switch("logDeletedChannels", t("LOG_DELETED_CHANNELS"), true, t("LOG_DELETED_CHANNELS_SUBTITLE"))
logging:switch("persistLog", t("PERSIST_LOG"), true, t("PERSIST_LOG_SUBTITLE"))

local deleted_section = astral.settings.section(t("DELETED_MESSAGES"))
deleted_section:switch("redText", t("RED_TEXT"), true, t("RED_TEXT_SUBTITLE"))
deleted_section:switch("deletedMarker", t("DELETED_MARKER"), true, t("DELETED_MARKER_SUBTITLE"))
deleted_section:switch("deletedHighlight", t("DELETED_HIGHLIGHT"), false, t("DELETED_HIGHLIGHT_SUBTITLE"))
deleted_section:color("highlightBackground", t("HIGHLIGHT_BACKGROUND"), HIGHLIGHT)
deleted_section:color("highlightBar", t("HIGHLIGHT_BAR"), HIGHLIGHT_BAR)

local edited_section = astral.settings.section(t("EDITED_MESSAGES"))
edited_section:switch("inlineEdits", t("INLINE_EDITS"), true, t("INLINE_EDITS_SUBTITLE"))
edited_section:text("editedText", t("EDITED_TEXT"), "", { subtitle = t("EDITED_TEXT_SUBTITLE"), max_length = 64 })

local preferences = astral.settings.section(t("PREFERENCES"))
preferences:switch("ignoreBots", t("IGNORE_BOTS"), true, t("IGNORE_BOTS_SUBTITLE"))
preferences:switch("ignoreSelf", t("IGNORE_SELF"), false, t("IGNORE_SELF_SUBTITLE"))
preferences:button("ignoreUsersPicker", t("IGNORE_USERS"), pickers.open_users, { subtitle = t("IGNORE_USERS_SUBTITLE") })
preferences:button(
	"ignoreChannelsPicker",
	t("IGNORE_CHANNELS"),
	pickers.open_channels,
	{ subtitle = t("IGNORE_CHANNELS_SUBTITLE") }
)
preferences:button("ignoreGuildsPicker", t("IGNORE_GUILDS"), pickers.open_guilds, { subtitle = t("IGNORE_GUILDS_SUBTITLE") })

local fn empty_log()
	return { deleted = {}, edits = {}, attachments = {}, messages = {}, order = {} }
end

local log = empty_log()
local evicted = {}
local deleted_channels = {}
local dismissed = {}
local recent, recent_order = {}, {}
local current_user

local fn setting(key, fallback)
	local value = astral.settings.get(key, fallback)
	if value == nil then
		return fallback
	end
	return value
end

local fn id_listed(key, id)
	if not id then
		return false
	end
	for entry in tostring(setting(key, "") or ""):gmatch("%d+") do
		if entry == id then
			return true
		end
	end
	return false
end

local fn uploaded(attachment)
	local url = type(attachment.url) == "string" and attachment.url or ""
	return url == "" or url:match("^https://[%w%.]*discord[%w]*%.[%w]+/") != nil
end

local fn attachment_names(attachments)
	local names = {}
	for _, attachment in ipairs(type(attachments) == "table" and attachments or {}) do
		if type(attachment) == "table" and type(attachment.id) == "string" and uploaded(attachment) then
			names[attachment.id] = tostring(attachment.filename or attachment.id)
		end
	end
	return names
end

local fn remember_recent(data)
	if type(data.id) != "string" or type(data.author) != "table" then
		return
	end
	if not recent[data.id] then
		recent_order[#recent_order + 1] = data.id
		while #recent_order > MAXIMUM_RECENT do
			recent[table.remove(recent_order, 1)] = nil
		end
	end
	recent[data.id] = {
		author = data.author,
		content = data.content,
		channel_id = data.channel_id,
		attachments = data.attachments,
		record = kept_messages.record(data, data.channel_id),
	}
end

local fn message_of(channel, id)
	return astral.discord.message(channel, id) or recent[id]
end

local fn is_logged(id)
	return log.deleted[id] != nil or log.edits[id] != nil or log.attachments[id] != nil
end

local fn forget(id)
	log.deleted[id] = nil
	log.edits[id] = nil
	log.attachments[id] = nil
	log.messages[id] = nil
end

local fn entry_of(id)
	return {
		deleted = log.deleted[id],
		edits = log.edits[id],
		attachments = log.attachments[id],
		message = log.messages[id],
	}
end

local fn save(ids)
	local entries, forgotten = {}, evicted
	evicted = {}
	if not setting("persistLog", true) then
		return false
	end
	for _, id in ipairs(ids) do
		if is_logged(id) then
			entries[#entries + 1] = { id = id, entry = entry_of(id) }
		else
			forgotten[#forgotten + 1] = id
		end
	end
	return log_store.save(entries, forgotten)
end

local fn load_older_log()
	local saved = astral.storage.get("log")
	if type(saved) != "table" then
		return
	end
	for _, id in ipairs(saved.order or {}) do
		log.deleted[id] = saved.deleted and saved.deleted[id]
		log.edits[id] = saved.edits and saved.edits[id]
		log.attachments[id] = saved.attachments and saved.attachments[id]
		log.order[#log.order + 1] = id
	end
	if save(log.order) then
		astral.storage.set("log", nil)
	end
end

local fn load()
	if not setting("persistLog", true) then
		return
	end
	for _, saved in ipairs(log_store.load()) do
		log.deleted[saved.id] = saved.entry.deleted
		log.edits[saved.id] = saved.entry.edits
		log.attachments[saved.id] = saved.entry.attachments
		log.messages[saved.id] = saved.entry.message
		log.order[#log.order + 1] = saved.id
	end
	load_older_log()
	local channels = astral.storage.get("deleted_channels")
	deleted_channels = type(channels) == "table" and channels or {}
end

local fn track(id)
	if is_logged(id) then
		return
	end
	log.order[#log.order + 1] = id
	while #log.order > MAXIMUM_ENTRIES do
		local oldest = table.remove(log.order, 1)
		forget(oldest)
		evicted[#evicted + 1] = oldest
	end
end

local fn ignored(message, channel)
	if not message or not message.author then
		return true
	end
	if setting("ignoreBots", true) and message.author.bot then
		return true
	end
	if setting("ignoreSelf", false) and message.author.id == current_user then
		return true
	end
	if id_listed("ignoreUsers", message.author.id) or id_listed("ignoreChannels", channel) then
		return true
	end
	return id_listed("ignoreGuilds", channel and astral.discord.channel_guild(channel))
end

local fn record_of(channel, id)
	return kept_messages.record(astral.discord.raw_message(channel, id), channel) or recent[id]?.record
end

local fn on_delete(channel, id)
	if ignored(message_of(channel, id), channel) then
		return false
	end
	track(id)
	log.deleted[id] = true
	log.messages[id] = record_of(channel, id)
	return true
end

local fn note_removed_attachments(data, message)
	if not setting("logDeletedAttachments", true) or type(data.attachments) != "table" then
		return false
	end
	local now = attachment_names(data.attachments)
	local removed = log.attachments[data.id] or {}
	local found = false
	for id, name in attachment_names(message?.attachments) do
		if not now[id] then
			removed[#removed + 1] = name
			found = true
		end
	end
	if found then
		track(data.id)
		log.attachments[data.id] = removed
	end
	return found
end

local fn on_update(data)
	local message = message_of(data.channel_id, data.id)
	if ignored(message, data.channel_id) then
		return false
	end
	local noted = note_removed_attachments(data, message)
	if recent[data.id] and type(data.attachments) == "table" then
		recent[data.id].attachments = data.attachments
	end
	if type(data.content) != "string" then
		return noted
	end
	local previous = message?.content
	if recent[data.id] then
		recent[data.id].content = data.content
		if recent[data.id].record then
			recent[data.id].record.content = data.content
		end
	end
	if type(previous) != "string" or previous == data.content then
		return noted
	end
	track(data.id)
	local edits = log.edits[data.id] or {}
	edits[#edits + 1] = { text = previous, at = astral.time.now_ms() }
	while #edits > MAXIMUM_EDITS do
		table.remove(edits, 1)
	end
	log.edits[data.id] = edits
	return true
end

local fn on_channel_delete(data)
	if not setting("logDeletedChannels", true) or type(data.id) != "string" or not data.guild_id then
		return
	end
	table.insert(deleted_channels, 1, {
		id = data.id,
		name = tostring(data.name or data.id),
		parent = data.parent_id,
		thread = data.type == 10 or data.type == 11 or data.type == 12,
		at = astral.time.now_ms(),
	})
	while #deleted_channels > MAXIMUM_CHANNELS do
		table.remove(deleted_channels)
	end
	astral.storage.set("deleted_channels", deleted_channels)
end

astral.events.on(astral.Event.Gateway, fn(event)
	local data = event.data
	if event.type == astral.DispatchType.Ready then
		current_user = type(data.user) == "table" and data.user.id or nil
		return nil
	end
	if event.type == astral.DispatchType.MessageCreate then
		remember_recent(data)
		return nil
	end
	if event.type == astral.DispatchType.ChannelDelete or event.type == astral.DispatchType.ThreadDelete then
		on_channel_delete(data)
		return nil
	end
	if event.type == astral.DispatchType.MessageUpdate then
		if setting("logEdits", true) and on_update(data) then
			save({ data.id })
			redraw(data.id)
			redraw_later(data.id)
		end
		return nil
	end
	if not setting("logDeletes", true) then
		return nil
	end
	if event.type == astral.DispatchType.MessageDelete then
		if dismissed[data.id] then
			dismissed[data.id] = nil
			return nil
		end
		if not on_delete(data.channel_id, data.id) then
			return nil
		end
		save({ data.id })
		redraw(data.id)
		return false
	end
	local ids = data.ids or {}
	local kept, logged = astral.json.array(), {}
	for _, id in ipairs(ids) do
		if on_delete(data.channel_id, id) then
			logged[#logged + 1] = id
		else
			kept[#kept + 1] = id
		end
	end
	if #kept == #ids then
		return nil
	end
	save(logged)
	for _, id in ipairs(logged) do
		redraw(id)
	end
	if #kept == 0 then
		return false
	end
	data.ids = kept
	return data
end, {
	astral.DispatchType.Ready,
	astral.DispatchType.MessageCreate,
	astral.DispatchType.MessageDelete,
	astral.DispatchType.MessageDeleteBulk,
	astral.DispatchType.MessageUpdate,
	astral.DispatchType.ChannelDelete,
	astral.DispatchType.ThreadDelete,
})

local fn edited_label()
	local custom = tostring(setting("editedText", "") or ""):match("^%s*(.-)%s*$")
	return custom != "" and ($" {custom}") or t("EDITED_SUFFIX")
end

local fn edit_text(entry)
	return type(entry) == "table" and tostring(entry.text or "") or tostring(entry or "")
end

local fn has_list(text)
	for line in tostring(text or ""):gmatch("[^\n]+") do
		if line:match("^%s*[-*+]%s+%S") or line:match("^%s*%d+[.)]%s+%S") then
			return true
		end
	end
	return false
end

local fn inline_history(edits, context)
	if not edits or not setting("inlineEdits", true) then
		return nil
	end
	for _, entry in ipairs(edits) do
		if has_list(edit_text(entry)) then
			return nil
		end
	end
	local latest = recent[context.message_id]
		or (context.channel_id and message_of(context.channel_id, context.message_id))
	return not has_list(latest?.content) and edits or nil
end

astral.ui.text_transform(fn(spans, context)
	local id = context.message_id
	local deleted = log.deleted[id]
	local edits = inline_history(log.edits[id], context)
	local attachments = log.attachments[id]
	if not deleted and not edits and not attachments then
		return nil
	end
	local out = {}
	for _, previous in ipairs(edits or {}) do
		out[#out + 1] = { text = edit_text(previous), color = EDITED, strike = true }
		out[#out + 1] = { text = $"{edited_label()}\n", color = EDITED, scale = 0.8 }
	end
	for _, span in ipairs(spans) do
		if deleted and setting("redText", true) and not span._raw then
			span.color = DELETED
		end
		out[#out + 1] = span
	end
	for _, name in ipairs(attachments or {}) do
		out[#out + 1] = { text = "\n" .. t("DELETED_ATTACHMENT_PREFIX") .. name, color = DELETED, scale = 0.9 }
	end
	if deleted and setting("deletedMarker", true) then
		out[#out + 1] = { text = "\n" .. t("MESSAGE_DELETED"), color = EDITED, scale = 0.8 }
	end
	return out
end)

astral.ui.patch("message-row", fn(node)
	if not node.message_id or not log.deleted[node.message_id] or not setting("deletedHighlight", false) then
		return nil
	end
	return { background = setting("highlightBackground", HIGHLIGHT) }
end)

astral.ui.insert("message-row", fn(node)
	if not node.message_id or not log.deleted[node.message_id] or not setting("deletedHighlight", false) then
		return nil
	end
	return {
		type = astral.InsertNodeType.View,
		absolute = true,
		position = astral.InsertPosition.Start,
		width = BAR_WIDTH,
		fill_height = true,
		background = setting("highlightBar", HIGHLIGHT_BAR),
	}
end)

local fn drop_from_order(id)
	for index, logged in ipairs(log.order) do
		if logged == id then
			table.remove(log.order, index)
			return
		end
	end
end

local fn dismiss(node)
	local id = node.message_id
	if not id or not log.deleted[id] then
		return
	end
	forget(id)
	drop_from_order(id)
	dismissed[id] = true
	save({ id })
	astral.gateway.dispatch(astral.DispatchType.MessageDelete, { id = id, channel_id = node.channel_id })
end

local fn clear_history(node)
	local id = node.message_id
	if not id then
		return
	end
	log.edits[id] = nil
	log.attachments[id] = nil
	if not is_logged(id) then
		drop_from_order(id)
	end
	save({ id })
	redraw(id)
end

local fn history_items(node)
	local items = {}
	for _, entry in ipairs(log.edits[node.message_id] or {}) do
		local at = type(entry) == "table" and entry.at
		local time = at and astral.time.iso(at, { local_time = true }) or "?"
		items[#items + 1] = { type = astral.SheetItemType.Heading, text = t("BEFORE_EDIT", { time = time }) }
		local text = edit_text(entry)
		items[#items + 1] = { type = astral.SheetItemType.Text, text = text != "" and text or t("EMPTY_MESSAGE") }
	end
	local current = astral.discord.message(node.channel_id, node.message_id)
	local text = current and tostring(current.content or "") or ""
	items[#items + 1] = { type = astral.SheetItemType.Heading, text = t("CURRENT_VERSION") }
	items[#items + 1] = { type = astral.SheetItemType.Text, text = text != "" and text or t("EMPTY_MESSAGE") }
	return items
end

local fn view_history(node)
	astral.ui.sheet({ title = t("HISTORY_TITLE"), expanded = true, items = history_items(node) }, fn() end)
end

astral.ui.message_action(t("DISMISS_MESSAGE"), dismiss, {
	icon = "res://ic_mana_trash",
	when = |node| -> node.message_id != nil and log.deleted[node.message_id] == true,
})

astral.ui.message_action(t("VIEW_EDIT_HISTORY"), view_history, {
	icon = "res://ic_mana_clock",
	when = |node| -> node.message_id != nil and log.edits[node.message_id] != nil,
})

astral.ui.message_action(t("CLEAR_MESSAGE_HISTORY"), clear_history, {
	icon = "res://ic_mana_trash",
	when = fn(node)
		return node.message_id != nil
			and not log.deleted[node.message_id]
			and (log.edits[node.message_id] != nil or log.attachments[node.message_id] != nil)
	end,
})

local fn count_form(count)
	local language = (astral.i18n.locale or ""):match("^%a+")
	local last, last_two = count % 10, count % 100
	if language == "ru" or language == "uk" or language == "hr" then
		if last == 1 and last_two != 11 then
			return "one"
		end
		return last >= 2 and last <= 4 and (last_two < 12 or last_two > 14) and "few" or "many"
	elseif language == "pl" and count != 1 then
		return last >= 2 and last <= 4 and (last_two < 12 or last_two > 14) and "few" or "many"
	elseif language == "cs" and count >= 2 and count <= 4 then
		return "few"
	elseif language == "ro" and (count == 0 or (last_two > 0 and last_two < 20 and count != 1)) then
		return "few"
	elseif language == "lt" then
		if last_two >= 11 and last_two <= 19 then
			return "other"
		end
		return last == 1 and "one" or (last >= 2 and "few" or "other")
	elseif (language == "fr" or language == "hi" or astral.i18n.locale == "pt-BR") and count == 0 then
		return "one"
	end
	return count == 1 and "one" or "other"
end

local fn cleared_text(count)
	return (
		t("LOG_CLEARED"):gsub("%b{}", fn(token)
			local forms = token:match("^{count, plural, (.*)}$")
			if not forms then
				return token
			end
			local options = {}
			for form, body in forms:gmatch("(%a+)%s+{([^}]+)}") do
				options[form] = body
			end
			return (options[count_form(count)] or options.other or ""):gsub("#", tostring(count))
		end)
	)
end

local fn clear_log()
	local count = #log.order
	log, evicted = empty_log(), {}
	log_store.clear()
	astral.ui.refresh()
	astral.ui.toast(cleared_text(count))
end

local fn deleted_records(channel)
	local records = {}
	for _, id in ipairs(log.order) do
		local record = log.deleted[id] and log.messages[id]
		if record and (not channel or record.channel_id == channel) then
			records[#records + 1] = record
		end
	end
	return records
end

astral.net.intercept({
	method = "GET",
	path = "^/api/v%d+/channels/%d+/messages$",
	response = fn(request, response)
		if response.status != 200 or not setting("logDeletes", true) then
			return nil
		end
		local records = deleted_records(request.path:match("/channels/(%d+)/"))
		local page = #records > 0 and astral.json.decode(response.body or "")
		if type(page) != "table" then
			return nil
		end
		local is_changed = kept_messages.restore(request.url, page, records, t("DELETED_ATTACHMENT_PREFIX"))
		return is_changed and { body = astral.json.encode(page) } or nil
	end,
})

local fn place_and_time(record)
	local sent = astral.time.iso((kept_messages.id_number(record.id) >> 22) + DISCORD_EPOCH_MS, { local_time = true })
	local channel = pickers.channel_name(record.channel_id)
	return channel != record.channel_id and $"{channel} · {sent}" or sent
end

local fn deleted_message_item(record)
	return {
		type = astral.SheetItemType.Column,
		spacing = 2,
		items = {
			{
				type = astral.SheetItemType.Text,
				text = record.author.global_name or record.author.username or record.author.id,
				bold = true,
			},
			{
				type = astral.SheetItemType.Text,
				text = place_and_time(record),
				size = 12,
				color = astral.SheetColor.Muted,
			},
			{
				type = astral.SheetItemType.Text,
				text = kept_messages.text(record, t("DELETED_ATTACHMENT_PREFIX")),
			},
		},
	}
end

local fn show_deleted_messages()
	local records = deleted_records()
	local items = {}
	for index = #records, math.max(1, #records - LISTED_MESSAGES + 1), -1 do
		items[#items + 1] = deleted_message_item(records[index])
	end
	if #items == 0 then
		items[1] = { type = astral.SheetItemType.Text, text = t("NO_DELETED_MESSAGES") }
	end
	local sheet
	sheet = astral.ui.sheet({
		title = t("DELETED_MESSAGES"),
		expanded = true,
		items = items,
		header = {
			{
				type = astral.SheetItemType.Buttons,
				buttons = {
					{ label = t("CLEAR_MESSAGE_LOG"), action = "clear", style = astral.ButtonStyle.Danger },
				},
			},
		},
	}, fn(action)
		if action == "clear" then
			clear_log()
			sheet:close()
		end
	end)
end

local fn channel_label(entry)
	if entry.thread and entry.parent then
		return t("DELETED_THREAD_IN", { channel = entry.parent })
	end
	return $"#{entry.name}"
end

local fn show_deleted_channels()
	local items = {
		{
			type = astral.SheetItemType.Text,
			text = t("DELETED_CHANNELS_DESCRIPTION"),
			size = 13,
			color = astral.SheetColor.Muted,
		},
	}
	if #deleted_channels == 0 then
		items[#items + 1] = { type = astral.SheetItemType.Text, text = t("NO_DELETED_CHANNELS") }
	end
	for _, entry in ipairs(deleted_channels) do
		items[#items + 1] = {
			type = astral.SheetItemType.Column,
			spacing = 2,
			items = {
				{
					type = astral.SheetItemType.Text,
					text = entry.thread and entry.name or channel_label(entry),
					bold = true,
				},
				{
					type = astral.SheetItemType.Text,
					text = (entry.thread and ($"{channel_label(entry)} · ") or "")
						.. t("DELETED_CHANNEL_AT", { time = astral.time.iso(entry.at, { local_time = true }) }),
					size = 12,
					color = astral.SheetColor.Muted,
				},
			},
		}
	end
	local sheet
	sheet = astral.ui.sheet({
		title = t("DELETED_CHANNELS"),
		expanded = true,
		items = items,
		header = {
			{
				type = astral.SheetItemType.Buttons,
				buttons = {
					{ label = t("CLEAR_DELETED_CHANNELS"), action = "clear", style = astral.ButtonStyle.Danger },
				},
			},
		},
	}, fn(action)
		if action == "clear" then
			deleted_channels = {}
			astral.storage.set("deleted_channels", deleted_channels)
			sheet:close()
		end
	end)
end

logging:button("deletedMessages", t("DELETED_MESSAGES"), show_deleted_messages)
logging:button("deletedChannels", t("DELETED_CHANNELS"), show_deleted_channels)
local manage = astral.settings.section(t("ABOUT_MESSAGE_LOGGER"))
manage:button("clearLog", t("CLEAR_MESSAGE_LOG"), clear_log)

astral.settings.on_change("persistLog", fn()
	if setting("persistLog", true) then
		save(log.order)
	else
		log_store.clear()
	end
end)

load()
