local rewrite, released, requested
local intercepts = {}
local network
local timers = {}
local stored = {}
local logged
astral = {
	log = fn(message)
		logged = message
	end,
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
			if type(text) == "table" then
				return text
			end
			return { badges = { { id = "discord-badge" } }, premium_type = 2 }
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
assert(rewrite("https://cdn.discordapp.com/badge-icons/astral-badge-contributor.png") == "https://api.astral.llc/v1/badges/contributor.png?v=3", "a cached profile's badge icon loads before astral has fetched its badges")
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
assert(result.body.badges[1].icon == "astral-badge-sponsor_3", "the icon name carries the icon version so Discord's image cache drops old icons")
local url = rewrite($"https://cdn.discordapp.com/badge-icons/{result.body.badges[1].icon}.png")
assert(url == "https://api.astral.llc/v1/badges/sponsor.png")
assert(profile.request(request) == nil)
assert(profile.response(request, { status = 404, body = "{}" }) == nil)
local catalog = intercepts[2].response({ path = "/api/v9/users/@me/badges" }, { status = 200, body = "catalog" })
assert(#catalog.body.badges == 2 and catalog.body.badges[1].owned and catalog.body.badges[1].badge_id > 22, "the collection starts with astral's badges, as the profile does")
assert(catalog.body.badges[1].badge_id < 32768, "Discord drops a dragged badge with a larger number in the wrong place")
assert(catalog.body.badges[1].description == "CATALOG_DESCRIPTION")

local other = { id = "9", path = "/api/v9/users/77/badges" }
assert(intercepts[2].request(other) == "hold", "another user's collection waits for their astral badges")
assert(requested == "https://api.astral.llc/v1/users/77/badges")
network({ ok = true, status = 200, json = { badges = { { id = "contributor", description = "astral Contributor", icon = "https://api.astral.llc/v1/badges/contributor.png" } } } })
assert(released == "9")
local others = intercepts[2].response(other, { status = 200, body = "catalog" })
assert(#others.body.badges == 2 and others.body.badges[1].name == "astral Contributor", "another user's collection lists their astral badges")

local missing = { id = "11", path = "/api/v9/users/88/profile" }
assert(profile.request(missing) == "hold")
network({ ok = false, status = 404 })
assert(released == "11" and profile.request(missing) == nil, "someone without badges is remembered")

-- Arranging the badges: two of astral's, and Discord's 18 and 9 shown and 14 hidden.
timers = {}
intercepts = {}
dofile(arg[1])
local own_profile, collection, saving = table.unpack(intercepts)
local COLLECTION = { path = "/api/v9/users/@me/badges" }
local ids = {}

local fn badge(id)
	return { id = id, description = id, icon = $"https://api.astral.llc/v1/badges/{id}.png" }
end

local fn names(list)
	local shown = {}
	for _, entry in ipairs(list) do
		if not entry.hidden then
			shown[#shown + 1] = entry.name or tostring(entry.badge_id or entry.id)
		end
	end
	return table.concat(shown, " ")
end

local fn load_collection(shown, hidden)
	local badges = { { badge_id = 22, owned = false, hidden = false } }
	for _, number in ipairs(shown) do
		badges[#badges + 1] = { badge_id = number, owned = true, hidden = false }
	end
	for _, number in ipairs(hidden) do
		badges[#badges + 1] = { badge_id = number, owned = true, hidden = true }
	end
	local list = collection.response(COLLECTION, { status = 200, body = { badges = badges } }).body.badges
	for _, entry in ipairs(list) do
		if entry.name then
			ids[entry.name] = entry.badge_id
		end
	end
	return list
end

local fn load_profile(premium_type)
	local body = { premium_type = premium_type, badges = { { id = "18" }, { id = "9" } } }
	return names(own_profile.response(request, { status = 200, body = body }).body.badges)
end

local fn save(id, settings)
	return saving.request({ id = id, body = settings })
end

local plain = { id = "1", body = { display_order = { 18 } } }
assert(saving.request(plain) == nil, "without astral badges the request is left alone")

own_profile.request(request)
network({ ok = true, status = 200, json = { badges = { badge("sponsor"), badge("contributor") } } })
assert(names(load_collection({ 18, 9 }, { 14 })) == "sponsor contributor 22 18 9")
assert(load_profile(2) == "astral-sponsor astral-contributor 18 9")
local sponsor, contributor = ids.sponsor, ids.contributor
assert(sponsor != contributor)

local fn agree(id, settings)
	return saving.response({ id = id }, { status = 200, body = settings ?? {} })
end

local answer = save("2", { display_order = { 18, contributor, 9, sponsor } })
assert(answer.body == "{}", "moving only astral's badges changes nothing at Discord")
assert(names(load_collection({ 18, 9 }, { 14 })) == "sponsor contributor 22 18 9", "nothing is kept before Discord agreed")
assert(agree("2").body.display_order[2] == contributor, "Discord's app gets back what it asked for")
assert(names(load_collection({ 18, 9 }, { 14 })) == "22 18 contributor 9 sponsor", "the order is kept")
assert(load_profile(2) == "18 astral-contributor 9 astral-sponsor", "the profile has the same order")

answer = save("3", { display_order = { 18, contributor, 9 }, hidden_badges = { 14, sponsor } })
agree("3")
assert(answer.body == "{}", "hiding an astral badge changes nothing at Discord")
local hidden = load_collection({ 18, 9 }, { 14 })
assert(names(hidden) == "22 18 contributor 9")
assert(hidden[#hidden].name == "sponsor" and hidden[#hidden].hidden, "a hidden badge can be shown again")
assert(load_profile(2) == "18 astral-contributor 9", "a hidden badge leaves the profile")

answer = save("4", { display_order = { 9, contributor, 18 } })
assert(table.concat(answer.body.display_order, " ") == "9 18", "Discord gets the new order of its own badges only")
assert(saving.response({ id = "4" }, { status = 400, body = {} }) == nil)
assert(names(load_collection({ 18, 9 }, { 14 })) == "22 18 contributor 9")
assert(#stored.layout.shown == 1 and stored.layout.shown[1].before == 1 and stored.layout.hidden["astral-sponsor"], "a refused change is not kept")

save("5", { display_order = { 9, 18, contributor } })
local saved = agree("5", { display_order = { 9, 18 }, hidden_badges = { 14 } })
assert(table.concat(saved.body.display_order, " ") == $"9 18 {contributor}")
assert(stored.layout.shown[1].before == 2 and stored.layout.hidden["astral-sponsor"], "a hidden badge stays hidden when only the order changes")

load_profile(0)
load_collection({ 18, 9 }, { 14 })
answer = save("7", { display_order = { 18, 9, 14 }, hidden_badges = { contributor, sponsor } })
assert(answer.body.display_order == nil and #answer.body.hidden_badges == 0, "without Nitro Discord refuses an order, so showing its badge again sends none")
answer = save("8", { display_order = { 9, 18 } })
assert(answer.body.display_order, "a real change of order is still Discord's to refuse")

load_profile(2)
answer = save("9", { display_order = { 18, 9, 14 }, hidden_badges = {} })
assert(#answer.body.display_order == 3, "with Nitro the place of a badge shown again is sent")

-- Another addon's badge, 12000: first from one whose hooks run later, then from one whose hooks run earlier.
stored.layout = nil
load_collection({ 18, 9 }, { 14 })
assert(save("10", { display_order = { 12000, 18, contributor, 9, sponsor } }) == nil, "the later addon takes everyone's badges out")
agree("10")
assert(names(load_collection({ 18, 9 }, { 14 })) == "22 18 contributor 9 sponsor", "a later addon's badges don't count: they are not there yet")

load_collection({ 12000, 18, 9 }, { 14 })
answer = save("11", { display_order = { 12000, contributor, 18, 9 }, hidden_badges = { 14, sponsor } })
assert(answer.body == "{}", "the last addon takes everyone's badges out")
agree("11")
assert(names(load_collection({ 12000, 18, 9 }, { 14 })) == "22 12000 contributor 18 9", "an earlier addon's badges count")

local fn restart()
	stored.layout = nil
	timers = {}
	intercepts = {}
	dofile(arg[1])
	own_profile, collection, saving = table.unpack(intercepts)
end

local fn answer_lookup()
	network({ ok = true, status = 200, json = { badges = { badge("sponsor"), badge("contributor") } } })
end

local fn plain_collection(shown, stowed)
	local badges = {}
	for _, number in ipairs(shown) do
		badges[#badges + 1] = { badge_id = number, owned = true, hidden = false }
	end
	for _, number in ipairs(stowed) do
		badges[#badges + 1] = { badge_id = number, owned = true, hidden = true }
	end
	return collection.response(COLLECTION, { status = 200, body = { badges = badges } })
end

restart()
own_profile.request(request)
answer_lookup()
local account = astral.storage.account
astral.storage.account = {
	get = || -> error("no account has signed in yet"),
	set = || -> error("no account has signed in yet"),
}
assert(load_profile(2) == "astral-sponsor astral-contributor 18 9", "badges show before the account has signed in")
assert(names(load_collection({ 18, 9 }, { 14 })) == "sponsor contributor 22 18 9")
save("12", { display_order = { 18, ids.contributor, 9, ids.sponsor } })
assert(#agree("12").body.display_order == 4, "an arrangement that can't be kept doesn't stop the addon")
assert(logged == "Failed to keep the badge arrangement:")
astral.storage.account = account

restart()
own_profile.request(request)
stored.layout = { shown = { { id = "astral-contributor", before = 1 } }, hidden = { ["astral-sponsor"] = true } }
assert(plain_collection({ 18, 9 }, { 14 }) == nil)
answer_lookup()
answer = save("13", { display_order = { 9, 18 }, hidden_badges = {} })
assert(#answer.body.display_order == 2 and #answer.body.hidden_badges == 0)
agree("13")
assert(#stored.layout.shown == 1 and stored.layout.shown[1].before == 1, "a badge Discord never listed keeps its place")
assert(stored.layout.hidden["astral-sponsor"], "a badge Discord never listed stays hidden")
load_collection({ 9, 18 }, {})
save("14", { hidden_badges = {}, display_order = { ids.sponsor, 9, 18, ids.contributor } })
agree("14")
assert(#stored.layout.shown == 2 and next(stored.layout.hidden) == nil, "a listed badge follows the request")

save("15", { display_order = { 18, 9 } })
agree("15", { display_order = { 9, 18 } })
assert(#stored.layout.shown == 0)
save("16", { display_order = { 9, 18 } })
assert(#agree("16", { display_order = { 12000, 9, 18 } }).body.display_order == 3, "badges another addon put back stay in the answer")

restart()
own_profile.request(request)
assert(own_profile.response(request, { status = 200, body = { badges = {} } }) == nil)
answer_lookup()
load_collection({ 18, 9 }, { 14 })
answer = save("17", { display_order = { 18, 9, 14 }, hidden_badges = { ids.sponsor } })
assert(answer.body.display_order == nil, "an account without Nitro is known before its addon badges are")

local me = astral.discord.me
astral.discord.me = || -> "43"
own_profile.request({ id = "18", path = "/api/v9/users/43/profile" })
answer_lookup()
answer = save("18", { display_order = { 18, 9 } })
assert(#answer.body.display_order == 2, "another account's order is not compared with the last one's")
astral.discord.me = me
