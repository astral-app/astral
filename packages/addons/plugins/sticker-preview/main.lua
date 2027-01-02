local OPTIMISTIC_ROW_DELAYS_MS = { 150, 1000, 3000 }
local PREVIEW_SIZE = 80
local PREVIEW_LIFT = 64
local STICKER_SIZE = 76
local FRAME_RADIUS = 12
local STICKER_RADIUS = 8
local FRAME_BACKGROUND = "#2B2D31"
local FRAME_BORDER = 0x14FFFFFF
local MEDIA = "https://media.discordapp.net/stickers/"
local SEND_ACTION = "send"
local REMOVE_ACTION = "remove."
local FORMAT_APNG, FORMAT_LOTTIE, FORMAT_GIF = 2, 3, 4

local formats = {}

local fn redraw()
	astral.ui.refresh({ element = { "composer", "composer.expressions", "composer-floating", "Record Voice Message" } })
end

local staged = {}
local sending = {}
local direct_nonces = {}
local retries = {}
local sequence = 0
local pending = {}

local fn learn_format(id)
	if formats[id] != nil then
		return
	end
	formats[id] = false
	pcall(fn()
		astral.discord.request({ path = $"/stickers/{id}" }, fn(response)
			local ok, sticker = pcall(astral.json.decode, response?.ok and response.body or "")
			formats[id] = ok and type(sticker) == "table" and math.tointeger(sticker.format_type) or false
			redraw()
		end)
	end)
end

local fn sticker_node(id)
	learn_format(id)
	local format = formats[id]
	local node = { width = STICKER_SIZE, height = STICKER_SIZE, radius = STICKER_RADIUS, fixed = true }
	if format == FORMAT_LOTTIE then
		node.type = astral.InsertNodeType.Lottie
		node.uri = $"{MEDIA}{id}.json"
		return node
	end
	node.type = astral.InsertNodeType.Image
	if format == FORMAT_GIF then
		node.icon = $"{MEDIA}{id}.gif?size=160"
		node.animated = true
	elseif format == FORMAT_APNG then
		node.icon = $"{MEDIA}{id}.png?size=160"
		node.animated = true
	else
		node.icon = $"{MEDIA}{id}.webp?size=160&quality=lossless"
	end
	return node
end

local fn stickers_in(channel_id)
	staged[channel_id] = staged[channel_id] or {}
	return staged[channel_id]
end

local fn stage(channel_id, sticker_ids)
	local stickers = stickers_in(channel_id)
	for _, id in ipairs(sticker_ids) do
		local known = false
		for _position, existing in ipairs(stickers) do
			known = known or existing == id
		end
		if not known then
			stickers[#stickers + 1] = id
		end
	end
	redraw()
end

local fn unstage(channel_id, index)
	local stickers = stickers_in(channel_id)
	table.remove(stickers, index)
	redraw()
end

local fn cancel_picker_send(message, channel_id)
	local nonce = type(message.nonce) == "string" and message.nonce
		or (math.type(message.nonce) == "integer" and tostring(message.nonce) or nil)
	if nonce then
		for _, delay in ipairs(OPTIMISTIC_ROW_DELAYS_MS) do
			astral.time.after(delay, fn()
				astral.gateway.dispatch(astral.DispatchType.MessageDelete, { id = nonce, channel_id = channel_id })
			end)
		end
	end
	return { status = 204 }
end

local fn attach_staged(request, message, channel_id)
	local stickers = stickers_in(channel_id)
	if #stickers == 0 then
		return nil
	end
	local ids = astral.json.array()
	for _, id in ipairs(type(message.sticker_ids) == "table" and message.sticker_ids or {}) do
		ids[#ids + 1] = id
	end
	for _, id in ipairs(stickers) do
		ids[#ids + 1] = id
	end
	message.sticker_ids = ids
	pending[request.id] = { channel_id = channel_id, stickers = stickers }
	staged[channel_id] = {}
	redraw()
	return { body = astral.json.encode(message) }
end

astral.events.on(astral.Event.StickerPick, fn(pick)
	if astral.ui.composer_replying() then
		return false
	end
	stage(pick.channel_id, { pick.sticker_id })
	pcall(astral.ui.focus_composer)
	return true
end)

astral.net.intercept({
	method = "POST",
	path = "^/api/v%d+/channels/%d+/messages$",
	request = fn(request)
		local channel_id = request.path:match("/channels/(%d+)/messages")
		local message = astral.json.decode(request.body or "")
		if not channel_id or type(message) != "table" then
			return nil
		end
		if direct_nonces[message.nonce] then
			return nil
		end
		if type(message.message_reference) == "table" then
			return nil
		end
		if type(message.sticker_ids) == "table" and #message.sticker_ids > 0 then
			stage(channel_id, message.sticker_ids)
			return cancel_picker_send(message, channel_id)
		end
		return attach_staged(request, message, channel_id)
	end,
	response = fn(request, response)
		local sent = pending[request.id]
		pending[request.id] = nil
		if sent and ((response.status or 0) < 200 or response.status >= 300) then
			stage(sent.channel_id, sent.stickers)
		end
		return nil
	end,
})

local fn show_staged_send(channel_id)
	local stickers = channel_id and staged[channel_id]
	return stickers and #stickers > 0 and astral.ui.can_send_staged()
end

local fn next_nonce()
	sequence = (sequence + 1) % 4096
	return tostring(((astral.time.now_ms() - 1420070400000) << 22) | sequence)
end

local fn send_stickers(channel_id)
	if not show_staged_send(channel_id) or sending[channel_id] then
		return
	end
	local stickers = staged[channel_id]
	local ids = astral.json.array()
	for index, id in ipairs(stickers) do
		ids[index] = id
	end
	local key = table.concat(ids, ",")
	local retry = retries[channel_id]
	local nonce = next_nonce()
	if retry and retry.key == key then
		nonce = retry.nonce
	end
	direct_nonces[nonce], sending[channel_id] = true, true
	staged[channel_id] = {}
	redraw()
	local fn finished(response)
		direct_nonces[nonce], sending[channel_id] = nil, nil
		if not response or not response.ok then
			retries[channel_id] = { key = key, nonce = nonce }
			stage(channel_id, stickers)
			astral.ui.toast(astral.i18n.t("STICKER_SEND_FAILED"))
		else
			retries[channel_id] = nil
			redraw()
		end
	end
	local ok = pcall(fn()
		local body = { content = "", sticker_ids = ids, nonce = nonce, enforce_nonce = true }
		astral.discord.request({
			method = "POST",
			path = $"/channels/{channel_id}/messages",
			body = body,
		}, finished)
	end)
	if not ok then
		finished()
	end
end

astral.ui.patch("Record Voice Message", fn(node)
	if show_staged_send(node.channel_id) then
		return { hidden = true }
	end
end)

astral.ui.insert({ id = "composer.expressions", path = "^" }, fn(node)
	if not show_staged_send(node.channel_id) then
		return nil
	end
	return {
		type = astral.InsertNodeType.View,
		text = astral.i18n.t("SEND_STICKER"),
		width = 36,
		height = 36,
		radius = 8,
		fixed = true,
		row = true,
		justify = astral.Justify.Center,
		align = astral.Align.Center,
		background = 0xFF5865F2,
		action = SEND_ACTION,
		children = {
			{
				type = astral.InsertNodeType.Image,
				icon = "res://ic_mana_send_message",
				width = 20,
				height = 20,
				color = 0xFFFFFFFF,
			},
		},
	}
end, fn(node, action)
	if node.channel_id and action == SEND_ACTION then
		send_stickers(node.channel_id)
	end
end)

astral.ui.insert({ id = "composer-floating" }, fn(node)
	local stickers = node.channel_id and staged[node.channel_id] or nil
	if not stickers or #stickers == 0 then
		return nil
	end
	local previews = {}
	for index, id in ipairs(stickers) do
		previews[#previews + 1] = {
			type = astral.InsertNodeType.View,
			text = astral.i18n.t("REMOVE_STICKER_PREVIEW"),
			background = FRAME_BORDER,
			radius = FRAME_RADIUS,
			padding = 1,
			width = PREVIEW_SIZE,
			height = PREVIEW_SIZE,
			fixed = true,
			margin = { 8, 0, 0, 0 },
			action = $"{REMOVE_ACTION}{index}",
			children = {
				{
					type = astral.InsertNodeType.View,
					background = FRAME_BACKGROUND,
					radius = FRAME_RADIUS - 1,
					fill = true,
					fill_height = true,
					justify = astral.Justify.Center,
					align = astral.Align.Center,
					children = { sticker_node(id) },
				},
			},
		}
	end
	return {
		type = astral.InsertNodeType.View,
		row = true,
		fill = true,
		justify = astral.Justify.End,
		absolute = true,
		padding = { 16, 0, 16, 0 },
		margin = { 0, -PREVIEW_LIFT, 0, 0 },
		position = astral.InsertPosition.Start,
		children = previews,
	}
end, fn(node, action)
	local index = math.tointeger(tonumber(action:sub(#REMOVE_ACTION + 1)))
	if index and node.channel_id then
		unstage(node.channel_id, index)
	end
end)
