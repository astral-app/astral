local composer, build, gateway, change
local dock_size = 0
local timers, refreshes, full_refreshes = {}, 0, 0
local composer_text = ""
local values = {}
astral = {
	i18n = {
		t = |key| -> key,
	},
	settings = {
		values = values,
		section = fn()
			return {
				switch = fn(_, key, _, default)
					values[key] = default
				end,
			}
		end,
		on_change = fn(_, func)
			change = func
		end,
	},
	time = {
		after = fn(_, func)
			timers[#timers + 1] = func
		end,
	},
	ui = {
		composer = fn(func)
			composer = func
		end,
		insert = fn(_, func)
			build = func
		end,
		refresh = fn(target)
			refreshes += 1
			full_refreshes += target and 0 or 1
		end,
		composer_text = || -> composer_text,
		composer_dock_size = || -> dock_size,
	},
	events = {
		on = fn(_, func)
			gateway = func
		end,
	},
	Event = { Gateway = "gateway" },
	discord = {
		me = || -> "1",
		user = || -> { premium_type = 0 },
	},
}
dofile(arg[1])

local fn flush()
	local pending = timers
	timers = {}
	for _, func in ipairs(pending) do
		func()
	end
end

assert(build() == nil)
composer_text = "hi 👋"
composer("hi 👋")
composer("hi 👋")
assert(#timers == 2)
flush()
assert(refreshes == 1 and full_refreshes == 0 and #timers == 1)
local row = build()
local pill = row.children[1]
assert(row.absolute and pill.children[1].text == "5/2000")
assert(row.margin[2] == -26)
dock_size = 2
assert(build().margin[2] == -64)
dock_size = 0
assert(pill.children[1].color == 0xFFF2F3F5)
composer(string.rep("a", 1200))
assert(build().children[1].children[1].color == 0xFFFEE75C)
gateway({ type = astral.DispatchType.Ready, data = { user = { premium_type = 2 } } })
assert(build().children[1].children[1].text == "1200/4000" and build().children[1].children[1].color == 0xFFF2F3F5)
composer(string.rep("a", 3700))
assert(build().children[1].children[1].color == 0xFFED4245)
values.colorEffects = false
change()
assert(build().children[1].children[1].color == 0xFF5865F2)
composer_text = ""
flush()
assert(build() == nil and refreshes > 1)
print("character-counter ok")
