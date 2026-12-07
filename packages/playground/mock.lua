local source = ...

local report = {
	logs = {},
	settings = {},
	toasts = {},
	sheets = {},
	timers = {},
	events = {},
	decorations = {},
	inserts = {},
	actions = {},
	calls = {},
}

local function json_string(text)
	return '"' .. text:gsub('[%c"\\]', function(character)
		local named = { ['"'] = '\\"', ["\\"] = "\\\\", ["\n"] = "\\n", ["\r"] = "\\r", ["\t"] = "\\t" }
		return named[character] or string.format("\\u%04x", character:byte())
	end) .. '"'
end

local function is_array(value)
	local count = 0
	for _ in pairs(value) do
		count += 1
	end
	return count == #value
end

local function encode(value, seen)
	seen = seen or {}
	local kind = type(value)
	if kind == "nil" then
		return "null"
	elseif kind == "boolean" then
		return tostring(value)
	elseif kind == "number" then
		if value ~= value or value == math.huge or value == -math.huge then
			return "null"
		end
		return math.type(value) == "integer" and tostring(value) or string.format("%.14g", value)
	elseif kind == "string" then
		return json_string(value)
	elseif kind == "table" and rawget(value, "__label") == nil then
		if seen[value] then
			return json_string("<cycle>")
		end
		seen[value] = true
		local parts = {}
		if next(value) ~= nil and is_array(value) then
			for _, item in ipairs(value) do
				parts[#parts + 1] = encode(item, seen)
			end
			seen[value] = nil
			return "[" .. table.concat(parts, ",") .. "]"
		end
		local keys = {}
		for key in pairs(value) do
			keys[#keys + 1] = key
		end
		table.sort(keys, |a, b| -> tostring(a) < tostring(b))
		for _, key in ipairs(keys) do
			parts[#parts + 1] = json_string(tostring(key)) .. ":" .. encode(value[key], seen)
		end
		seen[value] = nil
		return "{" .. table.concat(parts, ",") .. "}"
	end
	return json_string("<" .. kind .. ">")
end

local function decode(text)
	local position = 1
	local parse_value

	local function skip()
		position = text:find("[^%s]", position) or #text + 1
	end

	local function parse_string()
		local result = {}
		position += 1
		while true do
			local character = text:sub(position, position)
			if character == "" then
				error("unterminated string")
			elseif character == '"' then
				position += 1
				return table.concat(result)
			elseif character == "\\" then
				local escape = text:sub(position + 1, position + 1)
				local simple = { b = "\b", f = "\f", n = "\n", r = "\r", t = "\t" }
				if escape == "u" then
					result[#result + 1] = utf8.char(tonumber(text:sub(position + 2, position + 5), 16))
					position += 6
				else
					result[#result + 1] = simple[escape] or escape
					position += 2
				end
			else
				result[#result + 1] = character
				position += 1
			end
		end
	end

	function parse_value()
		skip()
		local character = text:sub(position, position)
		if character == "{" then
			local object = {}
			position += 1
			skip()
			if text:sub(position, position) == "}" then
				position += 1
				return object
			end
			repeat
				skip()
				local key = parse_string()
				skip()
				position += 1
				object[key] = parse_value()
				skip()
				local separator = text:sub(position, position)
				position += 1
			until separator ~= ","
			return object
		elseif character == "[" then
			local array = {}
			position += 1
			skip()
			if text:sub(position, position) == "]" then
				position += 1
				return array
			end
			repeat
				array[#array + 1] = parse_value()
				skip()
				local separator = text:sub(position, position)
				position += 1
			until separator ~= ","
			return array
		elseif character == '"' then
			return parse_string()
		end
		for _, literal in ipairs({ "true", "false", "null" }) do
			if text:sub(position, position + #literal - 1) == literal then
				position += #literal
				return ({ ["true"] = true, ["false"] = false })[literal]
			end
		end
		local number = text:match("^-?%d+%.?%d*[eE]?[-+]?%d*", position)
		if number == nil or number == "" then
			error("unexpected character at " .. position)
		end
		position += #number
		return tonumber(number)
	end

	local ok, result = pcall(parse_value)
	return ok and result or nil
end

local function describe(value)
	local kind = type(value)
	if kind == "function" then
		return "<function>"
	elseif kind == "table" and rawget(value, "__spec") ~= nil then
		return describe(rawget(value, "__spec"))
	elseif kind == "table" and rawget(value, "__label") ~= nil then
		return "<" .. rawget(value, "__label") .. ">"
	elseif kind == "table" then
		local copy = {}
		for key, item in pairs(value) do
			copy[key] = describe(item)
		end
		return copy
	end
	return value
end

local function describe_all(...)
	local described = {}
	for index = 1, select("#", ...) do
		described[index] = describe((select(index, ...)))
	end
	return described
end

local function proxy(path)
	return setmetatable({ __label = path }, {
		__index = function(_, key)
			if type(key) == "number" then
				return nil
			end
			return proxy(path .. "." .. tostring(key))
		end,
		__call = function(_, ...)
			report.calls[#report.calls + 1] = { call = path, args = describe_all(...) }
			return proxy(path .. "()")
		end,
		__tostring = || -> path,
		__concat = |left, right| -> tostring(left) .. tostring(right),
	})
end

local function record(list)
	return function(...)
		local described = describe_all(...)
		list[#list + 1] = select("#", ...) == 1 and described[1] or described
	end
end

local function log(...)
	local parts = {}
	for index = 1, select("#", ...) do
		parts[index] = tostring((select(index, ...)))
	end
	report.logs[#report.logs + 1] = table.concat(parts, " ")
end

local stored = {}
local values = {}
local listeners = {}

local function add_row(section, row)
	if values[row.key] == nil then
		values[row.key] = row.default
	end
	row.value = values[row.key]
	section.rows[#section.rows + 1] = row
	return values[row.key]
end

local function section_named(title)
	for _, section in ipairs(report.settings) do
		if section.title == title then
			return section
		end
	end
	local section = { title = title, rows = {} }
	report.settings[#report.settings + 1] = section
	return section
end

local function options_section(options)
	return section_named(options and options.section or "")
end

local function rows_for(section)
	return {
		switch = |_, key, title, default, subtitle| -> add_row(section, { kind = "switch", key = key, title = title, default = default == true, subtitle = subtitle }),
		choice = function(_, key, title, options, default, subtitle)
			return add_row(section, { kind = "choice", key = key, title = title, options = describe(options), default = default, subtitle = subtitle })
		end,
		number = function(_, key, title, options)
			options = options or {}
			return add_row(section, { kind = "number", key = key, title = title, default = options.default or options.min or 0, min = options.min, max = options.max, subtitle = options.subtitle })
		end,
		text = function(_, key, title, default, options)
			return add_row(section, { kind = "text", key = key, title = title, default = default or "", subtitle = options and options.subtitle })
		end,
		color = function(_, key, title, default, options)
			return add_row(section, { kind = "color", key = key, title = title, default = default or "", subtitle = options and options.subtitle })
		end,
		button = function(_, key, title, _, options)
			section.rows[#section.rows + 1] = { kind = "button", key = key, title = title, subtitle = options and options.subtitle }
		end,
		notice = function(_, key, title, options)
			section.rows[#section.rows + 1] = { kind = "notice", key = key, title = title, subtitle = options and options.subtitle }
		end,
	}
end

local function loose(fields, label)
	return setmetatable(fields, {
		__index = function(_, key)
			return proxy(label .. "." .. tostring(key))
		end,
	})
end

local settings = loose({
	values = values,
	option = |value, title, subtitle| -> { value = value, title = title, subtitle = subtitle },
	section = |title| -> rows_for(section_named(title)),
	get = |key| -> values[key],
	set = function(key, value)
		values[key] = value
		for _, listener in ipairs(listeners[key] or {}) do
			listener(value)
		end
	end,
	on_change = function(key, fn)
		listeners[key] = listeners[key] or {}
		table.insert(listeners[key], fn)
	end,
}, "astral.settings")

for _, kind in ipairs({ "switch", "choice", "number", "text", "color", "button", "notice" }) do
	settings[kind] = function(key, title, ...)
		local count = select("#", ...)
		local options = count > 0 and select(count, ...) or nil
		local section = type(options) == "table" and options_section(options) or section_named("")
		return rows_for(section)[kind](nil, key, title, ...)
	end
end

local function pill(text)
	local spec = { text = text }
	local builder
	builder = setmetatable({ __label = "Pill" }, {
		__index = function(_, method)
			return function(_builder, value)
				spec[method] = value == nil and true or describe(value)
				return builder
			end
		end,
	})
	rawset(builder, "__spec", spec)
	return builder
end

local function spec_of(value)
	return type(value) == "table" and rawget(value, "__spec") or describe(value)
end

local timers = {}

local function schedule(repeating)
	return function(ms, fn)
		local timer = { ms = ms, repeating = repeating, fn = fn }
		timers[#timers + 1] = timer
		report.timers[#report.timers + 1] = { ms = ms, repeating = repeating }
		return timer
	end
end

local sample_message = {
	id = "1300000000000000000",
	channel_id = "1100000000000000000",
	content = "Hello from the playground",
	author = { id = "1000000000000000001", username = "wumpus", global_name = "Wumpus" },
	type = 0,
}

local sample_node = setmetatable({
	message_id = sample_message.id,
	channel_id = sample_message.channel_id,
	author_id = sample_message.author.id,
	message = || -> sample_message,
}, {
	__index = |_, key| -> proxy("node." .. tostring(key)),
})

astral = loose({
	log = log,
	json = { encode = encode, decode = decode, array = |value| -> value or {} },
	i18n = { t = |key| -> key },
	settings = settings,
	storage = loose({
		get = |key| -> stored[key],
		set = function(key, value)
			stored[key] = value
		end,
	}, "astral.storage"),
	time = loose({
		now_ms = || -> 1767225600000,
		after = schedule(false),
		every = schedule(true),
		cancel = function(timer)
			if type(timer) == "table" then
				timer.cancelled = true
			end
		end,
		iso = || -> "2026-01-01T00:00:00Z",
	}, "astral.time"),
	events = loose({
		on = function(event, fn, types)
			report.events[#report.events + 1] = { event = tostring(event), types = describe(types) }
			return { event = event, fn = fn }
		end,
		off = function() end,
	}, "astral.events"),
	discord = loose({
		me = || -> sample_message.author.id,
		user = |id| -> { id = id, username = "wumpus", global_name = "Wumpus", premium_type = 0 },
		message = || -> sample_message,
	}, "astral.discord"),
	toasts = loose({
		show = record(report.toasts),
		success = record(report.toasts),
		info = record(report.toasts),
		warning = record(report.toasts),
		error = record(report.toasts),
	}, "astral.toasts"),
	ui = loose({
		toast = |title, content| -> record(report.toasts)({ title = title, content = content }),
		sheet = function(spec, _on_action)
			record(report.sheets)(spec)
			return loose({ update = function() end, close = function() end }, "sheet")
		end,
		decorate = function(target, fn, options)
			local ok, result = pcall(fn, sample_node)
			report.decorations[#report.decorations + 1] = { target = describe(target), result = ok and spec_of(result) or ("error: " .. tostring(result)), options = describe(options) }
		end,
		insert = function(target, spec)
			local built = spec
			if type(spec) == "table" and type(spec.build) == "function" then
				local ok, result = pcall(spec.build, sample_node)
				built = ok and result or ("error: " .. tostring(result))
			end
			report.inserts[#report.inserts + 1] = { target = describe(target), node = describe(built) }
		end,
		message_action = function(title, on_press, options)
			report.actions[#report.actions + 1] = { title = describe(title), options = describe(options) }
			local ok, failure = pcall(on_press, sample_node)
			if not ok then
				report.error = tostring(failure)
			end
		end,
		refresh = function() end,
	}, "astral.ui"),
	Pill = pill,
	Event = setmetatable({}, { __index = |_, key| -> key }),
	api = "0.1.45",
}, "astral")

print = log
local raw_concat = table.concat
table.concat = function(list, separator, first, last)
	local parts = {}
	for index = first or 1, last or #list do
		local item = list[index]
		parts[#parts + 1] = (type(item) == "string" or type(item) == "number") and item or tostring(item)
	end
	return raw_concat(parts, separator)
end
require = function(name)
	report.calls[#report.calls + 1] = { call = "require", args = { name } }
	return proxy("require(" .. tostring(name) .. ")")
end

local function run_timers()
	for round = 1, 8 do
		local due = timers
		timers = {}
		if #due == 0 then
			return
		end
		for _, timer in ipairs(due) do
			if not timer.cancelled and not timer.repeating then
				local ok, failure = pcall(timer.fn)
				if not ok then
					report.error = tostring(failure)
				end
			end
		end
	end
end

local chunk, failure = load(source, "=main.lua", "t")
if chunk == nil then
	report.error = failure
else
	local ok, result = xpcall(chunk, debug and debug.traceback or tostring)
	if ok then
		run_timers()
	else
		report.error = tostring(result)
	end
end

return encode(report)
