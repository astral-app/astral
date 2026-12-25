local label, press, options, added

astral = {
	i18n = { t = |key| -> key },
	client = {
		add_theme_picture = fn(address)
			added = address
			return true
		end,
	},
	ui = {
		menu_action = fn(text, func, given)
			label, press, options = text, func, given
		end,
	},
}

dofile(arg[1])

local shared = "https://cdn.discordapp.com/attachments/1/2/astral-theme.png?ex=1"
local other = "https://cdn.discordapp.com/attachments/1/2/cat.png"

assert(label == "ADD_THEME" and options.menus[1] == "media")
assert(options.when({ media = { other, shared } }))
assert(not options.when({ media = { other } }))
assert(not options.when({}))
press({ media = { other, shared } })
assert(added == shared, "adds the theme's picture, not the one beside it")
print("theme pictures ok")
