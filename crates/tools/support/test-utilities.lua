local function code_points(text)
	local characters = {}
	for _, code in utf8.codes(text) do
		characters[#characters + 1] = utf8.char(code)
	end
	return characters
end

local function truncate(text, limit, suffix)
	suffix = suffix or "…"
	local characters = code_points(text)
	if #characters <= limit then
		return text
	end
	local kept = math.max(limit - #code_points(suffix), 0)
	return table.concat(characters, "", 1, kept) .. suffix
end

local function isolate(text)
	return utf8.char(0x2068) .. text .. utf8.char(0x2069)
end

local code_point_text = {
	graphemes = code_points,
	isolate = isolate,
	length = function(text)
		return #code_points(text)
	end,
	markdown = native_markdown,
	truncate = truncate,
}

local function lru(capacity)
	local entries, order = {}, {}
	local cache = {}

	local function forget(key)
		for index, held in ipairs(order) do
			if held == key then
				table.remove(order, index)
				return
			end
		end
	end

	function cache:peek(key)
		return entries[key]
	end

	function cache:get(key)
		if entries[key] ~= nil then
			forget(key)
			order[#order + 1] = key
		end
		return entries[key]
	end

	function cache:has(key)
		return entries[key] ~= nil
	end

	function cache:set(key, value)
		forget(key)
		entries[key] = value
		if value == nil then
			return
		end
		order[#order + 1] = key
		if #order > capacity then
			entries[table.remove(order, 1)] = nil
		end
	end

	function cache:delete(key)
		forget(key)
		entries[key] = nil
	end

	function cache:size()
		return #order
	end

	function cache:clear()
		entries, order = {}, {}
	end

	return cache
end

local additions = { discord = true, settings = true, events = true }

local function current(namespace)
	return setmetatable({}, {
		__index = function(_, name)
			return astral[namespace][name]
		end,
	})
end

local function prelude_host(load_prelude)
	local host

	return function()
		if not host then
			host = {
				settings = current("settings"),
				ui = {},
				discord = current("discord"),
				i18n = current("i18n"),
				events = current("events"),
				enums = astral.enums,
				time = current("time"),
				log = function(...)
					return astral.log(...)
				end,
			}
			load_prelude(setmetatable({ astral = host }, { __index = _G }))
		end
		return host
	end
end

local function from_prelude(host, namespace, name)
	return function(...)
		return host()[namespace][name](...)
	end
end

local function listed_setting(host)
	return function(key)
		host().on_setting(key, astral.settings.get(key))
		return host().settings.list(key)
	end
end

return function(text, load_prelude)
	local host = load_prelude and prelude_host(load_prelude)
	local utilities = {
		each = host and function(list)
			return host().each(list)
		end,
		cache = { lru = lru, lookup = host and from_prelude(host, "cache", "lookup") },
		names = host and {
			make = from_prelude(host, "names", "make"),
			read = from_prelude(host, "names", "read"),
			kind = from_prelude(host, "names", "kind"),
		},
		discord = host and {
			image_url = from_prelude(host, "discord", "image_url"),
			mentions_me = from_prelude(host, "discord", "mentions_me"),
			readable = from_prelude(host, "discord", "readable"),
		},
		settings = host and { list = listed_setting(host) },
		events = host and { gateway = from_prelude(host, "events", "gateway") },
		text = text or code_point_text,
	}

	return function(value)
		for name, members in pairs(utilities) do
			local present = rawget(value, name)
			if present == nil and additions[name] and getmetatable(value) then
				present = value[name]
			end
			if present == nil then
				rawset(value, name, members)
			elseif type(present) == "table" and type(members) == "table" then
				for member, implementation in pairs(members) do
					if rawget(present, member) == nil then
						rawset(present, member, implementation)
					end
				end
			end
		end
	end
end
