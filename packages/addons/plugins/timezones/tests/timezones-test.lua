local settings, switches, buttons = {}, {}, {}
local decorate, press_name, relabel, build_chip, press_chip, menu, view
local requests, discord_requests, tooltips, toasts, timers = {}, {}, {}, {}, {}
local stored, secrets, files = { timezones = { anna = "Asia/Tokyo" } }, {}, {}
local redraws = 0
-- 2026-07-15 12:00 UTC, on a phone two hours ahead of UTC.
local now = 1784116800000
calendar.set_zone({ { 0, 120 } })

local fn section()
	return {
		switch = fn(_, key, _title, default)
			switches[key] = default
		end,
		button = fn(_, key, _title, callback)
			buttons[key] = callback
		end,
	}
end

local build = setmetatable({}, {
	__index = |_, kind| -> |first, second, third| -> {
		kind = kind,
		first = first,
		second = second,
		third = third,
	},
})

astral = {
	i18n = {
		t = |key| -> key,
		fold = string.lower,
		date = |milliseconds| -> $"date {milliseconds}",
	},
	Pill = fn(text)
		return {
			text = text,
			shaped = fn(self, shape)
				self.shape = shape
				return self
			end,
			on_press = fn(self, action)
				self.action = action
				return self
			end,
		}
	end,
	Shape = { Text = "text" },
	Target = { MessageAuthor = "author", ProfileName = "profile" },
	InsertNodeType = { View = "view", Text = "text" },
	Justify = { End = "end" },
	Align = { End = "end" },
	ButtonStyle = { Danger = "danger" },
	settings = { values = settings, section = section, on_change = fn() end },
	storage = {
		get = |key| -> stored[key],
		set = fn(key, value)
			stored[key] = value
		end,
	},
	secrets = {
		get = |key| -> secrets[key],
		set = fn(key, value)
			secrets[key] = value
		end,
	},
	files = {
		info = |name| -> files[name] and { modified = files[name].modified } or nil,
		read = |name| -> files[name]?.data,
		write = fn(name, data)
			files[name] = { data = data, modified = now }
		end,
	},
	snowflake = { timestamp = |id| -> tonumber(id) },
	time = {
		now_ms = || -> now,
		parts = calendar.parts,
		zone = calendar.zone,
		zones = || -> { "America/New_York", "America/Lima", "Asia/Tokyo", "Europe/London", "UTC" },
		after = fn(delay, callback)
			timers[#timers + 1] = { delay = delay, run = callback }
		end,
	},
	worker = { run = |work, argument, done| -> done(work(argument)) },
	net = {
		request = fn(options, callback)
			requests[#requests + 1] = { options = options, answer = callback }
		end,
	},
	discord = {
		me = || -> "me",
		stored = |_, key| -> key:match(":dm$") and { type = 1, recipient_ids = { "anna" } } or nil,
		request = fn(options, callback)
			discord_requests[#discord_requests + 1] = { options = options, answer = callback }
		end,
	},
	ui = {
		build = build,
		toast = fn(_, text)
			toasts[#toasts + 1] = text
		end,
		tooltip = fn(text)
			tooltips[#tooltips + 1] = text
		end,
		refresh = fn()
			redraws += 1
		end,
		decorate = fn(_, callback, on_press)
			decorate, press_name = callback, on_press
		end,
		relabel = fn(_, callback)
			relabel = callback
		end,
		insert = fn(_, callback, on_press)
			build_chip, press_chip = callback, on_press
		end,
		menu_action = fn(_, callback, options)
			menu = { press = callback, options = options }
		end,
		mount = fn(render, state, actions)
			view = { state = state, actions = actions, render = render }
			view.close = fn()
				view.is_closed = true
			end
			view.press = fn(action, value)
				local name, argument = action:match("^(%w+):?(.*)$")
				for field, changed in actions[name](state, value, argument) or {} do
					state[field] = changed
				end
			end
			return view
		end,
		web_auth = fn() end,
	},
}
dofile(arg[1])

local fn shown(user_id, fields)
	local node = { user_id = user_id, message_id = tostring(now), channel_id = "channel" }
	for name, value in fields or {} do
		node[name] = value
	end
	return decorate(node)?.text
end

-- The database is downloaded once a day and read from the phone in between.
assert(#requests == 1 and requests[1].options.url == "https://timezone.creations.works/list")
assert(shown("bob") == nil)
requests[1].answer({
	ok = true,
	body = '{"1":{"username":"x","timezone":"Europe/London"},"21":{"username":"y","timezone":"America/Lima"},"3":{"username":"z","timezone":null},"5":{"username":"v","timezone":"Europe/London"},"4":{"username":"w","timezone":"Mars/Base"}}',
})
assert(files.database.data:find("\n1=Europe/London\n", 1, true))
assert(redraws > 0)

-- Messages show the time that it was for their author.
assert(shown("1") == "(1:00 PM BST)")
assert(shown("21") == "(7:00 AM -05)")
-- 3 has no time zone, and 5 comes right after them.
assert(shown("5") == "(1:00 PM BST)")
assert(shown("3") == nil and shown("4") == nil and shown("nobody") == nil)
assert(shown("anna") == "(9:00 PM JST)")
settings.twentyFourHourFormat = true
settings.showDayOfWeek = true
assert(shown("anna") == "(DAY_3 21:00 JST)")
settings.showTimezoneInfo = false
assert(shown("anna") == "(DAY_3 21:00)")
settings.twentyFourHourFormat, settings.showDayOfWeek, settings.showTimezoneInfo = nil, nil, nil
assert(shown("anna", { message_id = "1784041200000" }) == "(12:00 AM JST)")
assert(shown("anna", { message_id = "1784084400000" }) == "(12:00 PM JST)")
settings.showMessageHeaderTime = false
assert(shown("anna") == nil)
settings.showMessageHeaderTime = nil
press_name({ user_id = "anna", message_id = tostring(now) })
assert(tooltips[1] == $"date {now + 7 * 3600000} (Asia/Tokyo)")

-- A clock that shows the same as yours is called local.
stored.timezones.carl = "Europe/Berlin"
assert(shown("carl") == "(LOCAL)")
settings.showLocalTimezone = true
assert(shown("carl") == "(2:00 PM CEST)")
settings.showLocalTimezone = nil

-- The database goes before your own choice, unless you say otherwise.
stored.timezones["1"] = "Asia/Tokyo"
assert(shown("1") == "(1:00 PM BST)")
settings.preferDatabaseOverLocal = false
assert(shown("1") == "(9:00 PM JST)" and shown("21") == "(7:00 AM -05)")
settings.preferDatabaseOverLocal = nil
settings.useDatabase = false
assert(shown("1") == "(9:00 PM JST)" and shown("21") == nil)
settings.useDatabase = nil

-- Your own messages.
stored.timezones.me = "America/New_York"
assert(shown("me") == "(8:00 AM EDT)")
settings.recipientTimezoneInDms = true
assert(shown("me", { channel_id = "dm" }) == "(9:00 PM JST)")
assert(shown("me") == "(8:00 AM EDT)")
settings.showOwnTimezone = false
assert(shown("me") == nil)
assert(shown("me", { channel_id = "dm" }) == "(9:00 PM JST)")
settings.recipientTimezoneInDms = nil

-- Profiles show the time now and draw it again each minute.
assert(build_chip() == nil)
relabel({ user_id = "anna" })
timers[1].run()
local chip = build_chip().children[1]
assert(chip.label == "9:00 PM JST" and chip.children[1].text == chip.label)
build_chip()
assert(#timers == 2 and timers[2].delay == 60000)
press_chip()
assert(tooltips[2] == tooltips[1])
relabel({ user_id = "me" })
assert(build_chip() == nil)
settings.showOwnTimezone = nil
assert(build_chip() != nil)
settings.showProfileTime = false
assert(build_chip() == nil)

-- The menu on a profile sets and deletes a time zone.
assert(menu.options.when({ user_id = "dora" }) and not menu.options.when({ guild_id = "guild" }))
local fn rows()
	local actions = {}
	for view.render(view.state).items as item do
		if item.kind == "row" then
			actions[#actions + 1] = item.first.action
		end
	end
	return table.concat(actions, " ")
end
menu.press({ user_id = "dora" })
assert(view.render(view.state).footer == nil)
assert(rows() == "region:America region:Asia region:Europe region:UTC")
view.press("region:America")
assert(rows() == "pick:America/New_York pick:America/Lima")
view.press("back")
view.press("search", "new york")
assert(rows() == "pick:America/New_York")
view.press("search", "nowhere")
assert(rows() == "")
view.press("region:UTC")
assert(rows() == "pick:UTC")
view.press("pick:America/New_York")
assert(view.is_closed and stored.timezones.dora == "America/New_York")
menu.press({ user_id = "dora" })
assert(#view.render(view.state).footer == 1)
view.press("delete")
assert(stored.timezones.dora == nil)

-- Saving your time zone signs in first, and again when the sign-in has expired.
buttons.setDatabaseTimezone()
view.press("pick:Asia/Tokyo")
assert(#discord_requests == 1 and #requests == 1)
discord_requests[1].answer({ ok = false, error = "declined" })
assert(#requests == 1)
buttons.setDatabaseTimezone()
view.press("pick:Asia/Tokyo")
local callback = "https://timezone.creations.works/auth/discord/callback?code=1"
discord_requests[2].answer({ ok = true, json = { location = callback } })
assert(requests[2].options.url == callback)
requests[2].answer({ ok = true, headers = { ["set-cookie"] = "session=abc; Path=/; HttpOnly" } })
assert(secrets.session == "session=abc")
local save = requests[3].options
assert(save.method == "POST" and save.url:match("/set$") and save.headers.Cookie == "session=abc")
assert(save.body == "timezone=Asia%2FTokyo")
requests[3].answer({ ok = true })
assert(toasts[#toasts] == "SAVED" and shown("me") == "(9:00 PM JST)")
buttons.resetDatabaseTimezone()
assert(requests[4].options.method == "DELETE")
requests[4].answer({ ok = false, status = 401 })
discord_requests[3].answer({ ok = true, json = { location = callback } })
requests[5].answer({ ok = false })
assert(toasts[#toasts] == "SIGN_IN_FAILED")
buttons.resetDatabaseTimezone()
requests[6].answer({ ok = true })
assert(toasts[#toasts] == "DELETED" and shown("me") == "(8:00 AM EDT)")

-- A failed or odd download keeps what the phone has.
buttons.refreshDatabase()
requests[7].answer({ ok = true, body = "<html></html>" })
assert(toasts[#toasts] == "FAILED" and shown("21") == "(7:00 AM -05)")
