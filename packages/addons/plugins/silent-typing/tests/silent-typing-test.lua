local intercept, registered
local inserts, toasts, closed, haptics = {}, {}, {}, {}
local refreshes = 0
local docked = false

astral = {
	log = fn() end,
	discord = { permission = {} },
	i18n = { t = |key| -> key },
	settings = { get = || -> nil },
	ui = {
		insert = fn(id, _, build, on_press)
			inserts[id] = { build = build, press = on_press }
		end,
		register_composer_button = fn(key, label, icon)
			registered = { key = key, label = label, icon = icon }
		end,
		composer_in_pill = || -> docked,
		toast_show = fn(spec, on_event)
			toasts[#toasts + 1] = { spec = spec, on_event = on_event }
			return #toasts
		end,
		toast_close = fn(id)
			closed[#closed + 1] = id
		end,
		haptic = fn(strength)
			haptics[#haptics + 1] = strength
		end,
		refresh = fn()
			refreshes += 1
		end,
	},
	net = {
		intercept = fn(spec)
			intercept = spec
		end,
	},
}
dofile(arg[2])
dofile(arg[1])

local typing = { method = "POST", path = "/api/v9/channels/1234/typing", headers = {} }
local fn button()
	return inserts["composer.expressions"].build({})
end
local fn press()
	inserts["composer.expressions"].press({}, "toggle")
end

assert(intercept.method == "POST")
assert(typing.path:match(intercept.path), "matches the typing call")
assert(not ("/api/v9/channels/1234/messages"):match(intercept.path), "leaves message sends alone")
assert(registered.key == "toggle" and registered.label == "SILENT_TYPING", "names the button in astral settings")
assert(registered.icon == "res://ic_mana_eye_slash")

assert(intercept.request(typing).status == 204, "hides typing from the start")
local hidden_button = button()
assert(hidden_button.label == "DISABLE_SILENT_TYPING", "reads out what a tap does")
assert(hidden_button.children[1].icon == "res://ic_mana_eye_slash")
assert(hidden_button.children[1].color == 0xFF949CF7, "tints the eye while typing is hidden")

press()
assert(intercept.request(typing) == nil, "sends typing once toggled off")
local shown_button = button()
assert(shown_button.label == "ENABLE_SILENT_TYPING")
assert(shown_button.children[1].icon == "res://ic_mana_eye")
assert(shown_button.children[1].color == 0xFFABACB2, "draws the eye in Discord's grey while typing shows")
assert(#toasts == 1 and toasts[1].spec.title == "SILENT_TYPING" and toasts[1].spec.content == "TOGGLED_OFF")
assert(haptics[1] == "light" and refreshes == 1)

press()
assert(intercept.request(typing).status == 204, "hides typing again")
assert(closed[1] == 1, "closes the last toast instead of stacking another")
assert(#toasts == 2 and toasts[2].spec.content == "TOGGLED_ON")

toasts[2].on_event("closed")
press()
assert(#closed == 1, "leaves a toast that already closed alone")
assert(#toasts == 3 and toasts[3].spec.content == "TOGGLED_OFF")

astral.on_setting("showButton", false)
assert(refreshes == 4, "redraws the chat input when Show button changes")
assert(button() == nil, "hides the toggle with Show button off")
assert(intercept.request(typing).status == 204, "always hides typing with Show button off")

astral.on_setting("showButton", true)
assert(button() != nil, "brings the toggle back with Show button on")
assert(intercept.request(typing) == nil, "follows the toggle again with Show button on")

docked = true
local fn docked_button()
	return inserts["chat-input-container"].build({})
end
assert(button() == nil, "leaves the chat input row once moved into the dock")
assert(docked_button().children[1].icon == "res://ic_mana_eye", "draws the dock button for the current state")
inserts["chat-input-container"].press({}, "toggle")
assert(docked_button().children[1].icon == "res://ic_mana_eye_slash", "toggles from the dock")
assert(docked_button().children[1].color == 0xFF949CF7, "tints the dock button while typing is hidden")
assert(intercept.request(typing).status == 204)
print("silent-typing ok")
