local intercept, rewrite, released
local intercepts = {}
local network
local timers = {}
local stored = {}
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
			if type(text) == "table" then
				return text
			end
			return { badges = {} }
		end,
		encode = |value| -> value,
		array = || -> {},
	},
	storage = {
		account = {
			get = |key| -> stored[key],
			set = fn(key, value)
				stored[key] = value
			end,
		},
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
assert(catalog.body.badges[2].badge_id < 32768, "Discord drops a dragged badge with a larger number in the wrong place")

-- astral's own badge, 10000, is already in the lists, because the built-in badges run first.
local COLLECTION = { path = "/api/v9/users/@me/badges" }

local fn load_collection()
	local list = {
		{ badge_id = 10000, owned = true, hidden = false },
		{ badge_id = 18, owned = true, hidden = false },
		{ badge_id = 14, owned = true, hidden = true },
	}
	return intercepts[2].response(COLLECTION, { status = 200, body = { badges = list } }).body.badges
end

local fn numbers(list)
	local shown = {}
	for _, entry in ipairs(list) do
		shown[#shown + 1] = tostring(entry.badge_id) .. (entry.hidden and "h" or "")
	end
	return table.concat(shown, " ")
end

local saving = intercepts[3]
local list = load_collection()
local first, second = list[4].badge_id, list[5].badge_id
assert(first >= 12000 and first != second)
local answer = saving.request({ id = "20", body = { display_order = { first, 10000, 18 }, hidden_badges = { 14, second } } })
assert(answer.body == "{}", "no addon's badge reaches Discord, astral's own included")
local agreed = saving.response({ id = "20" }, { status = 200, body = { display_order = {}, hidden_badges = { 14 } } })
assert(agreed.body.display_order[1] == first and agreed.body.hidden_badges[2] == second)
assert(numbers(load_collection()) == $"{first} 10000 18 14h {second}h", "the arrangement is kept")

-- A profile Discord kept from the last launch asks for its icons before anything was fetched.
local kept = {}
for _, badge in ipairs(result.body.badges) do
	kept[#kept + 1] = $"https://cdn.discordapp.com/badge-icons/{badge.icon}.png?size=48"
end
rewrite = nil
dofile(arg[1])
local pictures = { rewrite(kept[1]), rewrite(kept[2]) }
table.sort(pictures)
assert(pictures[1] == "https://api.domi-btnr.dev/clientmodbadges/badges/Vencord/Contributor" and pictures[2] == "https://example.com/d.png")
assert(rewrite("https://cdn.discordapp.com/badge-icons/astral-cross-mod-1.png") == nil, "a name from an older version is left alone")
print("cross-mod-badges ok")
