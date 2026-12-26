local intercept
local requests = {}
local values = { mode = "newlines", delay = 1, maxParts = 20 }
local section = { choice = fn() end }
astral = {
	log = fn() end,
	Permission = { ADMINISTRATOR = 8, BYPASS_SLOWMODE = 1 << 52 },
	Event = { Gateway = "gateway" },
	i18n = { t = |key| -> key },
	settings = { values = values, section = || -> section, number = fn() end, option = |value| -> value },
	storage = { get = || -> nil, set = fn() end },
	events = { on = fn() end },
	discord = {
		me = || -> "1",
		channel_guild = || -> "9",
		permissions = || -> 0,
		stored = || -> {},
		request = fn(request, done)
			requests[#requests + 1] = request.body.content
			done({ ok = true, status = 200 })
		end,
	},
	net = {
		intercept = fn(definition)
			intercept = definition
		end,
	},
	ui = { toast = fn() end },
	toasts = { warning = fn() end },
	json = { decode = |value| -> value, encode = |value| -> value },
	time = {
		after = fn(_, func)
			func()
		end,
	},
}
dofile(arg[1])

local LIMIT = 2000

local fn split(content)
	requests = {}
	local sent = { id = "1", path = "/api/v9/channels/5/messages", body = { content = content, nonce = "n" } }
	local changed = intercept.request(sent)
	if not changed then
		return nil
	end
	assert(#requests == 0, "nothing follows before the first part arrived")
	intercept.response(sent, { status = 200 })
	local parts = { changed.body.content }
	for _, part in ipairs(requests) do
		parts[#parts + 1] = part
	end
	return parts
end

local fn without_breaks(text)
	return (text:gsub("\n", ""))
end

local long_text = property.text({ alphabet = "abcdefgh ij.,\n\né", min = 0, max = 9000 })

values.mode = "characters"
property.check("character mode rejoins to the original", { long_text }, fn(content)
	local parts = split(content)
	if not parts then
		return utf8.len(content) <= LIMIT
	end
	for _, part in ipairs(parts) do
		assert(utf8.len(part) <= LIMIT, "a part exceeds the limit")
	end
	return table.concat(parts) == content
end, { runs = 150 })

values.mode = "newlines"
property.check("newline mode keeps every character but breaks", { long_text }, fn(content)
	local parts = split(content)
	if not parts then
		return utf8.len(content) <= LIMIT
	end
	for _, part in ipairs(parts) do
		assert(utf8.len(part) <= LIMIT, "a part exceeds the limit")
		assert(part ~= "", "an empty part was sent")
	end
	return without_breaks(table.concat(parts)) == without_breaks(content)
end, { runs = 150 })

print("split-large-messages properties ok")
