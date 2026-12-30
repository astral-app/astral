local values, patchers, changes, gateway, redraws = {}, {}, {}, nil, {}

astral = {
	cache = {
		lru = fn()
			local entries = {}
			return {
				get = |_, key| -> entries[key],
				has = |_, key| -> entries[key] != nil,
				set = fn(_, key, value)
					entries[key] = value
				end,
				delete = fn(_, key)
					entries[key] = nil
				end,
			}
		end,
	},
	i18n = { t = |key| -> key },
	Event = { Gateway = "gateway" },
	events = {
		on = fn(_, func)
			gateway = func
		end,
	},
	settings = {
		values = values,
		switch = fn(key, _, default)
			values[key] = default
		end,
		number = fn(key, _, options)
			values[key] = options.default
		end,
		on_change = fn(key, func)
			changes[key] = func
		end,
	},
	ui = {
		patch = fn(selector, func)
			patchers[selector.source .. (selector.path or "")] = func
		end,
		refresh = fn(target)
			redraws[#redraws + 1] = target?.user or "everything"
		end,
	},
}
dofile(arg[1])

local ring = patchers["https://cdn.discordapp.com/avatars/"]
local members = patchers["https://cdn.discordapp.com/guilds/"]
local dot = patchers["res://rn_status_^"]

gateway({
	type = astral.DispatchType.Ready,
	data = {
		user = { id = "1" },
		sessions = { { session_id = "a", status = "idle" }, { session_id = "all", status = "dnd" } },
		merged_presences = {
			friends = { { user_id = "2", status = "online" } },
			guilds = { { { user = { id = "3" }, status = "offline" } } },
		},
	},
})
assert(#redraws == 1 and redraws[1] == "everything")
assert(ring({ key = "1/hash.webp" }).border_color == 0xFFF23F43)
assert(ring({ key = "2/hash.webp" }).border_width == 2)
assert(ring({ key = "2/hash.webp" }).no_holes == true)
local offline = ring({ key = "3/hash.webp" })
assert(offline.border_color == nil and offline.border_width == nil)
assert(offline.no_holes == true, "no gap stays where the hidden dot was")
values.offline = true
assert(ring({ key = "3/hash.webp" }).border_color == 0xFF80848E)

gateway({ type = astral.DispatchType.PresenceUpdate, data = { user = { id = "2" }, status = "online", activities = { { type = 1 } } } })
assert(ring({ key = "2/hash.webp" }).border_color == 0xFF593695)
assert(#redraws == 2 and redraws[2] == "2")
for index = 1, 20 do
	gateway({
		type = astral.DispatchType.PresenceUpdate,
		data = { user = { id = "2" }, status = "online", activities = { { type = 1, name = $"song {index}" } } },
	})
end
gateway({ type = astral.DispatchType.SessionsReplace, data = { { session_id = "all", status = "dnd" } } })
assert(#redraws == 2, "a song change redraws nobody")
gateway({ type = astral.DispatchType.SessionsReplace, data = { { session_id = "all", status = "idle" } } })
assert(#redraws == 3 and redraws[3] == "1")
assert(members({ key = "9/users/2/avatars/hash.webp" }).border_color == 0xFF593695)
assert(ring({ key = "4/hash.webp" }).border_color == nil)

assert(dot({}).hidden == true)
values.keepDot = true
assert(dot({}) == nil)
assert(ring({ key = "2/hash.webp" }).no_holes == false)
changes.thickness()
assert(redraws[#redraws] == "everything")
print("better-status-indicators ok")
