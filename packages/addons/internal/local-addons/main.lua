local t = astral.i18n.t
local fold = astral.i18n.fold

local GROUP = "local-addons"
local DAYS_AHEAD = 7
local LONGEST_DELAY = 7 * 24 * 60 * 60
local SETTLED_AFTER = 2000
local MINUTE = 60 * 1000
local REOPENED_AFTER = 5 * MINUTE
local DAY = 24 * 60 * MINUTE
local CHIME = {
	{ pitch = 76, time = 0 },
	{ pitch = 83, time = 120 },
}

local fn is_word_byte(byte)
	return byte and (byte >= 128 or string.char(byte):match("%w") != nil)
end

local fn find_word(text, word, from)
	local first, last = text:find(word, from, true)
	while first do
		local starts = not is_word_byte(text:byte(first - 1)) or not is_word_byte(word:byte(1))
		local ends = not is_word_byte(text:byte(last + 1)) or not is_word_byte(word:byte(-1))
		if starts and ends then
			return first, last
		end
		first, last = text:find(word, first + 1, true)
	end
	return nil
end

local fn replace_word(text, word, with)
	local lowered, wanted = text:lower(), word:lower()
	local parts, from = {}, 1
	local first, last = find_word(lowered, wanted, 1)
	while first do
		parts[#parts + 1] = text:sub(from, first - 1) .. with
		from = last + 1
		first, last = find_word(lowered, wanted, from)
	end
	parts[#parts + 1] = text:sub(from)
	return table.concat(parts)
end

local fn names_of(user_id)
	local user = astral.discord.user(user_id) ?? {}
	return { user.username, user.global_name, astral.discord.nickname(user_id) }
end

local fn is_person(user_id, person)
	local wanted = fold(person)
	for _, name in pairs(names_of(user_id)) do
		if find_word(fold(name), wanted, 1) then
			return true
		end
	end
	return false
end

local fn is_channel(channel_id, name)
	local found = astral.client.channel_name(channel_id)
	return found != nil and (fold(found):gsub("-", " ")) == (fold(name):gsub("-", " "))
end

local fn has_word(content, words)
	local lowered = fold(content)
	for words as word do
		if find_word(lowered, fold(word), 1) then
			return true
		end
	end
	return false
end

local fn mentions_me(message)
	local me = astral.discord.me()
	local content = message.content ?? ""
	return me != nil
		and (content:find($"<@{me}>", 1, true) != nil or content:find($"<@!{me}>", 1, true) != nil or message.referenced_author_id == me)
end

local fn matches(addon, message)
	if message.from_me then
		return false
	end
	if addon.place == "direct_messages" and not message.direct then
		return false
	end
	if addon.place == "servers" and message.direct then
		return false
	end
	if addon.place == "mentions_me" and not mentions_me(message) then
		return false
	end
	if addon.words and not has_word(message.content ?? "", addon.words) then
		return false
	end
	if addon.channel and not is_channel(message.channel_id, addon.channel) then
		return false
	end
	return not addon.person or is_person(message.author_id, addon.person)
end

local fn author_name(user_id)
	local user = astral.discord.user(user_id) ?? {}
	return astral.discord.nickname(user_id) ?? user.global_name ?? user.username ?? ""
end

local fn filled(text, values)
	return (text:gsub("{(%a+)}", values))
end

local fn values_of(message)
	return {
		message = message.content ?? "",
		name = author_name(message.author_id),
		channel = astral.client.channel_name(message.channel_id) ?? "",
	}
end

local fn perform(addon, title, body, target)
	for addon.actions as action do
		if action == "notify" then
			astral.ui.notify(title, body, {
				id = $"{addon.id}-now",
				group = GROUP,
				channel_id = target?.channel_id,
				message_id = target?.message_id,
			})
		elseif action == "banner" then
			astral.ui.toast(title, body)
		elseif action == "vibrate" then
			astral.ui.haptic("heavy")
		elseif action == "chime" then
			astral.audio.notes(CHIME)
		elseif action == "read_aloud" then
			astral.audio.speak(body != "" and target and $"{title}: {body}" or (body != "" and body or title))
		end
	end
end

local fn title_of(message, values)
	if message.direct or values.channel == "" then
		return values.name
	end
	return filled(t("IN_CHANNEL"), values)
end

local fn announce(addon, message)
	local values = values_of(message)
	local body = values.message != "" and values.message or t("PICTURE")
	perform(addon, title_of(message, values), body, message)
end

local fn hides(addon)
	return addon.actions[1] == "hide"
end

local fn watch_messages(addons)
	local hiding, telling = {}, {}
	for addons as addon do
		table.insert(hides(addon) and hiding or telling, addon)
	end

	local fn is_hidden(message)
		for hiding as addon do
			if matches(addon, message) then
				return true
			end
		end
		return false
	end

	astral.events.on(astral.Event.MessageFilter, fn(message)
		if is_hidden(message) then
			return true
		end
		if not message.edited then
			for telling as addon do
				if matches(addon, message) then
					announce(addon, message)
				end
			end
		end
		return false
	end)

	if #hiding > 0 then
		astral.ui.patch("message-row", fn(node)
			local message = node.channel_id and node.message_id and astral.discord.message(node.channel_id, node.message_id)
			if not message or not message.author then
				return nil
			end
			local is_mine = message.author.id == astral.discord.me()
			local shown = {
				content = message.content,
				author_id = message.author.id,
				channel_id = node.channel_id,
				direct = astral.discord.channel_guild(node.channel_id) == nil,
				from_me = is_mine,
			}
			return is_hidden(shown) and { hidden = true } or nil
		end)
	end
end

local CHANGES = {
	replace = |content, addon| -> replace_word(content, addon.find, addon.text ?? ""),
	add_before = |content, addon| -> $"{addon.text} {content}",
	add_after = |content, addon| -> $"{content} {addon.text}",
	uppercase = |content| -> astral.text.upper(content),
	lowercase = |content| -> astral.text.lower(content),
}

local fn change_sent(addons)
	astral.messages.transform(fn(content, context)
		if content == "" or context.operation == "edit" then
			return nil
		end
		local changed = content
		for addons as addon do
			for addon.actions as action do
				changed = CHANGES[action](changed, addon)
			end
		end
		return changed != content and changed or nil
	end)
end

local fn add_button(addon)
	astral.ui.message_action(addon.label, fn(node)
		local message = astral.discord.message(node.channel_id, node.message_id)
		if not message then
			return
		end
		local text = filled(addon.text, values_of({
			content = message.content,
			author_id = message.author?.id ?? node.author_id,
			channel_id = node.channel_id,
		}))
		if addon.actions[1] == "copy" then
			astral.ui.copy(text)
		else
			astral.audio.speak(text)
		end
	end, { icon = addon.actions[1] == "copy" and "res://ic_mana_copy" or "res://ic_mana_voice_normal" })
end

local fn greet(addons)
	local greeted_at
	local fn run()
		local now = astral.time.now_ms()
		if greeted_at and now - greeted_at < REOPENED_AFTER then
			return
		end
		greeted_at = now
		astral.time.after(SETTLED_AFTER, fn()
			for addons as addon do
				perform(addon, addon.text ?? addon.wish, "")
			end
		end)
	end
	astral.events.on(astral.Event.AppForeground, run)
	astral.events.on(astral.Event.AppBackground, fn()
		greeted_at = astral.time.now_ms()
	end)
	if not astral.state.opened then
		run()
	end
end

local fn next_time(addon, now)
	local hours, minutes = addon.time:match("^(%d+):(%d+)$")
	local parts = astral.time.parts(now)
	local at = astral.time.from_parts({
		year = parts.year,
		month = parts.month,
		day = parts.day,
		hour = math.tointeger(hours),
		minute = math.tointeger(minutes),
	})
	return at > now and at or astral.time.add(at, { days = 1 })
end

local fn schedule(addon)
	local now = astral.time.now_ms()
	local at = next_time(addon, now)

	if table.contains(addon.actions, "notify") then
		for day = 0, DAYS_AHEAD - 1 do
			local delay = (astral.time.add(at, { days = day }) - now) / 1000
			astral.ui.notify(addon.text, "", { id = $"{addon.id}-{day}", group = GROUP, delay = math.min(delay, LONGEST_DELAY) })
		end
	end

	local silent = table.clone(addon)
	silent.actions = {}
	for addon.actions as action do
		if action != "notify" then
			table.insert(silent.actions, action)
		end
	end
	local fn arm()
		local current = astral.time.now_ms()
		astral.time.after(math.min(next_time(addon, current) - current, DAY), fn()
			perform(silent, addon.text ?? addon.wish, "")
			arm()
		end)
	end
	if #silent.actions > 0 then
		arm()
	end
end

local sorted = { incoming = {}, outgoing = {}, button = {}, app_opens = {}, every_day = {} }
for astral.client.local_addons() as addon do
	table.insert(sorted[addon.kind], addon)
end

astral.ui.dismiss_notifications({ group = GROUP })

if #sorted.incoming > 0 then
	watch_messages(sorted.incoming)
end
if #sorted.outgoing > 0 then
	change_sent(sorted.outgoing)
end
if #sorted.app_opens > 0 then
	greet(sorted.app_opens)
end
for sorted.button as addon do
	add_button(addon)
end
if #sorted.every_day > 0 then
	astral.time.after(SETTLED_AFTER, fn()
		for sorted.every_day as addon do
			schedule(addon)
		end
	end)
end

astral.state.opened = true
