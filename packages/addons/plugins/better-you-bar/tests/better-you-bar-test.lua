local HIDDEN = 1 << 17
local LISTED, FOLDED = "100000000000000001", "100000000000000002"
local values, defaults, listeners = {}, {}, {}
local inserts, patches, presses, timers, opened = {}, {}, {}, {}, {}
local on_rail = { [$"navigation.server:{LISTED}"] = true }
local choices
local is_you_open = false
local app_background = { angle = 0, colors = { 0xFF102030, 0xFF405060 } }
local fn define(key, default)
	defaults[key] = default
	values[key] = default
end
local names = { [LISTED] = "Listed", [FOLDED] = "Folded" }
local stored = {
	{ key = "a", value = { id = "1", type = 0, position = 0, flags = HIDDEN } },
	{ key = "b", value = { id = "2", type = 2, position = 1, flags = 0 } },
	{ key = "c", value = { id = "3", type = 0, position = 5, flags = 0 } },
	{ key = "d", value = { id = "4", type = 0, position = 3 } },
}
local fn later(task)
	timers[#timers + 1] = || -> assert(coroutine.resume(task))
end
local fn start(func, ...)
	coroutine.wrap(func)(...)
end
local fn wait_for(check)
	local task = coroutine.running()
	for _ = 1, 2 do
		local found = check()
		if found then
			return found
		end
		later(task)
		coroutine.yield()
	end
	return check()
end
astral = {
	async = start,
	InsertNodeType = { View = "view", Image = "image", Native = "native" },
	InsertPosition = { Start = "start", End = "end" },
	Justify = { Center = "center" },
	Align = { Center = "center" },
	i18n = { t = |key| -> key },
	discord = {
		guilds = || -> { { id = LISTED, name = "Listed" }, { id = FOLDED, name = "Folded" } },
		guild = |id| -> names[id] and { id = id, name = names[id] } or nil,
		stored_scan = fn(store, guild)
			assert(store == "channels" and guild == FOLDED)
			return stored
		end,
	},
	settings = {
		values = values,
		option = |value, title, subtitle| -> { value = value, title = title, subtitle = subtitle },
		section = fn()
			return {
				switch = |_, key, _title, default| -> define(key, default),
				text = |_, key, _title, default| -> define(key, default),
				choice = fn(_, key, _title, options, default)
					define(key, default)
					if key == "starTarget" then
						choices = options
					end
				end,
			}
		end,
		on_change = fn(key, func)
			listeners[key] = func
		end,
	},
	ui = {
		wait_for = wait_for,
		insert = fn(selector, build, pressed)
			inserts[#inserts + 1] = { selector = selector, build = build, pressed = pressed }
		end,
		patch = fn(selector, func)
			patches[selector.id] = { selector = selector, func = func }
		end,
		press = fn(id, options)
			presses[#presses + 1] = { id = id, after = options?.after, label = options?.label, string = options?.string }
			if id == "you_tab_settings_button" then
				return is_you_open
			end
			return not id:find("^navigation.server:") or on_rail[id] == true
		end,
		open_channel = fn(id)
			opened[#opened + 1] = id
		end,
		app_background = || -> app_background,
		refresh = fn() end,
	},
}
dofile(arg[1])

local messages, favorites, gear, picture = table.unpack(inserts)
assert(#inserts == 4)
for _, insert in ipairs({ messages, favorites }) do
	assert(insert.selector.id == "you_bar_notifications_button" and insert.selector.path == "^", "anchors beside the notifications button")
end
assert(gear.selector.path == "^^", "the gear sits in the row around, after the bell")

assert(messages.build({}) == nil, "the messages button is off by default")
values.showDirectMessages = true
local star, settings = favorites.build({}), gear.build({})
assert(messages.build({}).position == astral.InsertPosition.Start and star.position == astral.InsertPosition.Start, "puts messages and the star before the bell")
assert(settings.position == astral.InsertPosition.End, "puts the gear after the bell")
assert(messages.build({}).label == "DIRECT_MESSAGES" and star.label == "FAVORITES" and settings.label == "SETTINGS", "labels each button for accessibility")
assert(star.background == "surface" and settings.background == "surface", "draws the bell's box under a gradient theme")
app_background = nil
assert(favorites.build({}).background == nil and gear.build({}).background == nil, "and no box under a plain one, like the bell")
assert(star.children[1].icon == "res://ic_mana_star", "draws Discord's star")
assert(settings.children[1].icon == "res://ic_mana_settings", "draws Discord's gear")

messages.pressed({}, "messages")
assert(presses[1].id == "navigation.messages" and presses[1].after == nil, "opens the direct messages")

favorites.pressed({}, star.action)
assert(presses[2].id == "navigation.messages" and presses[2].after == 1, "the star presses the Favorites button beside Direct Messages")
assert(presses[2].label == "FAVORITES" and presses[2].string == "FAVORITES", "only when that button reads Favorites, so a server is never opened instead")
assert(#timers == 0, "the star needs one press")

gear.pressed({}, settings.action)
assert(presses[3].id == "you_bar_profile_button", "the gear opens the You screen first")
assert(#timers == 1, "waits for the You screen")
is_you_open = true
timers[1]()
assert(presses[4].id == "you_tab_settings_button" and presses[5].id == presses[4].id, "then presses its Settings button")
assert(#timers == 1, "stops after the last press")

assert(#choices == 3 and choices[1].value == "favorites" and choices[2].title == "Listed", "offers Favorites and every server")
values.starTarget = LISTED
assert(favorites.build({}).label == "Listed", "names the chosen server")
favorites.pressed({}, "favorites")
assert(presses[6].id == $"navigation.server:{LISTED}" and #opened == 0, "presses the server in the guild bar")
values.starTarget = FOLDED
favorites.pressed({}, "favorites")
assert(#opened == 1 and opened[1] == "4", "opens the first readable text channel of a server that is out of reach")
stored = {}
favorites.pressed({}, "favorites")
assert(#opened == 1, "opens nothing when no channel is known")
values.starTarget = "100000000000000003"
assert(favorites.build({}).label == "FAVORITES", "goes back to Favorites after leaving the server")

values.showFavorites = false
assert(favorites.build({}) == nil, "hides the star when its switch is off")
assert(gear.build({}) ~= nil, "keeps the gear when only the star is off")
values.showSettings = false
assert(gear.build({}) == nil, "hides the gear when its switch is off")

local bell, plate = patches["you_bar_notifications_button"], patches["you-bar-card"]
assert(bell.func({}) == nil)
values.hideNotifications = true
local opacity = bell.func({}).opacity
assert(opacity > 0.01 and opacity < 0.05, "the bell is out of sight and still takes touches")

assert(plate.selector.path == "+" and plate.func({}) == nil and picture.build({}) == nil, "Discord's nameplate stays by default")
values.background = "none"
assert(plate.func({}).hidden and picture.build({}) == nil)
values.background = "image"
for _, address in ipairs({ "", "http://example.com/a.png", "not a link" }) do
	values.backgroundImage = address
	assert(plate.func({}) == nil and picture.build({}) == nil, "the nameplate stays until there is an https picture")
end
values.backgroundImage = " https://example.com/a.png "
assert(plate.func({}).hidden)
local layer = picture.build({})
assert(layer.children[1].icon == "https://example.com/a.png" and layer.children[1].cover)
assert(layer.props.opacity > 0 and layer.props.opacity < 0.5, "Discord's own bar shows through the picture")

for key in pairs(defaults) do
	assert(listeners[key], $"redraws when {key} changes")
end

messages.pressed({}, "unknown")
assert(#presses == 8, "ignores actions it did not add")
