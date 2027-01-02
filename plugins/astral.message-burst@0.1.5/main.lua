local STANDARD_LIMIT, NITRO_LIMIT = 2000, 4000
local NITRO = 2
local FIRST_BYTE, WIDE = "[^\x80-\xBF]", "[\xF0-\xF4]"
local t = astral.i18n.t
local settings = astral.settings.values

local section = astral.settings.section(t("BURST"))
astral.settings.number("window", t("WINDOW"), { min = 1, max = 60, step = 1, default = 3, subtitle = t("WINDOW_SUBTITLE"), section = t("BURST") })
section:switch("attachments", t("ATTACHMENTS"), false)
section:switch("space", t("SPACE"), false, t("SPACE_SUBTITLE"))

local me
local premium = 0
local latest = {}
local edits = {}

local fn count(text, set)
	return select(2, text:gsub(set, ""))
end

local fn fits(text)
	return count(text, FIRST_BYTE) + count(text, WIDE) <= (premium == NITRO and NITRO_LIMIT or STANDARD_LIMIT)
end

local fn remember_me(user)
	if type(user) != "table" or user.id == nil then
		return
	end
	me = user.id
	premium = tonumber(user.premium_type) or premium
end

local fn remember(message)
	if type(message) != "table" or not message.id or not message.channel_id then
		return
	end
	latest[message.channel_id] = {
		id = message.id,
		author = type(message.author) == "table" and message.author.id or nil,
		content = message.content or "",
		attachments = #(message.attachments or {}),
	}
end

local fn update(message)
	local last = type(message) == "table" and latest[message.channel_id]
	if last and last.id == message.id and type(message.content) == "string" then
		last.content = message.content
	end
end

local fn forget(data)
	local last = type(data) == "table" and latest[data.channel_id]
	if last and last.id == data.id then
		latest[data.channel_id] = nil
	end
end

astral.events.on(astral.Event.Gateway, fn(event)
	local data = event.data
	if event.type == astral.DispatchType.Ready then
		remember_me(type(data) == "table" and data.user)
	elseif event.type == astral.DispatchType.UserUpdate then
		remember_me(data)
	elseif event.type == astral.DispatchType.MessageCreate then
		remember(data)
	elseif event.type == astral.DispatchType.MessageUpdate then
		update(data)
	elseif event.type == astral.DispatchType.MessageDelete then
		forget(data)
	end
	return nil
end, {
	astral.DispatchType.Ready,
	astral.DispatchType.UserUpdate,
	astral.DispatchType.MessageCreate,
	astral.DispatchType.MessageUpdate,
	astral.DispatchType.MessageDelete,
})

local fn plain(body)
	return type(body) == "table"
		and type(body.content) == "string"
		and body.content != ""
		and body.message_reference == nil
		and body.sticker_ids == nil
		and body.poll == nil
		and #(body.attachments or {}) == 0
end

local fn mergeable(last, now)
	me = me or astral.discord.me()
	if not last or not me or last.author != me then
		return false
	end
	if last.attachments > 0 and not settings.attachments then
		return false
	end
	local window = (tonumber(settings.window) or 3) * 1000
	return now - astral.snowflake.timestamp(last.id) <= window
end

local fn merged(last, content)
	return last.content .. (settings.space and " " or "\n") .. content
end

local edit_next

local fn give_back(channel)
	local waiting = edits[channel]
	edits[channel] = nil
	for _, piece in ipairs(waiting or {}) do
		astral.net.release(piece.request)
	end
end

local fn answer(piece, edited)
	edited.nonce = piece.nonce
	astral.net.respond(piece.request, {
		status = 200,
		headers = { ["content-type"] = "application/json" },
		body = astral.json.encode(edited),
	})
end

fn edit_next(channel)
	local waiting = edits[channel]
	local piece = waiting and waiting[1]
	if not piece then
		edits[channel] = nil
		return
	end
	local last = piece.last
	local content = merged(last, piece.content)
	if latest[channel] != last or not fits(content) then
		give_back(channel)
		return
	end
	astral.discord.request({
		method = "PATCH",
		path = $"/channels/{channel}/messages/{last.id}",
		body = { content = content },
	}, fn(response)
		local edited = response.ok and astral.json.decode(response.body or "")
		if type(edited) != "table" then
			astral.log($"Failed to merge into message {last.id}:", response.status, response.error)
			give_back(channel)
			return
		end
		last.content = content
		table.remove(waiting, 1)
		answer(piece, edited)
		edit_next(channel)
	end)
end

local fn burst(request)
	local channel = request.path:match("/channels/(%d+)/messages$")
	local body = astral.json.decode(request.body or "")
	local last = channel and latest[channel]
	if not plain(body) or not mergeable(last, astral.time.now_ms()) then
		return nil
	end
	local waiting = edits[channel]
	if not waiting and not fits(merged(last, body.content)) then
		return nil
	end
	waiting = waiting or {}
	edits[channel] = waiting
	waiting[#waiting + 1] = { request = request.id, content = body.content, nonce = body.nonce, last = last }
	if #waiting == 1 then
		edit_next(channel)
	end
	return astral.net.HOLD
end

astral.net.intercept({ method = "POST", path = "^/api/v%d+/channels/%d+/messages$", request = burst })
