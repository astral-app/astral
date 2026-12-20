local source = ...
local steps = {}

local ESCAPES = { ['"'] = '\\"', ['\\'] = '\\\\', ['\n'] = '\\n', ['\r'] = '\\r', ['\t'] = '\\t' }

local function quote(text)
	local escaped = text:gsub('[%c"\\]', function(character)
		return ESCAPES[character] or string.format('\\u%04x', character:byte())
	end)
	return '"' .. escaped .. '"'
end

local function encode(value)
	if type(value) == 'number' then
		return string.format('%.17g', value)
	end
	return quote(tostring(value))
end

local function record(fields)
	steps[#steps + 1] = fields
end

local function text_argument(value, what, call)
	if type(value) ~= 'string' or value == '' then
		error(call .. ' needs ' .. what, 3)
	end
	return value
end

local function number_argument(value, what, call)
	if value ~= nil and type(value) ~= 'number' then
		error(call .. ': ' .. what .. ' is a number', 3)
	end
	return value
end

local scenario = {
	open = function(target)
		record({ { 'open', text_argument(target, 'a settings page or astral:// link', 'open') } })
	end,
	press = function(identifier, after)
		record({ { 'press', text_argument(identifier, 'an accessibility id', 'press') }, { 'after', number_argument(after, 'after', 'press') } })
	end,
	wait = function(locator, seconds)
		record({ { 'wait', text_argument(locator, 'a text: or id: locator', 'wait') }, { 'seconds', number_argument(seconds, 'seconds', 'wait') } })
	end,
	gone = function(locator, seconds)
		record({ { 'gone', text_argument(locator, 'a text: or id: locator', 'gone') }, { 'seconds', number_argument(seconds, 'seconds', 'gone') } })
	end,
	eval = function(code, expect, plugin)
		record({
			{ 'eval', text_argument(code, 'Lua to run in the addon', 'eval') },
			{ 'expect', expect ~= nil and tostring(expect) or nil },
			{ 'plugin', plugin },
		})
	end,
	pause = function(seconds)
		record({ { 'pause', number_argument(seconds, 'seconds', 'pause') or 1 } })
	end,
	screenshot = function(name)
		record({ { 'screenshot', text_argument(name, 'a name', 'screenshot') } })
	end,
}

local library = {
	string = string, table = table, math = math, utf8 = utf8,
	ipairs = ipairs, pairs = pairs, select = select, type = type,
	tostring = tostring, tonumber = tonumber, error = error, assert = assert,
}
local environment = setmetatable(scenario, { __index = library })
local chunk, problem = load(source, '=scenario', 't', environment)

if not chunk then
	error(problem, 0)
end

chunk()

local encoded = {}
for index, fields in ipairs(steps) do
	local parts = {}
	for _, field in ipairs(fields) do
		if field[2] ~= nil then
			parts[#parts + 1] = quote(field[1]) .. ':' .. encode(field[2])
		end
	end
	encoded[index] = '{' .. table.concat(parts, ',') .. '}'
end

return '{"steps":[' .. table.concat(encoded, ',') .. ']}'
