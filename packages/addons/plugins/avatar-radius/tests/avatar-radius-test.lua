local values, patchers = {}, {}

astral = {
	Fact = { Key = "key" },
	i18n = {
		t = |key| -> key,
	},
	settings = {
		values = values,
		number = fn(key, _, options)
			assert(options.min == 0 and options.max == 64)
			values[key] = options.default
		end,
	},
	ui = {
		patch = fn(selector, func)
			patchers[selector.source] = func
		end,
	},
}
dofile(arg[1])

local avatars = patchers["https://cdn.discordapp.com/avatars/"]
local members = patchers["https://cdn.discordapp.com/guilds/"]
assert(avatars and patchers["https://cdn.discordapp.com/embed/avatars/"] and members)

for _, rule in ipairs({ avatars, members }) do
	assert(rule.radius.setting == "radius" and rule.radius.default == 8)
end
assert(avatars.when == nil)
assert(members.when[1].fact == "key" and members.when[1].contains == "/avatars/")
print("avatar-radius ok")
