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

local fn is_given_back(example)
	for index = 1, example.arguments.n do
		if same(example.wanted[1], example.arguments[index]) then
			return true
		end
	end
	return false
end

local fn answers(examples)
	local seen, given_back = {}, 0
	for _, example in ipairs(examples) do
		local value = example.wanted[1]
		if value != nil and is_given_back(example) then
			given_back += 1
		end
		if value != nil and #seen < 2 and not (seen[1] != nil and same(seen[1], value)) then
			table.insert(seen, value)
		end
	end
	if #examples < 10 then
		return "none"
	end
	if #seen < 2 then
		return "same"
	end
	return given_back == #examples and "given back" or "several"
end

return { fit = fit, surroundings = surroundings, answered = answered, answers = answers }
