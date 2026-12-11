local decorator
astral = {
	log = fn() end,
	i18n = {
		t = fn(key)
			return english[key] or key
		end,
	},
	settings = {
		switch = fn(_, _, default)
			return default
		end,
		choice = fn(_, _, _, default)
			return default
		end,
	},
	ui = {
		decorate = fn(_, func)
			decorator = func
		end,
		relabel = fn() end,
	},
	discord = { permission = {} },
}
dofile(arg[2])
dofile(arg[1])

local pills = decorator({ user_id = "1" })
assert(#pills == 1 and pills[1].text == english.PILL, "one pill for an author")
astral.on_setting("showPill", false)
assert(decorator({ user_id = "1" }) == nil, "no pill when switched off")
print("SLUG ok")
