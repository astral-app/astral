local values, stored, toasts, opened = {}, {}, {}, nil
local timers, intervals, foreground, requests = {}, {}, nil, {}
astral = {
	log = fn() end,
	i18n = {
		t = fn(key, vars)
			if key == "OUTAGE_BODY" then
				return $"{vars.name} ({vars.status})"
			end
			return key
		end,
	},
	settings = {
		values = values,
		switch = fn(key, _, default)
			values[key] = default
		end,
	},
	storage = {
		get = |key| -> stored[key],
		set = fn(key, value)
			stored[key] = value
		end,
	},
	toasts = {
		show = fn(options)
			toasts[#toasts + 1] = options
		end,
	},
	net = {
		request = fn(options, callback)
			requests[#requests + 1] = { options = options, callback = callback }
		end,
	},
	ui = {
		open = fn(url)
			opened = url
		end,
	},
	time = {
		after = fn(ms, func)
			timers[#timers + 1] = { ms = ms, fn = func }
		end,
		every = fn(ms, func)
			intervals[#intervals + 1] = { ms = ms, fn = func }
		end,
	},
	events = {
		on = fn(_, func)
			foreground = func
		end,
	},
	Event = { AppForeground = "app.foreground" },
}
dofile(arg[1])

local fn incident(id, impact)
	return {
		id = id,
		name = $"API {id}",
		status = "investigating",
		impact = impact,
		shortlink = $"https://stspg.io/{id}",
	}
end

assert(timers[1].ms == 15000 and intervals[1].ms == 300000 and foreground != nil)
timers[1].fn()
requests[1].callback({
	status = 200,
	json = { incidents = { incident("a", "major"), incident("b", "minor"), { id = 1 } } },
})
assert(#toasts == 1 and toasts[1].content == "API a (investigating)" and stored.announced[1] == "a")
toasts[1].buttons[1].on_press()
assert(opened == "https://stspg.io/a")
intervals[1].fn()
requests[2].callback({ status = 200, json = { incidents = { incident("a", "major") } } })
assert(#toasts == 1)
values.minor = true
foreground()
requests[3].callback({ status = 200, json = { incidents = { incident("a", "major"), incident("b", "minor") } } })
assert(#toasts == 2 and stored.announced[1] == "b" and stored.announced[2] == "a")
foreground()
requests[4].callback({ status = 503 })
assert(#toasts == 2)
print("discord-status ok")
