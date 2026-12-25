local redraws = {}
local decorator, request_callback, requested, profile_callback
local values = {}
local retries = {}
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
		after = fn(delay, func)
			if delay >= 1000 then
				retries[#retries + 1] = func
			else
				func()
			end
		end,
	},
	net = {
		request = fn(options, func)
			requested = options.url
			request_callback = func
		end,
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
		refresh = fn(target)
			redraws[#redraws + 1] = target?.user or "everything"
		end,
	},
}
dofile(arg[1])
assert(decorator({ user_id = "1" }) == nil)
assert(requested:find("ids=1", 1, true))
request_callback({ ok = false, status = 503 })
assert(decorator({ user_id = "1" }) == nil and #retries == 1)
requested = nil
retries[1]()
assert(requested:find("ids=1", 1, true))
request_callback({ ok = true, status = 200, json = { ["1"] = { sets = { en = { "they" } } } } })
local text = decorator({ user_id = "1" })
assert(text.text == "• they/them" and text.shape == "text")
values.format = "capitalized"
values.style = "pill"
local shown = decorator({ user_id = "1" })
assert(shown.text == "They/Them" and shown.shape == nil)
values.style = "custom"
values.pillColor = "#FF0000"
assert(decorator({ user_id = "1" }).color_value == "#FF0000")
profile_callback({ ok = false, status = 429, json = { retry_after = 3 } })
assert(#retries == 2)
retries[2]()
profile_callback({ ok = true, status = 200, json = { user_profile = { pronouns = "fae/faer" } } })
values.priority = "discord"
values.format = "lowercase"
assert(decorator({ user_id = "1" }).text == "fae/faer")
decorator({ user_id = "me" })
request_callback({ ok = true, status = 200, json = { me = { sets = { en = { "he" } } } } })
values.showSelf = false
assert(decorator({ user_id = "me" }) == nil)
values.showSelf = true
values.priority = "pronoundb"
assert(decorator({ user_id = "me" }).text == "he/him")
assert(table.concat(redraws, " ") == "1 1 me", "an answer redraws the person it is about")
print("pronoundb ok")
