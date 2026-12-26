local STANDARD_LIMIT, NITRO_LIMIT = 2000, 4000
local NITRO = 2
local SLOWMODE_BUFFER_MS = 250
local WIDE = "[\xF0-\xF4]"
local FIRST_BYTE = "[^\x80-\xBF]"
local UNPACKED = 4000
local MOST_UNSENT = 20
local t = astral.i18n.t
local settings = astral.settings.values
local Permission = astral.Permission

local section = astral.settings.section(t("SPLITTING"))
section:choice("mode", t("MODE"), {
	astral.settings.option("newlines", t("MODE_NEWLINES")),
	astral.settings.option("spaces", t("MODE_SPACES")),
	astral.settings.option("characters", t("MODE_CHARACTERS")),
}, "newlines")
astral.settings.number("delay", t("DELAY"), { min = 1, max = 10, step = 1, default = 1, subtitle = t("DELAY_SUBTITLE"), section = t("SPLITTING") })
astral.settings.number("maxParts", t("MAX_PARTS"), { min = 2, max = 20, step = 1, default = 5, subtitle = t("MAX_PARTS_SUBTITLE"), section = t("SPLITTING") })

local premium = tonumber(astral.storage.get("premium_type")) or 0

astral.events.on(astral.Event.Gateway, fn(event)
	local user = type(event.data) == "table" and (event.type == astral.DispatchType.Ready and event.data.user or event.data) or nil
	if type(user) == "table" and user.premium_type != nil and (event.type == astral.DispatchType.Ready or user.id == astral.discord.me()) then
		premium = tonumber(user.premium_type) or 0
		astral.storage.set("premium_type", premium)
	end
	return nil
end, { astral.DispatchType.Ready, astral.DispatchType.UserUpdate })

local fn limit()
	return premium == NITRO and NITRO_LIMIT or STANDARD_LIMIT
end

local fn count(text, set)
	return select(2, text:gsub(set, ""))
end

local fn length(text)
	return count(text, FIRST_BYTE) + count(text, WIDE)
end

local fn codepoints(text)
	local points, from = {}, 1
	while from do
		local following = text:find(FIRST_BYTE, from + UNPACKED)
		local found = { utf8.codepoint(text, from, (following or #text + 1) - 1) }
		table.move(found, 1, #found, #points + 1, points)
		from = following
	end
	return points
end

local fn unit_totals(text, points)
	if not text:find(WIDE) then
		return nil
	end
	local totals, total = {}, 0
	for index = 1, #points do
		total += points[index] > 0xFFFF and 2 or 1
		totals[index] = total
	end
	return totals
end

local fn units_up_to(totals, index)
	return totals and (totals[index] or 0) or index
end

local fn last_fitting(totals, final, first, room)
	local most = units_up_to(totals, first - 1) + room
	local low, high = first, final
	while low < high do
		local middle = (low + high + 1) // 2
		if units_up_to(totals, middle) <= most then
			low = middle
		else
			high = middle - 1
		end
	end
	return low
end

local SEPARATORS = {
	newlines = { "\n\n", "\n", "%. ", " " },
	spaces = { " " },
}
local FENCE_ROOM = 4
local NEWLINE, SPACE, TAB, RETURN = 10, 32, 9, 13

local fn boundary_after(points, first, last, mode)
	local separators = SEPARATORS[mode]
	if not separators then
		return last
	end
	local floor = first + (last - first) // 2
	local later_half = utf8.char(table.unpack(points, floor, last))
	for _, separator in ipairs(separators) do
		local past = later_half:match($"^.*{separator}()")
		local index = past and floor + count(later_half:sub(1, past - 1), FIRST_BYTE) - 1 or floor
		if index > floor then
			return index
		end
	end
	return last
end

local fn open_fence(text)
	local language
	for found in text:gmatch("```(%S*)") do
		if language == nil then
			language = found
		else
			language = nil
		end
	end
	return language
end

local fn is_space(code)
	return code == SPACE or code == TAB or code == RETURN or code == NEWLINE
end

local fn after_blank_line(points, first)
	local index, line_end = first, nil
	while index <= #points and is_space(points[index]) do
		if points[index] == NEWLINE then
			line_end = index
		end
		index += 1
	end
	return line_end and line_end + 1 or first
end

local fn split(text, size, mode)
	local valid, points = pcall(codepoints, text)
	if not valid then
		return nil
	end
	local totals = unit_totals(text, points)
	local everything = units_up_to(totals, #points)
	local exact = mode == "characters"
	local chunks, first, reopen = {}, 1, ""
	while first <= #points do
		local reopen_units = #reopen
		if reopen_units + everything - units_up_to(totals, first - 1) <= size then
			chunks[#chunks + 1] = reopen .. utf8.char(table.unpack(points, first, #points))
			break
		end
		local room = size - reopen_units - (exact and 0 or FENCE_ROOM)
		local last = last_fitting(totals, #points, first, room)
		local cut = boundary_after(points, first, last, mode)
		local part = reopen .. utf8.char(table.unpack(points, first, cut))
		local language
		if not exact then
			part = part:gsub("%s+$", "")
			language = open_fence(part)
			if language then
				part ..= "\n```"
			end
		end
		chunks[#chunks + 1] = part
		first = exact and cut + 1 or after_blank_line(points, cut + 1)
		reopen = language and ("```" .. language .. "\n") or ""
	end
	return chunks
end

local fn send_delay(channel)
	local delay = (tonumber(settings.delay) or 1) * 1000
	local guild = astral.discord.channel_guild(channel)
	if not guild then
		return delay
	end
	local me = astral.discord.me()
	local granted = me and astral.discord.permissions(guild, me, channel)
	if granted and (granted & (Permission.ADMINISTRATOR | Permission.BYPASS_SLOWMODE)) != 0 then
		return delay
	end
	local record = astral.discord.stored("channels", $"{guild}:{channel}")
	local slowmode = type(record) == "table" and tonumber(record.rate_limit_per_user) or 0
	return math.max(delay, slowmode * 1000 + SLOWMODE_BUFFER_MS)
end

local fn send_rest(channel, chunks, index, delay)
	if index > #chunks then
		return
	end
	astral.time.after(delay, fn()
		astral.discord.request({
			method = "POST",
			path = $"/channels/{channel}/messages",
			body = { content = chunks[index] },
		}, fn(response)
			if not response.ok then
				astral.log($"Failed to send part {index} of {#chunks} to channel {channel}:", response.status, response.error)
				astral.ui.toast(t("PARTIAL"))
				return
			end
			send_rest(channel, chunks, index + 1, delay)
		end)
	end)
end

local unsent = astral.cache.lru(MOST_UNSENT)

local fn send_after(request, response)
	local channel = request.path:match("/channels/(%d+)/messages$")
	local chunks = unsent:get(request.id)
	unsent:set(request.id, nil)
	local status = tonumber(response.status) or 0
	if channel and chunks and status >= 200 and status < 300 then
		send_rest(channel, chunks, 2, send_delay(channel))
	end
	return nil
end

local fn intercept(request)
	local channel = request.path:match("/channels/(%d+)/messages$")
	local body = astral.json.decode(request.body or "")
	if not channel or type(body) != "table" or type(body.content) != "string" then
		return nil
	end
	local most = tonumber(settings.maxParts) or 5
	if length(body.content) <= limit() then
		return nil
	end
	local chunks = split(body.content, limit(), settings.mode or "newlines")
	if not chunks or #chunks < 2 then
		return nil
	end
	if #chunks > most then
		astral.toasts.warning(t("TOO_LONG"), { content = t("TOO_MANY_PARTS", { needed = #chunks, most = most }) })
		return nil
	end
	body.content = chunks[1]
	unsent:set(request.id, chunks)
	return { body = astral.json.encode(body) }
end

astral.net.intercept({ method = "POST", path = "^/api/v%d+/channels/%d+/messages$", request = intercept, response = send_after })
