local FOLDER = "plugin"
local files, platform = {}, TEST_PLATFORM
local test_path = FOLDER .. "/" .. TEST_PATH
local PRELUDE = "astral:prelude"
local MAIN = FOLDER .. "/main.lua"

for path, text in pairs(TEST_FILES) do
	files[FOLDER .. "/" .. path] = text
end

local fn project_file(path)
	return files[path] or files[FOLDER .. "/" .. path]
end
local output = {}
local ticks = 0

local fn json_string(text)
	return '"' .. tostring(text):gsub('[%c"\\]', fn(character)
		local named = { ['"'] = '\\"', ["\\"] = "\\\\", ["\n"] = "\\n", ["\r"] = "\\r", ["\t"] = "\\t" }
		return named[character] or string.format("\\u%04x", character:byte())
	end) .. '"'
end

local fn reply(ok, problem)
	local lines = {}
	for index, line in ipairs(output) do
		lines[index] = json_string(line)
	end
	local error_field = problem and (',"error":' .. json_string(problem)) or ""
	return '{"ok":' .. tostring(ok) .. ',"output":[' .. table.concat(lines, ",") .. "]" .. error_field .. "}"
end

local enums = {}
for name, body in TEST_SDK:gmatch("%-%-%-@enum astral%.([%w_]+)\nlocal [%w_]+ = (%b{})") do
	local chunk = load("return " .. body, "=enums")
	if chunk then
		enums[name] = chunk()
	end
end

local fn with_platform(source)
	if not source:find("ASTRAL_IOS", 1, true) and not source:find("ASTRAL_ANDROID", 1, true) then
		return source
	end
	return ("$define ASTRAL_IOS = %s $define ASTRAL_ANDROID = %s "):format(platform == "ios", platform == "android") .. source
end

local fn load_file(path)
	if path == PRELUDE then
		return load(TEST_PRELUDE, "=prelude")
	end
	local source = project_file(path)
	if source == nil then
		return nil, path .. ": no such file in the project"
	end
	return load(with_platform(source), "@" .. path)
end

dofile = fn(path)
	local chunk, problem = load_file(path)
	if not chunk then
		error(problem, 2)
	end
	return chunk()
end

loadfile = load_file

print = fn(...)
	local parts = {}
	for index = 1, select("#", ...) do
		parts[index] = tostring((select(index, ...)))
	end
	output[#output + 1] = table.concat(parts, "\t")
end

local fn reader(text)
	local position = 1
	local handle = {}
	local fn next_line()
		if position > #text then
			return nil
		end
		local stop = text:find("\n", position, true)
		local line = text:sub(position, (stop or #text + 1) - 1)
		position = (stop or #text) + 1
		return line
	end
	handle.lines = fn()
		return next_line
	end
	handle.read = fn(_, format)
		if tostring(format or "l"):gsub("^%*", "") == "a" then
			local rest = text:sub(position)
			position = #text + 1
			return rest
		end
		return next_line()
	end
	handle.close = fn()
		return true
	end
	return handle
end

io = {
	open = fn(path, mode)
		if mode and mode:find("[wa+]") then
			return nil, "tests cannot write files"
		end
		local text = project_file(path)
		if text == nil then
			return nil, path .. ": no such file in the project"
		end
		return reader(text)
	end,
}

local fn days_from_civil(year, month, day)
	year -= month <= 2 and 1 or 0
	local era = (year >= 0 and year or year - 399) // 400
	local of_era = year - era * 400
	local of_year = (153 * (month + (month > 2 and -3 or 9)) + 2) // 5 + day - 1
	local of_cycle = of_era * 365 + of_era // 4 - of_era // 100 + of_year
	return era * 146097 + of_cycle - 719468
end

local fn civil_from_days(days)
	days += 719468
	local era = (days >= 0 and days or days - 146096) // 146097
	local of_era = days - era * 146097
	local of_cycle = (of_era - of_era // 1460 + of_era // 36524 - of_era // 146096) // 365
	local of_year = of_era - (365 * of_cycle + of_cycle // 4 - of_cycle // 100)
	local month_index = (5 * of_year + 2) // 153
	local day = of_year - (153 * month_index + 2) // 5 + 1
	local month = month_index + (month_index < 10 and 3 or -9)
	return of_cycle + era * 400 + (month <= 2 and 1 or 0), month, day
end

local fn date_table(seconds)
	local days = seconds // 86400
	local rest = seconds % 86400
	local year, month, day = civil_from_days(days)
	return {
		year = year, month = month, day = day,
		hour = rest // 3600, min = rest % 3600 // 60, sec = rest % 60,
		wday = (days + 4) % 7 + 1, yday = days - days_from_civil(year, 1, 1) + 1, isdst = false,
	}
end

os = {
	time = fn(fields)
		if fields == nil then
			return TEST_CLOCK
		end
		return days_from_civil(fields.year, fields.month, fields.day) * 86400
			+ (fields.hour or 12) * 3600 + (fields.min or 0) * 60 + (fields.sec or 0)
	end,
	clock = fn()
		ticks += 1
		return ticks / 1000
	end,
	date = fn(format, seconds)
		local pattern = (format or "%c"):gsub("^!", "")
		local fields = date_table(seconds or TEST_CLOCK)
		if pattern == "*t" then
			return fields
		end
		return (pattern:gsub("%%(.)", fn(letter)
			local values = {
				Y = fields.year, m = ("%02d"):format(fields.month), d = ("%02d"):format(fields.day),
				H = ("%02d"):format(fields.hour), M = ("%02d"):format(fields.min), S = ("%02d"):format(fields.sec),
				["%"] = "%",
			}
			return tostring(values[letter] or ("%" .. letter))
		end))
	end,
}

property = load(TEST_PROPERTY, "=property")()

local loaded = {}
package = { path = "", loaded = loaded }
require = fn(name)
	if loaded[name] ~= nil then
		return loaded[name]
	end
	local library = name:match("^pluto:(.+)$")
	local value
	if library then
		value = rawget(_G, library)
		if value == nil then
			error("pluto:" .. library .. " is not available to astral plugins", 2)
		end
	else
		value = dofile(FOLDER .. "/" .. name:gsub("%.", "/") .. ".lua")
	end
	if value == nil then
		value = true
	end
	loaded[name] = value
	return value
end

local fn with_enums(value)
	if rawget(value, "enums") == nil then
		rawset(value, "enums", enums)
	end
	for name, members in pairs(enums) do
		if rawget(value, name) == nil then
			rawset(value, name, members)
		end
	end
end

local current_astral = {}
with_enums(current_astral)

setmetatable(_G, {
	__index = fn(_, key)
		if key == "astral" then
			return current_astral
		end
	end,
	__newindex = fn(globals, key, value)
		if key ~= "astral" then
			rawset(globals, key, value)
			return
		end
		if type(value) == "table" then
			with_enums(value)
		end
		current_astral = value
	end,
})

ASTRAL_TEST_PLATFORM = platform
arg = { [0] = test_path, MAIN, PRELUDE }

local ok, problem = pcall(dofile, test_path)
return reply(ok, not ok and tostring(problem) or nil)
