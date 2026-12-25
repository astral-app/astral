local declared, listener, chosen, stored, add, added

astral = {
	i18n = { t = |key| -> key },
	client = {
		app_icons = || -> { supported = true, current = "AstralMidnightIcon", icons = { "AstralIcon", "AstralMidnightIcon" } },
		set_app_icon = fn(name)
			chosen = name
			return true
		end,
		add_home_icon = fn()
			added = true
			return true
		end,
	},
	settings = {
		option = |value, title| -> { value = value, title = title },
		choice = fn(key, _, options, default)
			declared = { key = key, options = options, default = default }
			return default
		end,
		set = fn(_, value)
			stored = value
		end,
		on_change = fn(_, func)
			listener = func
		end,
		button = fn(key, _, func)
			if key == "home_icon" then
				add = func
			end
		end,
	},
}

dofile(arg[1])

assert(declared.key == "icon" and #declared.options == 3, "offers Discord and both astral icons")
assert(declared.options[2].title == "astral" and declared.options[3].title == "astral Midnight", "names the icons")
assert(stored == "AstralMidnightIcon", "reflects the icon in use")
listener("discord")
assert(chosen == "", "Discord resets to the primary icon")
listener("AstralIcon")
assert(chosen == "AstralIcon", "applies the chosen icon")
add()
assert(added, "offers an icon with a picture of your own")
print("app-icons ok")
