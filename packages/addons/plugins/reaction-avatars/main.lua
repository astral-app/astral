local FACES = 5
local MAX_ENTRIES = 512
local RETRY_AFTER_MS = 3000
local REFRESH_COOLDOWN_MS = 10000
local MAX_RATE_LIMIT_WAIT_MS = 10000
local TOO_MANY_REQUESTS = 429
local PARALLEL = 4

local entries = astral.cache.lru(MAX_ENTRIES)
local queue, queued = {}, {}
local active, paused = 0, false
local scheduled = {}

local fn avatar_url(user)
	return astral.discord.avatar_url(user, { size = 48 })
end

local fn encoded(text)
	return (text:gsub("[^%w]", |character| -> string.format("%%%02X", character:byte())))
end

local fn public_users(body)
	local ok, parsed = pcall(astral.json.decode, body or "")
	if not ok or type(parsed) != "table" then
		return nil
	end
	local users = {}
	for _, user in ipairs(parsed) do
		if type(user) == "table" and type(user.id) == "string" then
			users[#users + 1] =
				{ id = user.id, avatar = user.avatar, username = user.username, global_name = user.global_name }
			if #users == FACES then
				break
			end
		end
	end
	return #users > 0 and users or nil
end

local fn remember(key, entry)
	entries:set(key, entry)
end

local fn rate_limit_wait(body)
	local ok, parsed = pcall(astral.json.decode, body or "")
	local seconds = ok and type(parsed) == "table" and tonumber(parsed.retry_after) or 0
	return math.min(math.max(math.floor(seconds * 1000), 0), MAX_RATE_LIMIT_WAIT_MS)
end

local pump

local fn refresh_message(message_id)
	astral.ui.refresh({ message = message_id })
end

local fn refresh_message_later(message_id, delay)
	if scheduled[message_id] then
		return
	end
	scheduled[message_id] = true
	astral.time.after(delay, fn()
		scheduled[message_id] = nil
		refresh_message(message_id)
	end)
end

local fn finish(job, response)
	queued[job.key] = nil
	local users = response.ok and public_users(response.body) or nil
	local previous = entries:get(job.key)
	remember(job.key, {
		count = job.count,
		users = users or (previous?.users),
		fetched = astral.time.now_ms(),
		failed = users == nil and astral.time.now_ms() or nil,
	})
	if users then
		refresh_message(job.message_id)
	elseif (response.status or 0) == 0 then
		refresh_message_later(job.message_id, RETRY_AFTER_MS)
	end
	active -= 1
	local wait = response.status == TOO_MANY_REQUESTS and rate_limit_wait(response.body) or 0
	if wait > 0 and not paused then
		paused = true
		astral.time.after(wait, fn()
			paused = false
			pump()
		end)
		return
	end
	pump()
end

local fn start(job)
	active += 1
	local ok = pcall(fn()
		astral.discord.request({ path = job.path }, fn(response)
			finish(job, response)
		end)
	end)
	if not ok then
		finish(job, { ok = false, status = 0 })
	end
end

pump = fn()
	while not paused and active < PARALLEL and #queue > 0 do
		start(table.remove(queue))
	end
end

local fn lookup(node)
	if not node.channel_id or not node.message_id or not node.emoji or (node.count or 0) == 0 then
		return nil
	end
	local burst = node.burst and 1 or 0
	local key = table.concat({ node.channel_id, node.message_id, node.emoji, burst }, ":")
	local entry = entries:get(key)
	local now = astral.time.now_ms()
	local stale = not entry or entry.count != node.count
	local retry = entry?.failed and now - entry.failed >= RETRY_AFTER_MS
	local cooled = not entry or not entry.fetched or now - entry.fetched >= REFRESH_COOLDOWN_MS
	if stale and not cooled then
		refresh_message_later(node.message_id, REFRESH_COOLDOWN_MS - (now - entry.fetched))
	end
	if (stale and cooled or retry) and not queued[key] then
		queued[key] = true
		queue[#queue + 1] = {
			key = key,
			message_id = node.message_id,
			count = node.count,
			path = string.format(
				"/channels/%s/messages/%s/reactions/%s?limit=%d&type=%d",
				node.channel_id,
				node.message_id,
				encoded(node.emoji),
				FACES,
				burst
			),
		}
		pump()
	end
	return entry?.users
end

local FACE_SIZE = 16.2
local FACE_STEP = 4.5
local BADGE_FONT_SIZE = 7.2
local TRAILING_INSET = -2

local fn glyph(codepoints)
	local characters = {}
	for part in codepoints:gmatch("[^-]+") do
		local code = tonumber(part, 16)
		if not code then
			return nil
		end
		characters[#characters + 1] = utf8.char(code)
	end
	return table.concat(characters)
end

local fn parse_pill(key)
	local message_id, kind, category, value = key:match("^(%d+):(%a+):(%a+):(.+)$")
	if not message_id then
		return nil
	end
	local pill = { message_id = message_id, burst = kind == "burst" }
	if category == "unicode" then
		pill.name = glyph(value)
	else
		pill.id = value:match("(%d+)$")
	end
	return (pill.name or pill.id) and pill or nil
end

local fn find_reaction(message, pill)
	for _, reaction in ipairs(message?.reactions or {}) do
		if (pill.id and reaction.emoji_id == pill.id) or (not pill.id and reaction.emoji_name == pill.name) then
			return reaction
		end
	end
	return nil
end

local fn face(url, first)
	return {
		type = astral.InsertNodeType.Image,
		icon = url,
		width = FACE_SIZE,
		height = FACE_SIZE,
		radius = FACE_SIZE / 2,
		cover = true,
		fixed = true,
		margin = { first and 0 or FACE_STEP - FACE_SIZE, 0, 0, 0 },
	}
end

local fn badge(overflow)
	return {
		type = astral.InsertNodeType.View,
		background = 0xFF000000,
		width = FACE_SIZE,
		height = FACE_SIZE,
		radius = FACE_SIZE / 2,
		fixed = true,
		justify = astral.Justify.Center,
		align = astral.Align.Center,
		margin = { FACE_STEP - FACE_SIZE, 0, 0, 0 },
		children = {
			{
				type = astral.InsertNodeType.Text,
				text = $"+{overflow}",
				color = 0xFFFFFFFF,
				size = BADGE_FONT_SIZE,
				bold = true,
			},
		},
	}
end

astral.ui.insert("message.reaction:", fn(node)
	local pill = parse_pill(node.key or "")
	if not pill then
		return nil
	end
	local message = astral.discord.message(node.channel_id or "", pill.message_id)
	local reaction = find_reaction(message, pill)
	local count = reaction and (pill.burst and reaction.burst_count or reaction.count) or 0
	local emoji = pill.id and ((reaction?.emoji_name or "_") .. ":" .. pill.id) or pill.name
	local users = lookup({
		channel_id = node.channel_id,
		message_id = pill.message_id,
		emoji = emoji,
		burst = pill.burst,
		count = count,
	})
	if not users or #users == 0 then
		return nil
	end
	local faces = {}
	for index, user in ipairs(users) do
		faces[#faces + 1] = face(avatar_url(user), index == 1)
	end
	if count > #users and #users == FACES then
		faces[#faces + 1] = badge(count - #users)
	end
	return {
		type = astral.InsertNodeType.View,
		row = true,
		fixed = true,
		margin = { 0, 0, TRAILING_INSET, 0 },
		children = faces,
	}
end)

astral.events.on(astral.Event.Gateway, fn(event)
	refresh_message(event.data.message_id)
end, { astral.DispatchType.MessageReactionAdd, astral.DispatchType.MessageReactionRemove })
