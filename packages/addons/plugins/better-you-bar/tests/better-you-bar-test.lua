local values = { showFavorites = true, showSettings = true }
local inserts = {}
local presses = {}
local timers = {}
local listeners = {}
astral = {
	InsertNodeType = { View = "view", Image = "image" },
	InsertPosition = { Start = "start" },
	Justify = { Center = "center" },
	Align = { Center = "center" },
	i18n = { t = |key| -> key },
	settings = {
		values = values,
		switch = fn() end,
		on_change = fn(key, func)
			listeners[key] = func
		end,
	},
	time = {
		after = fn(ms, func)
			timers[#timers + 1] = { ms = ms, func = func }
		end,
	},
	ui = {
		insert = fn(selector, build, pressed)
			inserts[#inserts + 1] = { selector = selector, build = build, pressed = pressed }
		end,
		press = fn(id, options)
			presses[#presses + 1] = { id = id, after = options?.after, label = options?.label, string = options?.string }
		end,
		refresh = fn() end,
	},
}
dofile(arg[1])

assert(#inserts == 2, "adds one insert per shortcut")
for inserts as insert do
	assert(insert.selector.id == "you_bar_notifications_button" and insert.selector.path == "^", "anchors beside the notifications button")
end

local favorites = inserts[1].build({})
local settings = inserts[2].build({})
assert(favorites.position == astral.InsertPosition.Start and settings.position == astral.InsertPosition.Start, "puts both buttons before the bell")
assert(favorites.label == "FAVORITES" and settings.label == "SETTINGS", "labels each button for accessibility")
assert(favorites.children[1].icon == "res://ic_mana_star", "draws Discord's star")
assert(settings.children[1].icon == "res://ic_mana_settings", "draws Discord's gear")

inserts[1].pressed({}, favorites.action)
assert(presses[1].id == "navigation.messages" and presses[1].after == 1, "the star presses the Favorites button beside Direct Messages")
assert(presses[1].label == "FAVORITES" and presses[1].string == "FAVORITES", "only when that button reads Favorites, so a server is never opened instead")
assert(#timers == 0, "the star needs one press")

inserts[2].pressed({}, settings.action)
assert(presses[2].id == "you_bar_profile_button", "the gear opens the You screen first")
assert(#timers == 1 and timers[1].ms > 0, "waits for the You screen before the next press")
timers[1].func()
assert(presses[3].id == "you_tab_settings_button", "then presses its Settings button")
assert(#timers == 1, "stops after the last press")

values.showFavorites = false
assert(inserts[1].build({}) == nil, "hides the star when its switch is off")
assert(inserts[2].build({}) ~= nil, "keeps the gear when only the star is off")
values.showSettings = false
assert(inserts[2].build({}) == nil, "hides the gear when its switch is off")
assert(listeners.showFavorites and listeners.showSettings, "redraws when either switch changes")

inserts[1].pressed({}, "unknown")
assert(#presses == 3, "ignores actions it did not add")
