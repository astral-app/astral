os = nil
local now = 1764028800000
local menu
local buttons, switches, inserter, presser, gateway = {}, {}, nil, nil, nil
local requests, stored, toasts, sheets, auth = {}, {}, {}, {}, nil
local discord_requests, toast_calls = {}, {}
local refreshes = 0
local strings = {
	REVIEWDB = "ReviewDB",
	REVIEW_COUNT = "{count, plural, one {# review} other {# reviews}}",
	REVIEWS_FOR = "Reviews for @{name}",
	REVIEW_PLACEHOLDER = "Review @{name}",
	NO_REVIEWS = "No reviews yet",
	LOADING = "Loading reviews…",
	REVIEWS_TITLE = "Reviews",
	SUBMIT_REVIEW = "Submit review",
	LEAVE_A_REVIEW = "Leave a review",
	SIGN_IN_TO_REVIEW = "Sign in to leave a review",
	AUTHORIZE = "Authorize with ReviewDB",
	REAUTHORIZE = "Reauthorize with ReviewDB",
	LOGIN_SUCCESS = "Successfully authorized with ReviewDB.",
}
local fn sheet_handle(spec, handler)
	local handle = { spec = spec, handler = handler, closed = false }
	fn handle.update(_, next_spec)
		handle.spec = next_spec
	end
	fn handle.close()
		handle.closed = true
	end
	sheets[#sheets + 1] = handle
	return handle
end
local Section = {}
Section.__index = Section
fn Section.switch(_, key, _, default)
	switches[key] = default
	return default
end
fn Section.button(_, key, title, callback)
	buttons[key] = { title = title, callback = callback }
end
astral = {
	Align = { Center = "center", Start = "start" },
	Justify = { Center = "center" },
	InsertNodeType = { View = "view", Text = "text", Image = "image", Input = "input" },
	time = { now_ms = || -> now },
	log = fn() end,
	i18n = {
		t = |key| -> strings[key] or key,
	},
	settings = {
		section = |title| -> setmetatable({ title = title }, Section),
		get = fn(key, fallback)
			if switches[key] != nil then
				return switches[key]
			end
			return fallback
		end,
	},
	secrets = {
		get = |key| -> stored[key],
		set = fn(key, value)
			stored[key] = value
			return true
		end,
		delete = fn(key)
			stored[key] = nil
			return true
		end,
	},
	storage = {
		get = |key| -> stored[key],
		set = fn(key, value)
			stored[key] = value
		end,
	},
	net = {
		request = fn(options, callback)
			requests[#requests + 1] = { options = options, callback = callback }
		end,
	},
	json = {
		encode = |value| -> $"comment={tostring(value.comment)};vote={tostring(value.isUpvote)}",
	},
	ui = {
		toast = fn(title, text)
			toast_calls[#toast_calls + 1] = { title = title, text = text }
			toasts[#toasts + 1] = text
		end,
		sheet = sheet_handle,
		profile_tab = fn(label, build, on_press, options)
			inserter = { label = label, build = build, footer = options.footer }
			presser = on_press
		end,
		refresh = fn()
			refreshes += 1
		end,
		theme = || -> nil,
		menu_action = fn(label, func, options)
			menu = { label = label, fn = func, options = options }
		end,
		web_auth = fn(url, callback, func)
			auth = { url = url, callback = callback, fn = func }
		end,
		open = fn() end,
		confirm = fn(_, func)
			if func then
				func(true)
			end
		end,
	},
	discord = {
		request = fn(options, callback)
			discord_requests[#discord_requests + 1] = { options = options, callback = callback }
		end,
		user = |id| -> id == "42" and { username = "friend" } or nil,
		me = || -> "7",
	},
	events = {
		on = fn(_, func)
			gateway = func
		end,
	},
}
dofile(arg[1])

assert(menu.label == "SERVER_REVIEWS" and menu.options.icon == "res://ic_mana_star")
assert(menu.options.when({ title = "Main" }) == false)
assert(menu.options.when({ title = "The Botcave", guild_id = "5" }) == true)
local before = #sheets
menu.fn({ title = "The Botcave", guild_id = "5" })
assert(#sheets == before + 1)

assert(buttons.authorize.title == "Authorize with ReviewDB" and buttons.view_my_reviews and buttons.website)
assert(switches.notify_reviews == true and switches.hide_blocked_users == true and switches.hide_timestamps == false)
local before_ready = #sheets
buttons.view_my_reviews.callback()
assert(#sheets == before_ready + 1)
gateway({ type = astral.DispatchType.Ready, data = { user = { id = "7" } } })

assert(inserter.label == "Reviews")
assert(inserter.build({}) == nil)
local tab_requests = #requests
local page = inserter.build({ author_id = "42" })
assert(#requests == tab_requests + 1 and requests[#requests].options.url:find("/users/42/reviews?offset=0", 1, true))
assert(page.children[1].children[1].text == "Reviews for @friend")
assert(page.children[1].children[2].text == "Loading reviews…")
assert(page.background == 0xFF2B2D31 and page.radius == 12)
now += 300000
for _ = 1, 100 do
    assert(inserter.build({ author_id = "42" }).children[1].children[2].text == "Loading reviews…")
end
assert(#requests == tab_requests + 1)
requests[#requests].callback({
	ok = true,
	status = 200,
	json = {
		reviewCount = 7,
		reviews = {
			{ id = 0, type = 3, comment = "Be nice", sender = { username = "Warning" } },
			{ id = 1, type = 0, comment = "one", sender = { username = "a" } },
			{ id = 2, type = 0, comment = "two", sender = { username = "b" } },
			{ id = 3, type = 0, comment = "three", sender = { username = "c" } },
			{ id = 4, type = 0, comment = "four", sender = { username = "d" } },
			{ id = 5, type = 0, comment = "five", sender = { username = "e" } },
			{ id = 6, type = 0, comment = "six", sender = { username = "f" } },
		},
	},
})
assert(refreshes == 1)
page = inserter.build({ author_id = "42" })
assert(#requests == tab_requests + 1)
assert(page.children[1].children[2].text == "7 reviews")
assert(page.children[2].children[2].children[2].text == "Be nice")
local first = page.children[3]
assert(first.children[2].children[1].children[1].text == "a" and first.children[2].children[2].text == "one")
assert(first.long_action:match("^%d+%.actions%.%d+$") and #page.children == 8)

now += 299999
for _ = 1, 100 do
    assert(inserter.build({ author_id = "42" }).children[1].children[2].text == "7 reviews")
end
assert(#requests == tab_requests + 1)
now += 1
assert(inserter.build({ author_id = "42" }).children[1].children[2].text == "Loading reviews…")
assert(#requests == tab_requests + 2)
requests[#requests].callback({
	ok = true,
	status = 200,
	json = {
		reviewCount = 2,
		hasNextPage = false,
		reviews = {
			{ id = 0, type = 3, comment = "Be nice", sender = { username = "Warning" } },
			{
				id = 9,
				type = 0,
				comment = "great",
				score = 2,
				timestamp = 1764028800,
				sender = {
					username = "pal",
					discordID = "5",
					badges = {
						{ name = "Admin", icon = "https://cdn.discordapp.com/emojis/1.gif", description = "An admin." },
						{ name = "Pal", icon = "https://cdn.discordapp.com/emojis/2.png", description = "" },
						{ name = "Broken", icon = "javascript:alert(1)" },
					},
				},
			},
		},
	},
})
page = inserter.build({ author_id = "42" })
assert(page.children[1].children[2].text == "2 reviews")
local review = page.children[3]
local review_header = review.children[2].children[1].children
assert(review_header[1].text == "pal" and review_header[4].text == "Nov 25, 2025" and #review_header == 4)
assert(review_header[2].icon == "https://cdn.discordapp.com/emojis/1.gif" and review_header[2].width == 16)
presser({}, review_header[2].action)
assert(toast_calls[#toast_calls].title == "Admin" and toast_calls[#toast_calls].text == "An admin.")
presser({}, review_header[3].action)
assert(toast_calls[#toast_calls].title == "Pal" and toast_calls[#toast_calls].text == nil)
local footer = inserter.footer({ author_id = "42" })
local sign_in_button = footer.children[1]
assert(sign_in_button.children[1].text == "Sign in to leave a review")
assert(inserter.footer({ author_id = "7" }) == nil)

presser({}, review.children[2].children[3].children[1].action)
assert(toasts[#toasts] == "AUTHORIZE_TO_VOTE")

presser({}, sign_in_button.action)
local authorize = discord_requests[#discord_requests]
assert(authorize.options.method == "POST" and authorize.options.path:find("/oauth2/authorize?client_id=", 1, true))
authorize.callback({ ok = false, status = 0, error = "declined" })
assert(auth == nil and stored.token == nil)
presser({}, sign_in_button.action)
authorize = discord_requests[#discord_requests]
authorize.callback({ ok = false, status = 401 })
assert(auth.callback == "https://manti.vendicated.dev/api/reviewdb/auth")
auth.fn("https://manti.vendicated.dev/api/reviewdb/auth?code=abc")
requests[#requests].callback({ ok = true, status = 200, json = { token = "secret" } })
assert(stored.token == "secret" and buttons.authorize.title == "Reauthorize with ReviewDB")
requests[#requests].callback({ ok = true, status = 200, json = { discordID = "7", type = 0, lastReviewID = 3 } })

page = inserter.build({ author_id = "42" })
presser({}, page.children[3].children[2].children[3].children[1].action)
local voted = requests[#requests]
assert(voted.options.url:find("/reviews/9/vote", 1, true) and voted.options.method == "POST")
assert(voted.options.headers.Authorization == "secret")
voted.callback({ ok = true, status = 200, json = {} })
page = inserter.build({ author_id = "42" })
assert(page.children[3].children[2].children[3].children[2].text == "3")
footer = inserter.footer({ author_id = "42" })
assert(footer.children[1].text == "Leave a review")
local composer = footer.children[2].children
assert(composer[1].type == astral.InsertNodeType.Input and composer[1].placeholder == "Review @friend")
assert(composer[1].action == composer[2].action and composer[2].children[1].text == "Submit review")

presser({}, composer[1].action, "lovely person")
local put = requests[#requests]
assert(put.options.method == "PUT" and put.options.body == "comment=lovely person;vote=nil")
print("reviewdb ok")

local reauthorize_count = #discord_requests
buttons.authorize.callback()
local again = discord_requests[#discord_requests]
assert(#discord_requests == reauthorize_count + 1)
again.callback({
	ok = true,
	status = 200,
	json = { location = "https://manti.vendicated.dev/api/reviewdb/auth?code=fresh" },
})
assert(requests[#requests].options.url == "https://manti.vendicated.dev/api/reviewdb/auth?code=fresh&clientMod=enmity")
