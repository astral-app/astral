local values, patchers, changes, refreshes = {}, {}, {}, 0

astral = {
	i18n = {
		t = |key| -> key,
	},
	settings = {
		values = values,
		number = fn(key, _, options)
			assert(options.min == 0 and options.max == 64)
			values[key] = options.default
		end,
		on_change = fn(key, func)
			changes[key] = func
		end,
	},
	ui = {
		patch = fn(selector, func)
			patchers[selector.source] = func
		end,
		refresh = fn()
			refreshes += 1
		end,
	},
}
dofile(arg[1])

local avatars = patchers["https://cdn.discordapp.com/avatars/"]
local members = patchers["https://cdn.discordapp.com/guilds/"]
assert(avatars and patchers["https://cdn.discordapp.com/embed/avatars/"] and members)

assert(avatars({ key = "1/abc.webp" }).radius == 8)
values.radius = 0
assert(avatars({ key = "1/abc.webp" }).radius == 0)
assert(members({ key = "2/users/1/avatars/abc.webp" }).radius == 0)
assert(members({ key = "2/users/1/banners/abc.webp" }) == nil)
changes.radius()
assert(refreshes == 1)
print("avatar-radius ok")
