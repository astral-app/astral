local property = {}

local DEFAULT_RUNS = 200
local DEFAULT_SEED = 0x2545F491
local MAX_SHRINKS = 500

local function random_source(seed)
	local state = seed
	return function(low, high)
		state = (state * 1103515245 + 12345) % 2147483648
		return low + state % (high - low + 1)
	end
end

local function generator(generate, shrink)
	return { generate = generate, shrink = shrink or function() return {} end }
end

function property.integer(low, high)
	return generator(function(random)
		return random(low, high)
	end, function(value)
		local target = math.max(low, math.min(0, high))
		if value == target then
			return {}
		end
		return { target, value - (value - target) // 2, value > target and value - 1 or value + 1 }
	end)
end

local function shrink_text(value)
	if value == "" then
		return {}
	end
	local half = #value // 2
	return { "", value:sub(1, half), value:sub(half + 1), value:sub(2), value:sub(1, -2) }
end

function property.text(options)
	options = options or {}
	local alphabet = options.alphabet or "abcdefghijklmnopqrstuvwxyz ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,!?\n"
	local minimum, maximum = options.min or 0, options.max or 64
	local pieces = {}
	for piece in alphabet:gmatch(utf8.charpattern) do
		pieces[#pieces + 1] = piece
	end
	return generator(function(random)
		local out = {}
		for index = 1, random(minimum, maximum) do
			out[index] = pieces[random(1, #pieces)]
		end
		return table.concat(out)
	end, function(value)
		local shrunk = {}
		for _, candidate in ipairs(shrink_text(value)) do
			if utf8.len(candidate) and utf8.len(candidate) >= minimum then
				shrunk[#shrunk + 1] = candidate
			end
		end
		return shrunk
	end)
end

function property.one_of(values)
	return generator(function(random)
		return values[random(1, #values)]
	end, function(value)
		return value == values[1] and {} or { values[1] }
	end)
end

function property.list(element, options)
	options = options or {}
	local minimum, maximum = options.min or 0, options.max or 16
	return generator(function(random)
		local out = {}
		for index = 1, random(minimum, maximum) do
			out[index] = element.generate(random)
		end
		return out
	end, function(value)
		if #value <= minimum then
			return {}
		end
		local shrunk = {}
		for skip = 1, #value do
			local smaller = {}
			for index, item in ipairs(value) do
				if index ~= skip then
					smaller[#smaller + 1] = item
				end
			end
			shrunk[#shrunk + 1] = smaller
		end
		return shrunk
	end)
end

function property.map(source, transform)
	return generator(function(random)
		return transform(source.generate(random))
	end)
end

local function failure(check, values)
	local ok, problem = pcall(check, table.unpack(values))
	if ok and problem ~= false then
		return nil
	end
	return ok and "returned false" or tostring(problem)
end

local function shrink(generators, check, values, problem)
	local steps = 0
	local improved = true
	while improved and steps < MAX_SHRINKS do
		improved = false
		for position, gen in ipairs(generators) do
			for _, candidate in ipairs(gen.shrink(values[position])) do
				steps = steps + 1
				local trial = { table.unpack(values) }
				trial[position] = candidate
				local found = failure(check, trial)
				if found then
					values, problem, improved = trial, found, true
					break
				end
			end
		end
	end
	return values, problem
end

local function describe(values)
	local parts = {}
	for index, value in ipairs(values) do
		parts[index] = type(value) == "string" and string.format("%q", value) or tostring(value)
	end
	return table.concat(parts, ", ")
end

function property.check(name, generators, check, options)
	options = options or {}
	local seed = options.seed or DEFAULT_SEED
	local random = random_source(seed)
	for run = 1, options.runs or DEFAULT_RUNS do
		local values = {}
		for index, gen in ipairs(generators) do
			values[index] = gen.generate(random)
		end
		local problem = failure(check, values)
		if problem then
			local smallest, reason = shrink(generators, check, values, problem)
			error(string.format("property %q failed on run %d (seed %d) for (%s): %s", name, run, seed, describe(smallest), reason), 0)
		end
	end
end

return property
