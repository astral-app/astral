local decorator, request_callback, requested, profile_callback
local values = {}
local fn pill(text)
	local built = { text = text }
	return setmetatable(built, {
		__index = {
			shaped = fn(self, shape)
				self.shape = shape
				return self
			end,
			color = fn(self, color)
				self.color_value = color
				return self
			end,
		},
	})
end
astral = {
	log = fn() end,
	i18n = {
		t = |key| -> ({ PRONOUN_HE = "He/Him", PRONOUN_THEY = "They/Them" })[key] or key,
	},
	Pill = pill,
	Shape = { Text = "text", Pill = "pill" },
	Target = { MessageAuthor = "message.author" },
	settings = {
		get = fn(key, fallback)
			if values[key] == nil then
				return fallback
			end
			return values[key]
		end,
		option = |value| -> value,
		section = fn()
			local noop = fn() end
			return { choice = noop, color = noop, switch = noop }
		end,
	},
	time = {
		after = fn(_, func)
			func()
		end,
	},
	net = {
		request = fn(options, func)
			requested = options.url
			request_callback = func
		end,
	},
	json = {
		decode = |text| -> text:find("fae/faer", 1, true) and { user_profile = { pronouns = "fae/faer" } } or nil,
	},
	discord = {
		me = || -> "me",
		request = fn(_, func)
			profile_callback = func
		end,
	},
	ui = {
		decorate = fn(_, func)
			decorator = func
		end,
		refresh = fn() end,
	},
}
dofile(arg[1])
assert(decorator({ user_id = "1" }) == nil)
assert(requested:find("ids=1", 1, true))
request_callback({ json = { ["1"] = { sets = { en = { "they" } } } } })
local text = decorator({ user_id = "1" })
assert(text.text == "• they/them" and text.shape == "text")
values.format = "capitalized"
values.style = "pill"
local shown = decorator({ user_id = "1" })
assert(shown.text == "They/Them" and shown.shape == nil)
values.style = "custom"
values.pillColor = "#FF0000"
assert(decorator({ user_id = "1" }).color_value == "#FF0000")
profile_callback({ ok = true, body = '{"user_profile":{"pronouns":"fae/faer"}}' })
values.priority = "discord"
values.format = "lowercase"
assert(decorator({ user_id = "1" }).text == "fae/faer")
decorator({ user_id = "me" })
request_callback({ json = { me = { sets = { en = { "he" } } } } })
values.showSelf = false
assert(decorator({ user_id = "me" }) == nil)
values.showSelf = true
values.priority = "pronoundb"
assert(decorator({ user_id = "me" }).text == "he/him")
print("pronoundb ok")
