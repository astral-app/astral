local intercept, rewrite, released
local intercepts = {}
local network
local timers = {}
astral = {
	log = fn() end,
	i18n = {
		t = || -> "{mod}: {name}",
	},
	discord = {
		me = || -> "42",
	},
	json = {
		decode = fn(text)
			if text == "catalog" then
				return { badges = { { badge_id = 22 } } }
			end
			return { badges = {} }
		end,
		encode = |value| -> value,
		array = || -> {},
	},
	net = {
		HOLD = "hold",
		intercept = fn(definition)
			intercept = intercept or definition
			intercepts[#intercepts + 1] = definition
		end,
		request = fn(_, func)
			network = func
		end,
		release = fn(id)
			released = id
		end,
	},
	time = {
		after = fn(delay, func)
			timers[#timers + 1] = { delay = delay, run = func }
		end,
	},
	ui = {
		image_rewrite = fn(_, func)
			rewrite = func
		end,
	},
}
dofile(arg[1])
local request = { id = "7", path = "/api/v9/users/42/profile" }
assert(intercept.request(request) == "hold")
assert(timers[1].delay == 1500 and released == nil)
timers[1].run()
assert(released == "7")
network({ ok = false, status = 503 })
assert(intercept.request(request) == nil)
assert(intercept.response(request, { status = 200, body = "{}" }) == nil)
timers[2].run()
released = nil
assert(intercept.request(request) == "hold")
network({
	ok = true,
	status = 200,
	json = { Vencord = { "Contributor" }, Equicord = { { name = "Donor", badge = "https://example.com/d.png" } } },
})
assert(released == "7")
local result = intercept.response(request, { status = 200, body = "{}" })
assert(#result.body.badges == 2)
local icon = result.body.badges[1].icon
local url = rewrite($"https://cdn.discordapp.com/badge-icons/{icon}.png")
assert(url and (url:find("example.com", 1, true) or url:find("clientmodbadges", 1, true)))
assert(
	result.body.badges[1].description == "Vencord: Contributor"
		or result.body.badges[2].description == "Vencord: Contributor"
)
assert(intercept.request(request) == nil)
local catalog = intercepts[2].response({ path = "/api/v9/users/@me/badges" }, { status = 200, body = "catalog" })
assert(#catalog.body.badges == 3 and catalog.body.badges[2].owned and catalog.body.badges[2].badge_id > 22)
assert(catalog.body.badges[2].description == "{mod}: {name}")
print("cross-mod-badges ok")
