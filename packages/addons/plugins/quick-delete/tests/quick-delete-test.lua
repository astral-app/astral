local values = {}
local patches = {}
local presses = {}
local timers = {}
local nodes = {
	[1] = { identifier = "alert-scroll:delete-message-10", children = { 2, 4 } },
	[2] = { children = { 3 } },
	[3] = { identifier = "alert-action:{}:{}-17347601242933347220", children = {} },
	[4] = { identifier = "alert-action:{}:{}-12548048713797217947", children = {} },
	[5] = { children = {} },
}
local clock = 0
astral = {
	i18n = { t = |key| -> key },
	log = fn() end,
	settings = {
		switch = fn(key, _label, default)
			values[key] = default
		end,
		get = |key| -> values[key],
	},
	time = {
		now_ms = || -> clock,
		after = fn(_ms, func)
			timers[#timers + 1] = func
		end,
	},
	ui = {
		node = |id| -> nodes[id],
		patch = fn(selector, func)
			patches[selector.id] = func
		end,
		press = fn(id)
			presses[#presses + 1] = id
			return true
		end,
	},
}
dofile(arg[1])

local fn show(dialog, key, node)
	local result = patches[dialog]({ key = key, node = node })
	assert(result == nil, "leaves the dialog's look alone")
	for timers as timer do
		timer()
	end
	timers = {}
end

local DELETE <const> = "alert-scroll:delete-message-"
local EMBEDS <const> = "alert-scroll:suppress-embeds-"
assert(values.messages == true and values.embeds == true, "confirms both dialogs by default")

show(DELETE, "10", 1)
assert(#presses == 1 and presses[1] == nodes[3].identifier, "presses the dialog's first button, which confirms")
show(DELETE, "10", 1)
assert(#presses == 1, "a dialog drawn twice is confirmed once")
clock += 5000
show(DELETE, "10", 1)
assert(#presses == 2, "the same message can be confirmed again later")
show(DELETE, "11", 1)
assert(#presses == 3, "another message is confirmed at once")

show(EMBEDS, "10", 1)
assert(#presses == 4, "confirms removing embeds")
show(EMBEDS, "12", 5)
show(EMBEDS, "13", 99)
assert(#presses == 4, "a dialog without buttons, or one that is gone, is left alone")

values.messages = false
show(DELETE, "14", 1)
assert(#presses == 4, "the message dialog stays when its switch is off")
show(EMBEDS, "14", 1)
assert(#presses == 5, "each switch covers its own dialog")
values.embeds = false
show(EMBEDS, "15", 1)
assert(#presses == 5, "the embed dialog stays when its switch is off")
