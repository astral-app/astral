local io_open, load, error, select = io.open, load, error, select

function loadfile(path, mode, ...)
	local file, problem = io_open(path, "rb")
	if not file then
		return nil, problem
	end
	local source = file:read("a")
	file:close()
	if source:sub(1, 1) == "#" then
		source = "--" .. source
	end
	if select("#", ...) == 0 then
		return load(source, "@" .. path, mode or "bt")
	end
	return load(source, "@" .. path, mode or "bt", (...))
end

function dofile(path)
	local chunk, problem = loadfile(path)
	if not chunk then
		error(problem, 2)
	end
	return chunk()
end

package.loaded._G = _G
for _, name in ipairs({ "string", "table", "math", "utf8", "coroutine", "io", "os", "debug", "package" }) do
	package.loaded[name] = _G[name]
end

function require(name)
	local loaded = package.loaded[name]
	if loaded ~= nil then
		return loaded
	end
	local preload = package.preload[name]
	if preload then
		local value = preload(name)
		if value == nil then
			value = true
		end
		package.loaded[name] = value
		return value
	end
	local file = name:gsub("%.", "/")
	local tried = {}
	for template in package.path:gmatch("[^;]+") do
		local path = template:gsub("%?", file)
		local handle = io_open(path, "rb")
		if handle then
			handle:close()
			local chunk, problem = loadfile(path)
			if not chunk then
				error(problem, 2)
			end
			local value = chunk(name, path)
			if value == nil then
				value = package.loaded[name] == nil and true or package.loaded[name]
			end
			package.loaded[name] = value
			return value
		end
		tried[#tried + 1] = "\n\tno file '" .. path .. "'"
	end
	error("module '" .. name .. "' not found:" .. table.concat(tried), 2)
end
