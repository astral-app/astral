local keep = require("lib.keep")
local languages = require("lib.languages")
local pieces = require("lib.pieces")
local t = astral.i18n.t
local language_codes = {}
local language_options = {}
local source_options = { astral.settings.option("auto", t("AUTO_DETECT")) }
local api_base_url = "https://translate.unbound.rip"
local callback_url = $"{api_base_url}/auth/callback"
local authorization_url = $"{api_base_url}/auth/login"

for _, language in ipairs(languages) do
	local code, name, native_name = language[1], language[2], language[3]
	language_codes[code] = true
	local title = native_name != name and $"{name} ({native_name})" or name
	language_options[#language_options + 1] = astral.settings.option(code, title)
	source_options[#source_options + 1] = astral.settings.option(code, title)
end

local fn phone_language()
	for _, tag in ipairs(astral.i18n.languages or {}) do
		local code = tag:match("^%a+")
		if code and language_codes[code:lower()] then
			return code:lower()
		end
	end
	return "en"
end

local settings = astral.settings.section(t("TRANSLATE_API"))
settings:choice("service", t("SERVICE"), {
	astral.settings.option("auto", t("SERVICE_AUTO"), t("SERVICE_AUTO_SUBTITLE")),
	astral.settings.option("unbound", t("SERVICE_UNBOUND"), t("SERVICE_UNBOUND_SUBTITLE")),
	astral.settings.option("google", t("SERVICE_GOOGLE"), t("SERVICE_NO_ACCOUNT")),
	astral.settings.option("mymemory", t("SERVICE_MYMEMORY"), t("SERVICE_NO_ACCOUNT")),
}, "auto")
settings:choice("account_action", t("CONNECT_ACCOUNT"), {
	astral.settings.option("connect", t("RECONNECT_ACCOUNT"), t("CONNECT_ACCOUNT_SUBTITLE")),
	astral.settings.option("disconnect", t("DISCONNECT_ACCOUNT")),
}, "connect")
local language_section = astral.settings.section(t("LANGUAGES"))
language_section:choice("source", t("SOURCE_LANGUAGE"), source_options, "auto", {
	searchable = true,
})
language_section:choice("target", t("TARGET_LANGUAGE"), language_options, phone_language(), {
	searchable = true,
})
local display_section = astral.settings.section(t("DISPLAY"))
display_section:choice("display", t("DISPLAY"), {
	astral.settings.option("toast", t("SHOW_IN_TOAST"), t("SHOW_IN_TOAST_SUBTITLE")),
	astral.settings.option("inline", t("SHOW_INLINE"), t("SHOW_INLINE_SUBTITLE")),
}, "toast")
display_section:switch("showLanguages", t("SHOW_LANGUAGES"), true, t("SHOW_LANGUAGES_SUBTITLE"))
display_section:switch("languageFlags", t("LANGUAGE_FLAGS"), false, t("LANGUAGE_FLAGS_SUBTITLE"))

local MOST_FIXED_CHARACTERS = 2000
local SHARED_LIST_START = "translate-fixed-words:"

local fn fixed_words()
	return table.concat(keep.words(astral.settings.get("fixedWords", "")), ", ")
end

local words_section = astral.settings.section(t("FIXED_WORDS"))
words_section:text("fixedWords", t("FIXED_WORDS"), "", {
	subtitle = t("FIXED_WORDS_SUBTITLE"),
	max_length = MOST_FIXED_CHARACTERS,
})
words_section:button("shareFixedWords", t("COPY_FIXED_WORDS"), fn()
	pcall(astral.ui.copy, $"{SHARED_LIST_START} {fixed_words()}")
	pcall(astral.ui.toast, t("TRANSLATE"), t("FIXED_WORDS_COPIED"))
end, t("COPY_FIXED_WORDS_SUBTITLE"))

local LANGUAGE_COUNTRIES = {
	ar = "SA",
	az = "AZ",
	bg = "BG",
	cs = "CZ",
	da = "DK",
	de = "DE",
	el = "GR",
	en = "GB",
	es = "ES",
	et = "EE",
	fa = "IR",
	fi = "FI",
	fr = "FR",
	he = "IL",
	hi = "IN",
	hu = "HU",
	id = "ID",
	it = "IT",
	ja = "JP",
	ko = "KR",
	lt = "LT",
	lv = "LV",
	nl = "NL",
	pl = "PL",
	pt = "PT",
	ro = "RO",
	ru = "RU",
	sk = "SK",
	sl = "SI",
	sv = "SE",
	tr = "TR",
	uk = "UA",
	zh = "CN",
}
local REGIONAL_INDICATOR_A = 0x1F1E6

local fn language_flag(code)
	local language, region = code:match("^(%a+)[-_]?(%a*)$")
	local country = region
		and #region == 2
		and region:upper()
		or LANGUAGE_COUNTRIES[(language or ""):lower()]
	if not country then
		return code
	end
	return utf8.char(
		REGIONAL_INDICATOR_A + country:byte(1) - 65,
		REGIONAL_INDICATOR_A + country:byte(2) - 65
	)
end

local fn language_label(code)
	if astral.settings.get("languageFlags", false) then
		return language_flag(code)
	end
	return code
end

local fn secret(key)
	return astral.secrets.get(key) or ""
end

local fn save_session(payload)
	if
		type(payload) != "table"
		or type(payload.accessToken) != "string"
		or payload.accessToken == ""
		or type(payload.refreshToken) != "string"
		or payload.refreshToken == ""
		or type(payload.expiresIn) != "number"
		or payload.expiresIn != payload.expiresIn
		or payload.expiresIn <= 0
		or payload.expiresIn > 31536000
	then
		return false
	end
	astral.secrets.set("access_token", payload.accessToken)
	astral.secrets.set("refresh_token", payload.refreshToken)
	astral.storage.set("expires_in", payload.expiresIn)
	astral.storage.set("expires_at_ms", astral.time.now_ms() + math.floor(payload.expiresIn * 1000))
	return true
end

local fn clear_session()
	astral.secrets.delete("access_token")
	astral.secrets.delete("refresh_token")
	astral.storage.set("expires_in", 0)
	astral.storage.set("expires_at_ms", 0)
end

local MAX_INLINE_BYTES = 8000
local MAX_MESSAGE_BYTES = 16000

local fn show_toast(title, message)
	pcall(astral.ui.toast, title, message)
end

local fn show_error(message)
	show_toast(t("TRANSLATE_ERROR"), message)
end

local fn json_string(value)
	local parts = { '"' }
	for index = 1, #value do
		local byte = value:byte(index)
		if byte == 34 then
			parts[#parts + 1] = '\\"'
		elseif byte == 92 then
			parts[#parts + 1] = "\\\\"
		elseif byte == 8 then
			parts[#parts + 1] = "\\b"
		elseif byte == 9 then
			parts[#parts + 1] = "\\t"
		elseif byte == 10 then
			parts[#parts + 1] = "\\n"
		elseif byte == 12 then
			parts[#parts + 1] = "\\f"
		elseif byte == 13 then
			parts[#parts + 1] = "\\r"
		elseif byte < 32 then
			parts[#parts + 1] = string.format("\\u%04x", byte)
		else
			parts[#parts + 1] = value:sub(index, index)
		end
	end
	parts[#parts + 1] = '"'
	return table.concat(parts)
end

local fn json_object(fields)
	local parts = {}
	for key, value in fields do
		parts[#parts + 1] = $"{json_string(key)}:{json_string(value)}"
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

local fn request(options, callback)
	local ok, request_id = pcall(astral.net.request, options, callback)
	if ok then
		return request_id
	end
	callback({ ok = false, error = "network request could not start" })
	return nil
end

local fn request_json(url, method, body, headers, callback)
	headers = headers or {}
	headers.Accept = "application/json"
	if body then
		headers["Content-Type"] = "application/json"
	end
	request(
		{ url = url, method = method, headers = headers, body = body, timeout_ms = 15000 },
		callback
	)
end

local fn response_error(response, fallback)
	if
		response
		and type(response.json) == "table"
		and type(response.json.error) == "string"
		and response.json.error != ""
	then
		return response.json.error
	end
	if response and tonumber(response.status) then
		return t("WITH_STATUS", { reason = fallback, status = tostring(response.status) })
	end
	return fallback
end

local auth_generation = 0
local active_auth_request

local fn invalidate_auth()
	auth_generation += 1
	local pending_request = active_auth_request
	active_auth_request = nil
	if pending_request then
		pcall(astral.ui.cancel_web_auth, pending_request)
	end
	return auth_generation
end

local fn complete_login(response, generation)
	if generation != auth_generation then
		return
	end
	if not response or not response.ok or type(response.json) != "table" then
		show_error(response_error(response, t("LOGIN_FAILED")))
		return
	end
	if not save_session(response.json) then
		show_error(t("LOGIN_INVALID_PAYLOAD"))
		return
	end
	show_toast(t("TRANSLATE"), t("LOGIN_COMPLETED"))
end

local fn connect_account()
	local generation = invalidate_auth()
	local callback_completed = false
	local ok, request_id = pcall(
		astral.ui.web_auth,
		authorization_url,
		callback_url,
		fn(url, cookies, error)
			callback_completed = true
			if generation != auth_generation then
				return
			end
			active_auth_request = nil
			if error then
				if error != "cancelled" then
					show_error(t("LOGIN_UNFINISHED"))
				end
				return
			end
			if type(url) != "string" or url == "" then
				show_error(t("LOGIN_UNFINISHED"))
				return
			end
			if url:find("[?&]error=access_denied") then
				return
			end
			local headers = { Accept = "application/json" }
			if type(cookies) == "string" and cookies != "" then
				headers.Cookie = cookies
			end
			request_json(url, "GET", nil, headers, fn(response)
				complete_login(response, generation)
			end)
		end
	)
	if not ok or type(request_id) != "number" then
		show_error(t("LOGIN_NOT_OPENED"))
		return
	end
	if not callback_completed and generation == auth_generation then
		active_auth_request = request_id
	end
end

astral.settings.on_change("account_action", fn(action)
	if action == "connect" then
		connect_account()
	elseif action == "disconnect" then
		invalidate_auth()
		clear_session()
		show_toast(t("TRANSLATE"), t("ACCOUNT_DISCONNECTED"))
	end
end)

local url_encode = url.encode

local fn anonymous_url(service, content, source, target)
	local query = url_encode(content)
	if service == "google" then
		return "https://clients5.google.com/translate_a/t?client=dict-chrome-ex&sl="
			.. url_encode(source)
			.. "&tl="
			.. url_encode(target)
			.. "&q="
			.. query
	end
	local from = source == "auto" and "autodetect" or source
	return "https://api.mymemory.translated.net/get?langpair=" .. url_encode($"{from}|{target}")
		.. "&q=" .. query
end

local fn read_google(payload)
	if type(payload) != "table" then
		return nil
	end
	local first = payload[1]
	if type(first) == "string" and first != "" then
		return { text = first }
	end
	if type(first) != "table" then
		return nil
	end
	if type(first[1]) == "string" and first[1] != "" then
		return { text = first[1], detected = first[2] }
	end
	local parts = {}
	for _, sentence in ipairs(first) do
		if type(sentence) == "table" and type(sentence[1]) == "string" then
			parts[#parts + 1] = sentence[1]
		end
	end
	return #parts > 0 and { text = table.concat(parts), detected = payload[3] } or nil
end

local fn read_my_memory(payload)
	if type(payload) != "table" or tonumber(payload.responseStatus) != 200 then
		return nil
	end
	local data = payload.responseData
	if type(data) != "table"
		or type(data.translatedText) != "string"
		or data.translatedText == ""
	then
		return nil
	end
	return { text = data.translatedText, detected = data.detectedLanguage }
end

local fn read_unbound(payload)
	if type(payload) != "table" then
		return nil
	end
	local first = type(payload.translations) == "table" and payload.translations[1] or nil
	local text = payload.translatedText
		or (type(first) == "table" and (first.translatedText or first.text))
	if type(text) != "string" or text == "" then
		return nil
	end
	local detected = payload.detectedLanguage
	if type(detected) == "table" then
		detected = detected.language
	end
	if type(detected) != "string" and type(first) == "table" then
		detected = first.detectedSourceLanguage
	end
	return { text = text, detected = detected }
end

local fn save_translation(translation, destination)
	if type(translation.text) != "string" or translation.text == "" then
		show_error(t("TRANSLATE_INVALID_PAYLOAD"))
		return
	end
	local translated_text = keep.restore(translation.text, destination.kept)
	local text = $"{destination.content}\n{translated_text}"
	if astral.settings.get("display", "toast") != "inline" or #text > MAX_INLINE_BYTES then
		pcall(astral.ui.copy, translated_text)
		show_toast(t("TRANSLATED"), translated_text)
		return
	end
	local from = type(translation.detected) == "string"
		and translation.detected
		or destination.source
	local note = astral.settings.get("showLanguages", true)
		and ($"{language_label(from)} -> {language_label(destination.target)}")
		or nil
	local ok = pcall(
		astral.messages.set_text,
		destination.channel_id,
		destination.message_id,
		text,
		{ note = note }
	)
	if not ok then
		show_error(t("NOT_SHOWN_INLINE"))
	end
end

local PIECE_BYTES = { google = 1200, mymemory = 400 }
local MOST_PIECES = 12
local MOST_REPAIRED_PARTS = 25

local fn read_anonymous(service, response)
	if not response?.ok or type(response.json) != "table" then
		return nil
	end
	return service == "google" and read_google(response.json) or read_my_memory(response.json)
end

local fn translate_parts(parts, translate, callback)
	local translated_parts, detected = {}, nil
	local fn next_part()
		local part = parts[#translated_parts + 1]
		if not part then
			callback({ text = table.concat(translated_parts), detected = detected })
			return
		end
		translate(part, fn(translation)
			if not translation then
				callback(nil)
				return
			end
			detected ??= translation.detected
			translated_parts[#translated_parts + 1] = translation.text
			next_part()
		end)
	end
	next_part()
end

local fn translate_whole(text, send, callback)
	if not keep.has_words(text) then
		callback({ text = text })
		return
	end
	local part = pieces.with_gap(text)
	send(part.text, fn(translation)
		local around_lost = translation and keep.around_lost(part.text, translation.text)
		if around_lost and #around_lost > MOST_REPAIRED_PARTS then
			callback(nil)
			return
		end
		if around_lost then
			translate_parts(
				around_lost,
					|lost_part, done| -> translate_whole(lost_part, send, done),
				fn(repaired)
					if repaired then
						repaired.text = part.before .. repaired.text .. part.after
						repaired.detected = translation.detected
					end
					callback(repaired)
				end
			)
			return
		end
		if translation then
			translation.text = part.before .. translation.text .. part.after
		end
		callback(translation)
	end)
end

local fn ask_anonymous(service, text, source, target, callback)
	request({ url = anonymous_url(service, text, source, target), timeout_ms = 15000 }, fn(response)
		callback(read_anonymous(service, response))
	end)
end

local fn translate_anonymous(service_list, index, content, source, target, destination)
	local service = service_list[index]
	if not service then
		show_error(t("NO_SERVICE_ANSWERED"))
		return
	end
	local fn use_next_service()
		translate_anonymous(service_list, index + 1, content, source, target, destination)
	end
	local parts = pieces.split(content, PIECE_BYTES[service])
	if #parts > MOST_PIECES then
		use_next_service()
		return
	end
	local fn send(text, callback)
		ask_anonymous(service, text, source, target, callback)
	end
	translate_parts(parts, |part, done| -> translate_whole(part, send, done), fn(translation)
		if translation then
			save_translation(translation, destination)
		else
			use_next_service()
		end
	end)
end

local refresh_callbacks
local refresh_in_flight_token

local fn complete_refresh(access_token, failure)
	local callbacks = refresh_callbacks
	refresh_callbacks = nil
	refresh_in_flight_token = nil
	for _, callback in ipairs(callbacks or {}) do
		callback(access_token, failure)
	end
end

local fn refresh_session(callback)
	local refresh_token = secret("refresh_token")
	if refresh_token == "" then
		callback(nil, t("NO_REFRESH_TOKEN"))
		return
	end
	if refresh_callbacks then
		refresh_callbacks[#refresh_callbacks + 1] = callback
		return
	end
	refresh_callbacks = { callback }
	refresh_in_flight_token = refresh_token
	request_json(
		$"{api_base_url}/auth/refresh",
		"POST",
		json_object({ refreshToken = refresh_token }),
		nil,
		fn(response)
			if refresh_in_flight_token != refresh_token then
				return
			end
			if secret("refresh_token") != refresh_token then
				local current_access_token = secret("access_token")
				complete_refresh(
					current_access_token != "" and current_access_token or nil,
					current_access_token == "" and t("ACCOUNT_CHANGED") or nil
				)
				return
			end
			if response?.ok and type(response.json) == "table" and save_session(response.json) then
				complete_refresh(secret("access_token"))
				return
			end
			if response and tonumber(response.status) == 401 then
				clear_session()
			end
			complete_refresh(nil, response_error(response, t("LOGIN_EXPIRED")))
		end
	)
end

local fn send_unbound(content, source, target, access_token, retried, callback)
	request_json(
		$"{api_base_url}/translate",
		"POST",
		json_object({ q = content, source = source, target = target }),
		{ Authorization = $"Bearer {access_token}" },
		fn(response)
			if response and tonumber(response.status) == 401 and not retried then
				refresh_session(fn(retry_token, refresh_failure)
					if not retry_token then
						show_error(refresh_failure or t("LOGIN_EXPIRED"))
						return
					end
					send_unbound(content, source, target, retry_token, true, callback)
				end)
				return
			end
			if not response or not response.ok or type(response.json) != "table" then
				show_error(response_error(response, t("REQUEST_FAILED")))
				return
			end
			local translation = read_unbound(response.json)
			if not translation then
				show_error(t("TRANSLATE_INVALID_PAYLOAD"))
				return
			end
			if source == "auto" and type(translation.detected) == "string" then
				translation.source = translation.detected
			end
			callback(translation)
		end
	)
end

local fn ask_unbound(content, source, target, callback)
	local access_token = secret("access_token")
	local expires_at = astral.storage.get("expires_at_ms", 0)
	if access_token != ""
		and type(expires_at) == "number"
		and expires_at - 15000 > astral.time.now_ms()
	then
		send_unbound(content, source, target, access_token, false, callback)
		return
	end
	refresh_session(fn(refreshed_access_token, failure)
		if not refreshed_access_token then
			show_error(failure or t("LOGIN_EXPIRED"))
			return
		end
		send_unbound(content, source, target, refreshed_access_token, false, callback)
	end)
end

local fn translate_unbound(content, source, target, destination)
	local fn send(text, callback)
		ask_unbound(text, source, target, callback)
	end
	translate_whole(content, send, fn(translation)
		if translation then
			save_translation(translation, destination)
		else
			show_error(t("REQUEST_FAILED"))
		end
	end)
end

local fn show_original(node)
	astral.messages.set_text(node.channel_id, node.message_id, nil)
end

local fn translatable(node)
	if astral.messages.get_text(node.message_id) then
		return false
	end
	local message = node:message()
	return message != nil and type(message.content) == "string" and message.content != ""
end

local fn translated(node)
	return astral.messages.get_text(node.message_id) != nil
end

local fn translate_message(node)
	local message = node:message()
	local content = message?.content
	if type(content) != "string" or content == "" then
		show_toast(t("TRANSLATE"), t("NO_TEXT"))
		return
	end
	local service = astral.settings.get("service", "auto")
	local has_account = secret("refresh_token") != ""
	local use_unbound = service == "unbound" or service == "auto" and has_account
	if #content > MAX_MESSAGE_BYTES then
		show_toast(t("TRANSLATE"), t("TOO_LONG"))
		return
	end
	local source = astral.settings.get("source", "auto")
	local target = astral.settings.get("target", phone_language())
	if source != "auto" and not language_codes[source] then
		source = "auto"
	end
	if not language_codes[target] then
		target = phone_language()
	end
	local hidden, kept = keep.hide(content, keep.words(astral.settings.get("fixedWords", "")))
	if not keep.has_words(hidden) then
		show_toast(t("TRANSLATE"), t("NO_TEXT"))
		return
	end
	local destination = {
		kept = kept,
		channel_id = node.channel_id,
		message_id = node.message_id,
		content = content,
		source = source,
		target = target,
	}
	if use_unbound then
		translate_unbound(hidden, source, target, destination)
		return
	end
	if service == "google" then
		translate_anonymous({ "google" }, 1, hidden, source, target, destination)
	elseif service == "mymemory" then
		translate_anonymous({ "mymemory" }, 1, hidden, source, target, destination)
	else
		translate_anonymous({ "google", "mymemory" }, 1, hidden, source, target, destination)
	end
end

local fn shared_words(node)
	local content = node:message()?.content
	if type(content) != "string" then
		return {}
	end
	local _, finish = content:find(SHARED_LIST_START, 1, true)
	local list = finish and content:sub(finish + 1):match("^%s*([^\n`]+)")
	return keep.words(list or "")
end

local fn has_shared_words(node)
	return #shared_words(node) > 0
end

local fn add_shared_words(node)
	local joined = $"{fixed_words()},{table.concat(shared_words(node), ",")}"
	local words = table.concat(keep.words(joined), ", ")
	if astral.text.length(words) > MOST_FIXED_CHARACTERS then
		show_toast(t("TRANSLATE"), t("FIXED_WORDS_FULL"))
		return
	end
	astral.settings.set("fixedWords", words)
	show_toast(t("TRANSLATE"), t("FIXED_WORDS_ADDED"))
end

astral.ui.message_action(t("ADD_FIXED_WORDS"), add_shared_words, {
	icon = "res://ic_mana_bookmark",
	when = has_shared_words,
})
astral.ui.message_action(t("TRANSLATE"), translate_message, {
	icon = "res://ic_mana_chat",
	when = translatable,
})
astral.ui.message_action(t("SHOW_ORIGINAL"), show_original, {
	icon = "res://ic_mana_refresh",
	when = translated,
})
