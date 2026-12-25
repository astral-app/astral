local MOST_SHOWN_FIELDS = 8
local DEEPEST_SHOWN = 3
local LONGEST_SHOWN_TEXT = 120

local function sorted_keys(value)
	local keys = {}
	for key in next, value do
		keys[#keys + 1] = key
	end
	table.sort(keys, function(left, right)
		if type(left) == type(right) and (type(left) == "number" or type(left) == "string") then
			return left < right
		end
		return type(left) < type(right)
	end)
	return keys
end

local function described(value, depth)
	if type(value) == "string" then
		local text = #value > LONGEST_SHOWN_TEXT and value:sub(1, LONGEST_SHOWN_TEXT) .. "..." or value
		return '"' .. text:gsub('[\\"]', "\\%0"):gsub("\n", "\\n") .. '"'
	end
	if type(value) == "function" or type(value) == "thread" or type(value) == "userdata" then
		return "a " .. type(value)
	end
	if type(value) ~= "table" then
		return tostring(value)
	end
	if next(value) == nil then
		return "{}"
	end
	if depth >= DEEPEST_SHOWN then
		return "{ ... }"
	end
	local shown, length = {}, rawlen(value)
	for index, key in ipairs(sorted_keys(value)) do
		if index > MOST_SHOWN_FIELDS then
			shown[index] = "..."
			break
		end
		local text = described(rawget(value, key), depth + 1)
		if math.type(key) == "integer" and key >= 1 and key <= length then
			shown[index] = text
		elseif type(key) == "string" and key:find("^[%a_][%w_]*$") then
			shown[index] = key .. " = " .. text
		else
			shown[index] = "[" .. described(key, depth + 1) .. "] = " .. text
		end
	end
	return "{ " .. table.concat(shown, ", ") .. " }"
end

local assertions = {}

function assert_open(id, line, conditions)
	local assertion = { id = id, line = line, conditions = conditions, parts = {} }
	assertions[#assertions + 1] = assertion
	return assertion
end

function assert_part(id, condition, text, role, value)
	for index = #assertions, 1, -1 do
		local assertion = assertions[index]
		if assertion.id == id then
			assertion.condition = condition
			assertion.parts[#assertion.parts + 1] = { condition = condition, text = text, role = role, value = value }
			break
		end
	end
	if role == "table" and value == nil then
		error("attempt to index a nil value (" .. text .. ")", 2)
	end
	return value
end

local function values_of(assertion)
	local lines, known, tables = {}, {}, {}

	local function show(part)
		if not known[part.text] then
			known[part.text] = true
			lines[#lines + 1] = "    " .. part.text .. " is " .. described(part.value, 0)
		end
	end

	for _, part in ipairs(assertion.parts) do
		if part.condition ~= assertion.condition then
			continue
		end
		if part.role == "table" then
			tables[#tables + 1] = part
			continue
		end
		show(part)
		if not part.value or part.text:find("^#") or part.text:find("%]$") then
			for _, holder in ipairs(tables) do
				show(holder)
			end
		end
		tables = {}
	end

	return lines
end

function assert_shown(assertion, value, ...)
	while assertions[#assertions] and table.remove(assertions) ~= assertion do
	end
	if value then
		return value, ...
	end
	local message = ...
	if message ~= nil and type(message) ~= "string" then
		return assert(value, ...)
	end
	local lines = values_of(assertion)
	table.insert(lines, 1, "  " .. assertion.conditions[assertion.condition or 1])
	table.insert(lines, 1, "line " .. assertion.line .. ": " .. (message or "assertion failed"))
	if #lines == 2 then
		lines[3] = "    the result is " .. tostring(value)
	end
	error(table.concat(lines, "\n"), 0)
end
