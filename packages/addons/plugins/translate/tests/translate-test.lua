local previous_path = package.path
package.path = arg[1]:gsub("main.lua$", "?.lua;") .. previous_path

local values = { display = "inline" }
local requests = {}
local storage = {}
local action
local actions = {}
local copied
local web_auth
local toast
local displayed = {}
local buttons = {}
local message_content = "hello world"
local now_milliseconds = 1000000

local strings = {
	TRANSLATE = "Translate",
	TRANSLATED = "Translated",
	TRANSLATE_ERROR = "Translate Error",
	SHOW_ORIGINAL = "Show Original",
	LOGIN_COMPLETED = "Discord login completed",
	ACCOUNT_DISCONNECTED = "Discord account disconnected",
}
astral = {
	i18n = {
		languages = { "tlh", "de-AT", "en-US" },
		t = |key| -> strings[key] or key,
	},
	settings = {
		choice = fn(key, _title, _choices, default)
			values[key] = values[key] or default
			return values[key]
		end,
		switch = fn(key, _title, default)
			values[key] ??= default
			return values[key]
		end,
		text = fn(key, _title, default)
			values[key] ??= default
			return values[key]
		end,
		button = fn(key, _title, callback)
			buttons[key] = callback
		end,
		set = fn(key, value)
			values[key] = value
		end,
		get = fn(key, fallback)
			if values[key] == nil then
				return fallback
			end
			return values[key]
		end,
	},
	time = {
		now_ms = || -> now_milliseconds,
	},
	secrets = {
		get = |key| -> storage[key] != "" and storage[key] or nil,
		set = fn(key, value)
			storage[key] = value
			return true
		end,
		delete = fn(key)
			storage[key] = ""
			return true
		end,
	},
	storage = {
		get = fn(key, fallback)
			if storage[key] == nil then
				return fallback
			end
			return storage[key]
		end,
		set = fn(key, value)
			storage[key] = value
		end,
	},
	discord = {
		permission = {},
		message = || -> { content = message_content },
	},
	ui = {
		message_action = fn(label, callback, options)
			actions[label] = { callback = callback, when = options?.when }
			if label == "Translate" then
				action = callback
			end
		end,
		copy = fn(text)
			copied = text
		end,
		toast = fn(title, message)
			toast = { title = title, message = message }
		end,
		web_auth = fn(url, callback_url, callback)
			web_auth = { url = url, callbackURL = callback_url, callback = callback }
			return 77
		end,
		cancel_web_auth = fn(request)
			assert(request == 77)
		end,
	},
	messages = {
		set_text = fn(_channel, message, text, options)
			displayed[message] = text and { text = text, note = options?.note } or nil
		end,
		get_text = |message| -> displayed[message] and displayed[message].text,
	},
	net = {
		request = fn(options, callback)
			requests[#requests + 1] = { options = options, callback = callback }
			return #requests
		end,
	},
}

dofile(arg[2])
dofile(arg[1])

assert(values.target == "de", "translates into the phone's language until another is picked")
values.target = "en"

local node = { channel_id = "1", message_id = "2" }
action(node)
assert(#requests == 1)
assert(requests[1].options.url:find("clients5.google.com/translate_a/t", 1, true))
assert(requests[1].options.url:find("q=hello%20world", 1, true))
requests[1].callback({ ok = true, json = { { "bonjour", "en" } } })
assert(displayed["2"].text == "hello world\nbonjour" and displayed["2"].note == "en -> en")
assert(actions["Show Original"].when(node) and not actions.Translate.when(node))
actions["Show Original"].callback(node)
assert(displayed["2"] == nil and #requests == 1)

toast = nil
action(node)
requests[2].callback({ ok = false })
assert(#requests == 3)
assert(requests[3].options.url:find("api.mymemory.translated.net/get", 1, true))
assert(requests[3].options.url:find("langpair=autodetect%7Cen", 1, true))
requests[3].callback({
	ok = true,
	json = { responseStatus = 200, responseData = { translatedText = "hola" } },
})
assert(displayed["2"].text == "hello world\nhola")
displayed = {}

toast = nil
action(node)
requests[#requests].callback({ ok = true, json = { { string.rep("é", 4000), "en" } } })
assert(displayed["2"] == nil and toast.title == "Translated")
table.remove(requests)
displayed = {}

values.service = "mymemory"
values.source = "fr"
values.target = "de"
action(node)
assert(requests[4].options.url:find("langpair=fr%7Cde", 1, true))
requests[4].callback({
	ok = true,
	json = { responseStatus = 403, responseData = { translatedText = "invalid" } },
})
assert(toast.title == "Translate Error")

local fn decoded_query(request)
	return (request.options.url:match("&q=(.*)$"):gsub(
		"%%(%x%x)",
			|hex| -> string.char(tonumber(hex, 16))
	))
end

local fn answer(request, text)
	request.callback({
		ok = true,
		json = { responseStatus = 200, responseData = { translatedText = text } },
	})
end

local special = {
	"<@200000000000000001>",
	"<#400000000000000001>",
	"<:Partyblob:500000000000000001>",
	"<t:1700000000:R>",
	"</play now:600000000000000001>",
	"`let x = 1`",
	"```lua\nprint(1)\n```",
	"https://example.com/a?b=c",
	"⟦7⟧",
	"@here",
}
values.fixedWords = "iron keep, Mia, Iron"
message_content = $"hey {table.concat(special, " and ")} go to Iron Keep with mia, not miami"
local before_kept = #requests
action(node)
local kept_query = decoded_query(requests[before_kept + 1])
assert(
	not kept_query:find("00000000", 1, true) and not kept_query:find("example", 1, true),
	"codes stay on the phone"
)
assert(not kept_query:lower():find("iron", 1, true) and kept_query:find("not miami", 1, true))
answer(requests[before_kept + 1], kept_query:upper())
assert(
	displayed["2"].text
		== $"{message_content}\nHEY {table.concat(special, " AND ")} GO TO Iron Keep WITH mia, NOT MIAMI",
	"codes and fixed words come back as they were"
)
displayed = {}

message_content = "ask <@200000000000000001> about <#400000000000000001> today"
local before_lost = #requests
action(node)
answer(requests[before_lost + 1], "FRAG NACH ⟦2⟧ HEUTE")
assert(decoded_query(requests[before_lost + 2]) == "ask")
answer(requests[before_lost + 2], "FRAG")
assert(decoded_query(requests[before_lost + 3]) == "about ⟦2⟧ today")
answer(requests[before_lost + 3], "NACH ⟦ 2 ⟧ HEUTE")
assert(
	displayed["2"].text == $"{message_content}\nFRAG <@200000000000000001> NACH <#400000000000000001> HEUTE",
	"a lost code goes back where it was"
)
displayed = {}

message_content = "<@200000000000000001> `code`!"
local before_nothing = #requests
action(node)
assert(
	#requests == before_nothing and toast.message == "NO_TEXT",
	"a message of codes has nothing to translate"
)

message_content = string.rep("x", 396) .. "<@200000000000000001>" .. "tail"
local before_cut = #requests
action(node)
local first_cut = decoded_query(requests[before_cut + 1])
assert(first_cut == string.rep("x", 396), "a mark is never cut in two")
answer(requests[before_cut + 1], "X")
answer(requests[before_cut + 2], decoded_query(requests[before_cut + 2]))
assert(displayed["2"].text:sub(-27) == "\nX<@200000000000000001>tail")
displayed = {}

buttons.shareFixedWords()
assert(copied == "translate-fixed-words: iron keep, Mia, Iron")
message_content = "for you:\ntranslate-fixed-words: Nova, mia , Old Mill\nthanks"
assert(actions.ADD_FIXED_WORDS.when(node))
actions.ADD_FIXED_WORDS.callback(node)
assert(values.fixedWords == "iron keep, Mia, Iron, Nova, Old Mill")
message_content = "translate-fixed-words are neat"
assert(not actions.ADD_FIXED_WORDS.when(node))
values.fixedWords = ""

local before_long_message = #requests
message_content = string.rep("長い文です。", 30) .. "\n\n" .. string.rep("x", 100)
action(node)
local queries = {}
for index = before_long_message + 1, before_long_message + 2 do
	local query = decoded_query(requests[index])
	assert(#query <= 400 and utf8.len(query), "pieces hold whole characters")
	queries[#queries + 1] = query
	requests[index].callback({
		ok = true,
		json = { responseStatus = 200, responseData = { translatedText = query:upper() } },
	})
end
assert(#requests == before_long_message + 2)
assert(queries[1]:sub(-3) == "。", "a long text is cut at the end of a sentence")
assert(displayed["2"].text == $"{message_content}\n{message_content:upper()}")
displayed = {}

values.service = "google"
message_content = string.rep("長", 520)
local before_google = #requests
action(node)
requests[before_google + 1].callback({ ok = true, json = { { "one", "ja" } } })
requests[before_google + 2].callback({ ok = true, json = { { "two", "ja" } } })
assert(displayed["2"].text:sub(-6) == "onetwo" and #requests == before_google + 2)
displayed = {}
values.service = "mymemory"

local before_huge_message = #requests
message_content = string.rep("x", 16001)
action(node)
assert(#requests == before_huge_message and toast.message == "TOO_LONG")

astral.on_setting("account_action", "connect")
assert(web_auth.url == "https://translate.unbound.rip/auth/login")
assert(web_auth.callbackURL == "https://translate.unbound.rip/auth/callback")
web_auth.callback(
	"https://translate.unbound.rip/auth/callback?code=oauth-code&state=oauth-state",
	"session=oauth-cookie",
	nil
)
assert(
	requests[#requests].options.url == "https://translate.unbound.rip/auth/callback?code=oauth-code&state=oauth-state"
)
assert(requests[#requests].options.method == "GET")
assert(requests[#requests].options.headers.Accept == "application/json")
assert(requests[#requests].options.headers.Cookie == "session=oauth-cookie")
requests[#requests].callback({
	ok = true,
	json = { accessToken = "access-1", refreshToken = "refresh-1", expiresIn = 3600 },
})
assert(
	storage.access_token == "access-1"
		and storage.refresh_token == "refresh-1"
		and storage.expires_in == 3600
)
assert(storage.expires_at_ms == 4600000)
assert(toast.title == "Translate" and toast.message == "Discord login completed")

message_content = "bonjour"
values.service = "auto"
action(node)
local first_translate_index = #requests
assert(requests[first_translate_index].options.url == "https://translate.unbound.rip/translate")
assert(requests[first_translate_index].options.headers.Authorization == "Bearer access-1")
assert(requests[first_translate_index].options.body:find('"q":"bonjour"', 1, true))
assert(requests[first_translate_index].options.body:find('"source":"fr"', 1, true))
assert(requests[first_translate_index].options.body:find('"target":"de"', 1, true))

action(node)
local second_translate_index = #requests
assert(requests[second_translate_index].options.url == "https://translate.unbound.rip/translate")
assert(requests[second_translate_index].options.headers.Authorization == "Bearer access-1")

requests[first_translate_index].callback({ status = 401, ok = false })
local refresh_index = #requests
assert(requests[refresh_index].options.url == "https://translate.unbound.rip/auth/refresh")
assert(requests[refresh_index].options.method == "POST")
assert(requests[refresh_index].options.headers["Content-Type"] == "application/json")
assert(requests[refresh_index].options.body:find('"refreshToken":"refresh-1"', 1, true))
requests[second_translate_index].callback({ status = 401, ok = false })
assert(#requests == refresh_index)
requests[refresh_index].callback({
	ok = true,
	json = { accessToken = "access-2", refreshToken = "refresh-2", expiresIn = 3600 },
})
local first_retry_index = refresh_index + 1
local second_retry_index = refresh_index + 2
assert(requests[first_retry_index].options.url == "https://translate.unbound.rip/translate")
assert(requests[first_retry_index].options.headers.Authorization == "Bearer access-2")
assert(requests[second_retry_index].options.url == "https://translate.unbound.rip/translate")
assert(requests[second_retry_index].options.headers.Authorization == "Bearer access-2")
requests[first_retry_index].callback({
	ok = true,
	json = { translations = { { translatedText = "guten tag", detectedSourceLanguage = "fr" } } },
})
requests[second_retry_index].callback({
	ok = true,
	json = { translations = { { translatedText = "guten tag", detectedSourceLanguage = "fr" } } },
})
assert(displayed["2"].text:find("guten tag", 1, true))

displayed = {}
action(node)
local cached_translate_index = #requests
assert(requests[cached_translate_index].options.url == "https://translate.unbound.rip/translate")
assert(requests[cached_translate_index].options.headers.Authorization == "Bearer access-2")
requests[cached_translate_index].callback({
	ok = true,
	json = { translations = { { translatedText = "guten tag", detectedSourceLanguage = "fr" } } },
})

now_milliseconds = storage.expires_at_ms - 10000
displayed = {}
action(node)
local proactive_refresh_index = #requests
assert(requests[proactive_refresh_index].options.url == "https://translate.unbound.rip/auth/refresh")
requests[proactive_refresh_index].callback({
	ok = true,
	json = { accessToken = "access-3", refreshToken = "refresh-3", expiresIn = 3600 },
})
local proactive_translate_index = #requests
assert(requests[proactive_translate_index].options.url == "https://translate.unbound.rip/translate")
assert(requests[proactive_translate_index].options.headers.Authorization == "Bearer access-3")
requests[proactive_translate_index].callback({
	ok = true,
	json = { translations = { { translatedText = "guten tag", detectedSourceLanguage = "fr" } } },
})

astral.on_setting("account_action", "disconnect")
assert(
	storage.access_token == ""
		and storage.refresh_token == ""
		and storage.expires_in == 0
		and storage.expires_at_ms == 0
)
assert(toast.title == "Translate" and toast.message == "Discord account disconnected")

astral.on_setting("account_action", "connect")
web_auth.callback(
	"https://translate.unbound.rip/auth/callback?code=late&state=late",
	"session=late",
	nil
)
local pending_login_index = #requests
assert(requests[pending_login_index].options.url:find("/auth/callback", 1, true))
astral.on_setting("account_action", "disconnect")
requests[pending_login_index].callback({
	ok = true,
	json = { accessToken = "stale-access", refreshToken = "stale-refresh", expiresIn = 3600 },
})
assert(storage.access_token == "" and storage.refresh_token == "" and storage.expires_at_ms == 0)

astral.on_setting("account_action", "connect")
local before_cancelled_callback = #requests
astral.on_setting("account_action", "disconnect")
web_auth.callback(
	"https://translate.unbound.rip/auth/callback?code=cancelled&state=cancelled",
	"session=cancelled",
	nil
)
assert(#requests == before_cancelled_callback)

values.service = "unbound"
local disconnected_requests = #requests
displayed = {}
action(node)
assert(#requests == disconnected_requests)
assert(toast.title == "Translate Error")

package.path = previous_path
values.display = "toast"
values.service = "google"
message_content = "hello world"
displayed = {}
local before = #requests
action(node)
requests[before + 1].callback({ ok = true, json = { { "salut", "en" } } })
assert(
	copied == "salut"
		and toast.title == "Translated"
		and toast.message == "salut"
		and displayed["2"] == nil
)

print("translate ok")
