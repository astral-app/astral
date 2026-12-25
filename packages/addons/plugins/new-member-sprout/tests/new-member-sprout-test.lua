local decorator, pressed, tooltip
local now = 1795600000000
local members = {}
astral = {
	log = fn() end,
	settings = {
		switch = |_, _, default| -> default,
	},
	i18n = {
		t = |key| -> key,
	},
	time = {
		now_ms = || -> now,
		parse = calendar.parse,
	},
	ui = {
		decorate = fn(_, func, press)
			decorator, pressed = func, press
		end,
		tooltip = fn(text)
			tooltip = text
		end,
	},
	discord = {
		permission = {},
		member = |_, user| -> members[user],
		guild = || -> { roles = { iconic = { icon = "abc" } } },
		message = || -> nil,
	},
}
dofile(arg[2])
dofile(arg[1])

local old_guild = "709061970078335027"
local fn iso(ms)
	return os.date("!%Y-%m-%dT%H:%M:%S", ms // 1000) .. ".000000+00:00"
end

members.fresh = { roles = {}, joined_at = iso(now - 2 * 24 * 3600 * 1000) }
members.old = { roles = {}, joined_at = iso(now - 9 * 24 * 3600 * 1000) }
members.rejoined = { roles = {}, joined_at = iso(now - 24 * 3600 * 1000), flags = 1 }
members.offset = { roles = {}, joined_at = "2026-11-23T12:00:00.000000+02:00" }

local sprout = decorator({ user_id = "fresh", guild_id = old_guild })
assert(sprout and sprout[1].icon == "sprout.png")
assert(decorator({ user_id = "old", guild_id = old_guild }) == nil)
assert(decorator({ user_id = "rejoined", guild_id = old_guild }) == nil)
assert(decorator({ user_id = "fresh" }) == nil)
local new_guild = tostring((now - 1420070400000) << 22)
assert(decorator({ user_id = "fresh", guild_id = new_guild }) == nil)
assert(decorator({ user_id = "offset", guild_id = old_guild }) != nil)
assert(sprout[1].action == "sprout")
pressed({ user_id = "fresh" }, "sprout")
assert(tooltip == "NEW_HERE")
members.decorated = { roles = { "iconic" }, joined_at = iso(now - 2 * 24 * 3600 * 1000) }
assert(decorator({ user_id = "decorated", guild_id = old_guild }) == nil)
print("new-member-sprout ok")
