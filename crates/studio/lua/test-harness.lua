local FOLDER = "plugin"
local files = {}
local test_path = FOLDER .. "/" .. TEST_PATH
local MAIN = FOLDER .. "/main.lua"

for path, text in pairs(TEST_FILES) do
	files[FOLDER .. "/" .. path] = text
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

local fn enum_source()
	local entries = {}
	for name, body in TEST_SDK:gmatch("%-%-%-@enum astral%.([%w_]+)\nlocal [%w_]+ = (%b{})") do
		entries[#entries + 1] = name .. " = " .. body
	end
	return "{" .. table.concat(entries, ",\n") .. "}"
end

local fn read(path)
	local text = files[path]
	if text == nil then
		return nil, path .. ": no such file in the project"
	end
	return text
end

local fn code_points(text)
	local characters = {}
	for _, code in utf8.codes(text) do
		characters[#characters + 1] = utf8.char(code)
	end
	return characters
end

local fn truncate(text, limit, suffix)
	suffix = suffix or "…"
	local characters = code_points(text)
	if #characters <= limit then
		return text
	end
	local kept = math.max(limit - #code_points(suffix), 0)
	return table.concat(characters, "", 1, kept) .. suffix
end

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

local fn time(fields)
		if fields == nil then
		return TEST_CLOCK
	end
	return days_from_civil(fields.year, fields.month, fields.day) * 86400
		+ (fields.hour or 12) * 3600 + (fields.min or 0) * 60 + (fields.sec or 0)
end

local fn clock()
	ticks += 1
	return ticks / 1000
end

local fn date(format, seconds)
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
end

loadfile = fn(path)
	local source, problem = read(path)
	if source == nil then
		return nil, problem
	end
	return load(source, "@" .. path)
end

print = fn(...)
	local parts = {}
	for index = 1, select("#", ...) do
		parts[index] = tostring((select(index, ...)))
	end
	output[#output + 1] = table.concat(parts, "\t")
end

local native = {
	read = read,
	time = time,
	clock = clock,
	date = date,
	graphemes = code_points,
	isolate = |text| -> utf8.char(0x2068) .. text .. utf8.char(0x2069),
	length = |text| -> #code_points(text),
	truncate = truncate,
	markdown = native_markdown,
	desugar = native_desugar,
	with_values = native_with_values,
}

local harness = assert(load(TEST_STANDALONE, "=standalone-harness"))
local ok, problem = pcall(harness, native, enum_source(), FOLDER, test_path, MAIN, TEST_PRELUDE, TEST_PROPERTY, TEST_PLATFORM, TEST_UTILITIES)
return reply(ok, not ok and tostring(problem) or nil)
