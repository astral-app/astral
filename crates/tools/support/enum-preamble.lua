local enums = dofile(arg[1])
property = dofile((arg[0]:match("^(.*)/") or ".") .. "/property.lua")
local with_utilities = dofile((arg[0]:match("^(.*)/") or ".") .. "/test-utilities.lua")()

for _, name in ipairs({ "base64", "base32", "base58", "crypto", "url", "xml", "bigint", "buffer", "canvas" }) do
	rawset(_G, name, require("pluto:" .. name))
end

local pluto_regex = require("pluto:regex")
local test_regex = {}
test_regex.__index = test_regex

function test_regex.new(source)
	local slashed = source:match("^/.+/%a*$") and source or "/" .. source .. "/"
	return setmetatable({ source = source, compiled = pluto_regex.new(slashed) }, test_regex)
end

function test_regex:match(text)
	return self.compiled:match(text) or nil
end

function test_regex:search(text, offset)
	return self.compiled:search(text, offset)
end

function test_regex:replace(text, replacement)
	return self.compiled:replace(text, replacement)
end

function test_regex:substitute(text, replacement)
	return self.compiled:substitute(text, (replacement:gsub("%$&", "$0")))
end

rawset(_G, "regex", test_regex)

local pluto_json = require("pluto:json")

rawset(_G, "snapshot", function(name, kind, spec)
	local path = os.getenv("ASTRAL_SNAPSHOT_FILE")
	if path == nil then
		return
	end
	local file = assert(io.open(path, "a"))
	file:write(pluto_json.encode({ name = name, kind = kind, spec = spec }), "\n")
	file:close()
end)

local function with_enums(value)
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
with_utilities(current_astral)

setmetatable(_G, {
	__index = function(_, key)
		if key == "astral" then
			return current_astral
		end
	end,
	__newindex = function(globals, key, value)
		if key ~= "astral" then
			rawset(globals, key, value)
			return
		end
		if type(value) == "table" then
			with_enums(value)
			with_utilities(value)
		end
		current_astral = value
	end,
})

local platform = arg[5] or "ios"
local system_dofile = dofile

local function with_platform(source)
	if not source:find("ASTRAL_IOS", 1, true) and not source:find("ASTRAL_ANDROID", 1, true) then
		return source
	end
	return ("$define ASTRAL_IOS = %s $define ASTRAL_ANDROID = %s "):format(platform == "ios", platform == "android") .. source
end

dofile = function(path)
	local file = path and io.open(path, "rb")
	if not file then
		return system_dofile(path)
	end
	local source = file:read("a")
	file:close()
	local chunk, problem = load(with_platform(source), "@" .. path)
	if not chunk then
		error(problem, 2)
	end
	return chunk()
end

ASTRAL_TEST_PLATFORM = platform

local test = arg[2]
arg = { [0] = test, arg[3], arg[4] }
dofile(test)
