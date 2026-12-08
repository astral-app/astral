local open
local shown
local handler
astral = {
	log = fn() end,
	discord = { permission = {} },
	ButtonStyle = { Primary = "primary" },
	i18n = {
		t = fn(key)
			return english[key] or key
		end,
	},
	settings = {
		button = fn(_, _, func)
			open = func
		end,
	},
	ui = {
		build = {
			text = |text| -> { text = text },
			buttons = |entries| -> { buttons = entries },
		},
		sheet = fn(spec, func)
			shown, handler = spec, func
			return 1
		end,
		sheet_update = fn(_, spec)
			shown = spec
		end,
		sheet_close = fn() end,
	},
}
dofile(arg[2])
dofile(arg[1])

open()
assert(shown.items[1].text == english.COUNT:format(0), "starts at zero")
handler("add", "")
handler("add", "")
assert(shown.items[1].text == english.COUNT:format(2), "add counts up")
handler("reset", "")
assert(shown.items[1].text == english.COUNT:format(0), "reset goes back to zero")
print("SLUG ok")
