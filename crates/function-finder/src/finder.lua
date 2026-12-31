local CLOSE = 1e-9

local fn is_close(left, right)
	if left == right then
		return true
	end
	local size = math.max(math.abs(left), math.abs(right))
	return size < math.huge and math.abs(left - right) <= CLOSE * size
end

local fn has_fields(value, wanted, compare)
	for key, item in pairs(wanted) do
		if not compare(value[key], item) then
			return false
		end
	end
	return true
end

local fn same(value, wanted)
	if type(value) == "number" and type(wanted) == "number" then
		return is_close(value, wanted)
	end
	if type(value) != "table" or type(wanted) != "table" then
		return value == wanted
	end
	return has_fields(value, wanted, same) and has_fields(wanted, value, same)
end

local fn contains(value, wanted)
	return type(value) == "table"
		and type(wanted) == "table"
		and #wanted == 0
		and next(wanted) != nil
		and has_fields(value, wanted, same)
end

local fn copy(value)
	if type(value) != "table" then
		return value
	end
	local copied = {}
	for key, item in pairs(value) do
		copied[key] = copy(item)
	end
	return copied
end

local fn all_match(results, wanted, compare)
	for index = 1, wanted.n do
		if not compare(results[index], wanted[index]) then
			return false
		end
	end
	return true
end

local fn fit(examples, call)
	local fits = "exact"
	for _, example in ipairs(examples) do
		local arguments = copy(example.arguments)
		local results = table.pack(call(table.unpack(arguments, 1, arguments.n)))
		if not all_match(results, example.wanted, same) then
			if not all_match(results, example.wanted, contains) then
				return nil
			end
			fits = "partial"
		end
	end
	return fits
end

local fn place(target, path, value)
	local names = string.split(path, ".")
	for index = 1, #names - 1 do
		target[names[index]] ??= {}
		target = target[names[index]]
	end
	target[names[#names]] = value
end

local fn found_at(path)
	local value = _G
	for _, name in ipairs(string.split(path, ".")) do
		value = value?[name]
	end
	return value
end

local fn surroundings(paths)
	local pure = {}
	for _, path in ipairs(paths) do
		place(pure, path, found_at(path))
	end
	return pure
end

local fn answered(rows, call)
	local examples = {}
	for _, arguments in ipairs(rows) do
		local results = table.pack(pcall(call, table.unpack(copy(arguments), 1, arguments.n)))
		if results[1] and results.n > 1 then
			table.insert(examples, { arguments = arguments, wanted = table.pack(table.unpack(results, 2, results.n)) })
		end
	end
	return examples
end

local fn differing(examples)
	local seen = {}
	for _, example in ipairs(examples) do
		local is_new = example.wanted[1] != nil and not same(example.wanted[1], example.arguments[1])
		for _, other in ipairs(seen) do
			is_new = is_new and not same(example.wanted[1], other)
		end
		if is_new then
			table.insert(seen, example.wanted[1])
		end
	end
	return #seen
end

return { fit = fit, surroundings = surroundings, answered = answered, differing = differing }
