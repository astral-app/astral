local EPHEMERAL = 1 << 6
local REPLY = 19
local DEFAULT = 0
local DISCORD_EPOCH_MS = 1420070400000
local USUAL_PAGE = 50
local AUTHOR_FIELDS = { "id", "username", "global_name", "discriminator", "avatar", "bot" }

local kept_messages = {}

fn kept_messages.id_number(id)
	return math.tointeger(tonumber(id or "")) or 0
end

local fn timestamp_of(id)
	local time = astral.time.iso((kept_messages.id_number(id) >> 22) + DISCORD_EPOCH_MS)
	return (time:gsub(" UTC$", ":00+00:00"):gsub(" ", "T"))
end

local fn file_names(message)
	local names = {}
	for _, file in ipairs(type(message.attachments) == "table" and message.attachments or {}) do
		names[#names + 1] = type(file) == "table" and tostring(file.filename or file.id) or nil
	end
	return names
end

local fn array_of(list)
	return astral.json.array(type(list) == "table" and list or {})
end

fn kept_messages.record(message, channel)
	if type(message) != "table" or type(message.author) != "table" or not message.author.id then
		return nil
	end
	if (tonumber(message.flags) or 0) & EPHEMERAL != 0 then
		return nil
	end
	local content = type(message.content) == "string" and message.content or ""
	local files = file_names(message)
	if content == "" and #files == 0 then
		return nil
	end
	local author = {}
	for _, field in ipairs(AUTHOR_FIELDS) do
		author[field] = message.author[field]
	end
	local reply = message.type == REPLY and type(message.message_reference) == "table" and message.message_reference or nil
	return {
		id = message.id,
		channel_id = channel,
		content = content,
		timestamp = type(message.timestamp) == "string" and message.timestamp or timestamp_of(message.id),
		author = author,
		files = #files > 0 and files or nil,
		mentions = array_of(message.mentions),
		mention_roles = array_of(message.mention_roles),
		message_reference = reply,
	}
end

fn kept_messages.text(record, file_prefix)
	local lines = record.content != "" and { record.content } or {}
	for _, name in ipairs(record.files or {}) do
		lines[#lines + 1] = file_prefix .. name
	end
	return table.concat(lines, "\n")
end

local fn as_message(record, file_prefix)
	return {
		id = record.id,
		channel_id = record.channel_id,
		type = record.message_reference and REPLY or DEFAULT,
		content = kept_messages.text(record, file_prefix),
		timestamp = record.timestamp,
		author = record.author,
		mentions = array_of(record.mentions),
		mention_roles = array_of(record.mention_roles),
		message_reference = record.message_reference,
		attachments = astral.json.array(),
		embeds = astral.json.array(),
		flags = 0,
		pinned = false,
		tts = false,
		mention_everyone = false,
	}
end

local fn query_number(url, name)
	return tonumber(url:match($"[?&]{name}=(%d+)"))
end

local fn covered(url, page)
	local newest = kept_messages.id_number(page[1]?.id)
	local oldest = kept_messages.id_number(page[#page]?.id)
	if query_number(url, "around") then
		return oldest, newest
	end
	local is_full = #page >= (query_number(url, "limit") or USUAL_PAGE)
	local after = query_number(url, "after")
	if after then
		return math.tointeger(after), is_full and newest or math.maxinteger
	end
	local before = query_number(url, "before")
	return is_full and oldest or 0, before and math.tointeger(before) or math.maxinteger
end

fn kept_messages.restore(url, page, records, file_prefix)
	local oldest, newest = covered(url, page)
	local present = {}
	for _, message in ipairs(page) do
		present[message.id] = true
	end
	local restored = 0
	for _, record in ipairs(records) do
		local id = kept_messages.id_number(record.id)
		if id > oldest and id < newest and not present[record.id] then
			page[#page + 1] = as_message(record, file_prefix)
			restored += 1
		end
	end
	if restored > 0 then
		table.sort(page, |left, right| -> kept_messages.id_number(left.id) > kept_messages.id_number(right.id))
	end
	return restored > 0
end

return kept_messages
