local main = arg[1]
local folder = main:match("^(.*)/[^/]*$") or "."
local trace = {}
local handlers = {}
local phantoms = setmetatable({}, { __mode = "k" })

local function render(value, depth)
	depth = depth or 0
	local kind = type(value)
	if phantoms[value] then
		return "<" .. phantoms[value] .. ">"
	elseif kind == "string" then
		return ("%q"):format(value)
	elseif kind == "table" then
		if depth >= 3 then
			return "{...}"
		end
		local keys = {}
		for key in next, value do
			keys[#keys + 1] = key
		end
		table.sort(keys, function(left, right)
			return tostring(left) < tostring(right)
		end)
		local parts = {}
		for _, key in ipairs(keys) do
			local shown = type(key) == "string" and key:match("^[%a_][%w_]*$") and key or "[" .. render(key, depth + 1) .. "]"
			parts[#parts + 1] = shown .. " = " .. render(value[key], depth + 1)
		end
		return "{" .. table.concat(parts, ", ") .. "}"
	elseif kind == "function" then
		return "function"
	end
	return tostring(value)
end

local function record(line)
	trace[#trace + 1] = (line:gsub(folder:gsub("%p", "%%%0"), "<plugin>"))
end

local phantom

local function callable(path)
	return function(_, ...)
		local arguments = table.pack(...)
		local is_loop_step = arguments.n == 2 and arguments[1] == nil and arguments[2] == nil
		if is_loop_step then
			return nil
		end
		local shown = {}
		for index = 1, arguments.n do
			shown[index] = render(arguments[index])
		end
		record(path .. "(" .. table.concat(shown, ", ") .. ")")
		if path == "astral.events.on" then
			handlers[#handlers + 1] = { event = arguments[1], run = arguments[2], filter = arguments[3] }
			return nil
		end
		return phantom(path .. "()")
	end
end

local function zero()
	return 0
end

local function never()
	return false
end

phantom = function(path)
	local value = {}
	phantoms[value] = path
	return setmetatable(value, {
		__index = function(self, key)
			if type(key) == "number" then
				return nil
			end
			local child = phantom(path .. "." .. tostring(key))
			rawset(self, key, child)
			return child
		end,
		__call = callable(path),
		__tostring = function()
			return "<" .. path .. ">"
		end,
		__concat = function(left, right)
			return tostring(left) .. tostring(right)
		end,
		__len = zero,
		__unm = zero,
		__add = zero,
		__sub = zero,
		__mul = zero,
		__div = zero,
		__mod = zero,
		__idiv = zero,
		__lt = never,
		__le = never,
	})
end

for name, compute in pairs(math) do
	if type(compute) == "function" then
		math[name] = function(...)
			local arguments = table.pack(...)
			for index = 1, arguments.n do
				if phantoms[arguments[index]] then
					arguments[index] = 0
				end
			end
			return compute(table.unpack(arguments, 1, arguments.n))
		end
	end
end

astral = phantom("astral")

local loaded, problem = pcall(dofile, main)
if not loaded then
	record("error: " .. tostring(problem))
end

local function wants(handler, payload)
	if type(handler.filter) ~= "table" or type(payload) ~= "table" then
		return true
	end
	for _, allowed in ipairs(handler.filter) do
		if allowed == payload.type then
			return true
		end
	end
	return false
end

for index, event in ipairs(EVENTS) do
	local kind = astral.Event[event.on]
	record(("-- event %d: %s %s"):format(index, event.on, render(event.payload and event.payload.type or "")))
	for _, handler in ipairs(handlers) do
		if handler.event == kind and type(handler.run) == "function" and wants(handler, event.payload) then
			local ok, result = pcall(handler.run, event.payload)
			if not ok then
				record("error: " .. tostring(result))
			elseif result ~= nil then
				record("returned " .. render(result))
			end
		end
	end
end

ASTRAL_REPLAY_TRACE = table.concat(trace, "\n") .. "\n"
