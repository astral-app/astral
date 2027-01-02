local t = astral.i18n.t
local HISTORY = "^/api/v%d+/channels/%d+/messages$"
local REDRAWN = "astral_validuser"
local MAX_TRACKED = 200
local FAIL_COOLDOWN = 60

local fn now_secs()
	return astral.time.now_ms() // 1000
end

astral.settings.switch("autoResolve", t("AUTO_RESOLVE"), true, { subtitle = t("AUTO_RESOLVE_SUBTITLE") })

local resolved = astral.cache.lru(512)
local pending = {}
local failed_until = {}
local tracked = {}
local tracked_order = {}
local global_retry_at = 0
local in_flight = false
local queue = {}
local queued = {}

local fn is_known_user(user, id)
	if type(user) ~= "table" or user.id ~= id then
		return false
	end
	local username = user.username
	return type(username) == "string"
		and username ~= ""
		and username ~= "Unknown User"
		and username ~= "unknownuser"
		and username ~= "unknown-user"
		and not user.isUnknown
end

local fn is_unknown_mention_text(text)
	if type(text) ~= "string" then
		return false
	end
	local lower = text:lower()
	return lower == "@unknown-user" or lower == "@unknown user" or lower == "@invalid-user"
end

local fn user_label(user, id)
	if not is_known_user(user, id) then
		return nil
	end
	local name = type(user.global_name) == "string" and user.global_name ~= "" and user.global_name or user.username
	return t("RESULT", { name = name, username = user.username })
end

local fn clone_user(user)
	local out = {
		id = user.id,
		username = user.username,
		discriminator = type(user.discriminator) == "string" and user.discriminator or "0",
	}
	if type(user.global_name) == "string" and user.global_name ~= "" then
		out.global_name = user.global_name
	end
	if type(user.avatar) == "string" and user.avatar ~= "" then
		out.avatar = user.avatar
	end
	if type(user.bot) == "boolean" then
		out.bot = user.bot
	end
	return out
end

local fn clone_mentions(mentions)
	local out = {}
	if type(mentions) ~= "table" then
		return out
	end
	for _, entry in ipairs(mentions) do
		if type(entry) == "table" and type(entry.id) == "string" then
			out[#out + 1] = entry
		end
	end
	return out
end

local fn collect_ids_from_text(text, ids, seen)
	if type(text) ~= "string" or not text:find("<@", 1, true) then
		return
	end
	for id in text:gmatch("<@!?(%d+)>") do
		if #id >= 16 and #id <= 22 and not seen[id] then
			seen[id] = true
			ids[#ids + 1] = id
		end
	end
end

local fn collect_ids_from_value(value, ids, seen, depth)
	if depth > 8 then
		return
	end
	local kind = type(value)
	if kind == "string" then
		collect_ids_from_text(value, ids, seen)
	elseif kind == "table" then
		for _, item in pairs(value) do
			collect_ids_from_value(item, ids, seen, depth + 1)
		end
	end
end

local fn mention_ids_in_message(message)
	local ids = {}
	local seen = {}
	if type(message) ~= "table" then
		return ids
	end
	collect_ids_from_text(message.content, ids, seen)
	if type(message.embeds) == "table" then
		collect_ids_from_value(message.embeds, ids, seen, 0)
	end
	if type(message.components) == "table" then
		collect_ids_from_value(message.components, ids, seen, 0)
	end
	return ids
end

local fn has_known_mention(mentions, id)
	if type(mentions) ~= "table" then
		return false
	end
	for _, entry in ipairs(mentions) do
		if is_known_user(entry, id) then
			return true
		end
	end
	return false
end

local fn upsert_mention(mentions, user)
	for i, entry in ipairs(mentions) do
		if type(entry) == "table" and entry.id == user.id then
			if is_known_user(entry, user.id) then
				return false
			end
			mentions[i] = clone_user(user)
			return true
		end
	end
	mentions[#mentions + 1] = clone_user(user)
	return true
end

local fn cached_user(id)
	local known = resolved:get(id)
	if is_known_user(known, id) then
		return known
	end
	local discord_user = astral.discord.user(id)
	if is_known_user(discord_user, id) then
		local user = clone_user(discord_user)
		resolved:set(id, user)
		return user
	end
	return nil
end

local fn build_message_update(message_id, channel_id, content, mentions)
	local safe_mentions = clone_mentions(mentions)
	local payload = {
		id = message_id,
		channel_id = channel_id,
		[REDRAWN] = true,
	}
	if #safe_mentions > 0 then
		payload.mentions = safe_mentions
	end
	if type(content) == "string" then
		payload.content = content
	end
	return payload
end

local fn remember_message(message, missing_ids)
	if type(message) ~= "table" or type(message.id) ~= "string" or type(message.channel_id) ~= "string" then
		return
	end
	if not tracked[message.id] then
		tracked_order[#tracked_order + 1] = message.id
		if #tracked_order > MAX_TRACKED then
			local oldest = table.remove(tracked_order, 1)
			if oldest then
				tracked[oldest] = nil
			end
		end
	end
	local waiting = {}
	for _, id in ipairs(missing_ids) do
		waiting[id] = true
	end
	tracked[message.id] = {
		channel_id = message.channel_id,
		content = message.content,
		embeds = type(message.embeds) == "table" and #message.embeds > 0 and message.embeds or nil,
		components = type(message.components) == "table" and #message.components > 0 and message.components or nil,
		mentions = clone_mentions(message.mentions),
		waiting = waiting,
	}
end

local fn redraw_messages_for(user)
	for message_id, entry in pairs(tracked) do
		if entry.waiting[user.id] then
			entry.waiting[user.id] = nil
			if upsert_mention(entry.mentions, user) then
				astral.gateway.dispatch(
					astral.DispatchType.MessageUpdate,
					build_message_update(message_id, entry.channel_id, entry.content, entry.mentions)
				)
			end
			if next(entry.waiting) == nil then
				tracked[message_id] = nil
			end
		end
	end
end

local fn pump_queue()
	if in_flight then
		return
	end
	local now = now_secs()
	if now < global_retry_at then
		return
	end
	local id = table.remove(queue, 1)
	if not id then
		return
	end
	queued[id] = nil
	local known = cached_user(id)
	if known then
		local callbacks = pending[id]
		pending[id] = nil
		astral.gateway.dispatch(astral.DispatchType.UserUpdate, known)
		redraw_messages_for(known)
		if callbacks then
			for _, cb in ipairs(callbacks) do
				cb(known, nil)
			end
		end
		pump_queue()
		return
	end
	in_flight = true
	astral.discord.request({ method = "GET", path = "/users/" .. id }, fn(response)
		in_flight = false
		local body = type(response) == "table" and astral.json.decode(response.body or "") or nil
		local user = nil
		local err
		if type(response) == "table" and response.status == 429 then
			local wait = type(body) == "table" and tonumber(body.retry_after) or 60
			global_retry_at = now_secs() + math.ceil(math.max(wait or 60, 1))
			err = "COOLDOWN"
		elseif type(response) == "table" and response.ok and is_known_user(body, id) then
			user = clone_user(body)
			resolved:set(id, user)
			failed_until[id] = nil
			astral.gateway.dispatch(astral.DispatchType.UserUpdate, user)
			redraw_messages_for(user)
		else
			err = "FAILED"
			failed_until[id] = now_secs() + FAIL_COOLDOWN
		end
		local callbacks = pending[id]
		pending[id] = nil
		if callbacks then
			for _, cb in ipairs(callbacks) do
				cb(user, err)
			end
		end
		pump_queue()
	end)
end

local fn enqueue_resolve(id, on_done)
	local known = cached_user(id)
	if known then
		if on_done then
			on_done(known, nil)
		end
		return true
	end
	local now = now_secs()
	if now < global_retry_at then
		if on_done then
			on_done(nil, "COOLDOWN")
		end
		return false
	end
	if not on_done and now < (failed_until[id] or 0) then
		return false
	end
	if on_done then
		pending[id] = pending[id] or {}
		pending[id][#pending[id] + 1] = on_done
	end
	if not queued[id] then
		queued[id] = true
		queue[#queue + 1] = id
	end
	pump_queue()
	return true
end

local fn process_message(message)
	if not astral.settings.get("autoResolve", true) then
		return false
	end
	if type(message) ~= "table" or message[REDRAWN] then
		return false
	end
	local ids = mention_ids_in_message(message)
	if #ids == 0 then
		return false
	end
	local mentions = clone_mentions(message.mentions)
	local changed = false
	local missing = {}
	for _, id in ipairs(ids) do
		if not has_known_mention(mentions, id) then
			local known = cached_user(id)
			if known then
				changed = upsert_mention(mentions, known) or changed
			else
				missing[#missing + 1] = id
			end
		end
	end
	if changed and type(message.id) == "string" and type(message.channel_id) == "string" then
		astral.gateway.dispatch(
			astral.DispatchType.MessageUpdate,
			build_message_update(message.id, message.channel_id, message.content, mentions)
		)
	end
	if #missing > 0 then
		message.mentions = mentions
		remember_message(message, missing)
		for _, id in ipairs(missing) do
			enqueue_resolve(id)
		end
	end
	return changed
end

local HISTORY_BATCH = 20

local fn process_history(messages, from)
	local last = math.min(from + HISTORY_BATCH - 1, #messages)
	for index = from, last do
		process_message(messages[index])
	end
	if last < #messages then
		astral.time.after(0, || -> process_history(messages, last + 1))
	end
end

local fn process_history_body(body)
	local messages = astral.json.decode(body)
	if type(messages) == "table" then
		process_history(messages, 1)
	end
end

astral.net.intercept({
	method = "GET",
	path = HISTORY,
	response = fn(_request, response)
		if type(response) ~= "table" or response.status ~= 200 or type(response.body) ~= "string" then
			return nil
		end
		if response.body:find("<@", 1, true) then
			local body = response.body
			astral.time.after(0, || -> process_history_body(body))
		end
		return nil
	end,
})

astral.events.on(astral.Event.Gateway, fn(event)
	if type(event) ~= "table" or type(event.data) ~= "table" then
		return
	end
	process_message(event.data)
end, { astral.DispatchType.MessageCreate, astral.DispatchType.MessageUpdate })

local visible_checked = {}

local fn inspect_visible_message(channel_id, message_id)
	if type(channel_id) ~= "string" or type(message_id) ~= "string" or visible_checked[message_id] then
		return
	end
	visible_checked[message_id] = true
	local raw = astral.discord.raw_message(channel_id, message_id)
	if type(raw) == "table" then
		process_message(raw)
	end
end

astral.ui.patch({ id = "message.author:" }, fn(target)
	if type(target) == "table" then
		inspect_visible_message(target.channel_id, target.message_id)
	end
	return nil
end)

local styled_checked = {}

astral.ui.style_text(fn(node)
	if type(node) ~= "table" or node.kind ~= astral.TextKind.Mention then
		return nil
	end
	if not is_unknown_mention_text(node.text) then
		return nil
	end
	local msg = type(node.message) == "function" and node:message() or nil
	if type(msg) ~= "table" or type(msg.id) ~= "string" or type(msg.channel_id) ~= "string" then
		return nil
	end
	if styled_checked[msg.id] then
		return nil
	end
	styled_checked[msg.id] = true
	local raw = astral.discord.raw_message(msg.channel_id, msg.id)
	if type(raw) == "table" then
		process_message(raw)
	end
	return nil
end)

astral.commands.register({
	name = "resolveuser",
	description = t("DESCRIPTION"),
	options = {
		{ name = "id", description = t("OPTION"), type = astral.OptionType.String, required = true },
	},
	execute = fn(args, context)
		local id = type(args.id) == "string" and args.id:match("^%s*(%d+)%s*$")
		if not id or #id < 16 or #id > 22 then
			return t("INVALID")
		end
		local known = cached_user(id)
		if known then
			astral.gateway.dispatch(astral.DispatchType.UserUpdate, known)
			redraw_messages_for(known)
			return user_label(known, id)
		elseif now_secs() < global_retry_at then
			return t("COOLDOWN")
		elseif pending[id] then
			return t("BUSY")
		end
		enqueue_resolve(id, fn(user, err)
			local text = user and user_label(user, id) or t(err or "FAILED")
			astral.messages.send_local(context.channel_id, text)
		end)
	end,
})
