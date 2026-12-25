local rewrite, released, requested
local intercepts = {}
local network
local timers = {}
astral = {
	log = fn() end,
	i18n = {
		t = |key| -> key,
	},
	discord = {
		me = || -> "42",
	},
	json = {
		decode = fn(text)
			if text == "catalog" then
				return { badges = { { badge_id = 22 } } }
			end
			return { badges = { { id = "discord-badge" } } }
		end,
		encode = |value| -> value,
		array = || -> {},
	},
	net = {
		HOLD = "hold",
		intercept = fn(definition)
			intercepts[#intercepts + 1] = definition
		end,
		request = fn(options, func)
			requested = options.url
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
assert(rewrite("https://cdn.discordapp.com/badge-icons/astral-badge-contributor.png") == "https://api.astral.llc/v1/badges/contributor.png?v=2", "a cached profile's badge icon loads before astral has fetched its badges")
local profile = intercepts[1]
local request = { id = "7", path = "/api/v9/users/42/profile" }
assert(profile.request(request) == "hold")
assert(requested == "https://api.astral.llc/v1/users/42/badges")
assert(timers[1].delay == 1500 and released == nil)
timers[1].run()
assert(released == "7", "the profile opens without its badges when the server is slow")
network({ ok = false, status = 503 })
assert(profile.request(request) == nil, "a server that just failed is not asked again right away")
assert(profile.response(request, { status = 200, body = "{}" }) == nil)
timers[2].run()
released = nil
assert(profile.request(request) == "hold", "a failed lookup is tried again")
network({
	ok = true,
	status = 200,
	json = {
		badges = {
			{ id = "sponsor", description = "astral Sponsor", icon = "https://api.astral.llc/v1/badges/sponsor.png" },
			{ id = "broken" },
		},
	},
})
assert(released == "7")
local result = profile.response(request, { status = 200, body = "{}" })
assert(#result.body.badges == 2)
assert(result.body.badges[1].id == "astral-sponsor" and result.body.badges[2].id == "discord-badge")
assert(result.body.badges[1].description == "astral Sponsor")
assert(result.body.badges[1].icon == "astral-badge-sponsor_2", "the icon name carries the icon version so Discord's image cache drops old icons")
local url = rewrite($"https://cdn.discordapp.com/badge-icons/{result.body.badges[1].icon}.png")
assert(url == "https://api.astral.llc/v1/badges/sponsor.png")
assert(profile.request(request) == nil)
assert(profile.response(request, { status = 404, body = "{}" }) == nil)
local catalog = intercepts[2].response({ path = "/api/v9/users/@me/badges" }, { status = 200, body = "catalog" })
assert(#catalog.body.badges == 2 and catalog.body.badges[2].owned and catalog.body.badges[2].badge_id > 22)
assert(catalog.body.badges[2].description == "CATALOG_DESCRIPTION")

local other = { id = "9", path = "/api/v9/users/77/badges" }
assert(intercepts[2].request(other) == "hold", "another user's collection waits for their astral badges")
assert(requested == "https://api.astral.llc/v1/users/77/badges")
network({ ok = true, status = 200, json = { badges = { { id = "contributor", description = "astral Contributor", icon = "https://api.astral.llc/v1/badges/contributor.png" } } } })
assert(released == "9")
local others = intercepts[2].response(other, { status = 200, body = "catalog" })
assert(#others.body.badges == 2 and others.body.badges[2].name == "astral Contributor", "another user's collection lists their astral badges")

local missing = { id = "11", path = "/api/v9/users/88/profile" }
assert(profile.request(missing) == "hold")
network({ ok = false, status = 404 })
assert(released == "11" and profile.request(missing) == nil, "someone without badges is remembered")
