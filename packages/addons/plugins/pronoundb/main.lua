local t = astral.i18n.t
local Pill, Shape = astral.Pill, astral.Shape

local LOOKUP = "https://pronoundb.org/api/v2/lookup?platform=discord&ids="
local BATCH = 50
local PROFILE_SPACING_MS = 300
local REMEMBERED = 2000
local HTTP_FORBIDDEN, HTTP_NOT_FOUND = 403, 404
local LABELS = {
	any = "PRONOUN_ANY",
	ask = "PRONOUN_ASK",
	avoid = "PRONOUN_AVOID",
	he = "PRONOUN_HE",
	it = "PRONOUN_IT",
	other = "PRONOUN_OTHER",
	she = "PRONOUN_SHE",
	they = "PRONOUN_THEY",
	unspecified = "PRONOUN_UNSPECIFIED",
}
local SENTENCES = { any = true, ask = true, avoid = true, other = true, unspecified = true }

local settings = astral.settings.section(t("PRONOUNS"))
settings:choice("format", t("PRONOUNS"), {
	astral.settings.option("lowercase", t("FORMAT_LOWERCASE")),
	astral.settings.option("capitalized", t("FORMAT_CAPITALIZED")),
}, "lowercase")
settings:choice("priority", t("SOURCE"), {
	astral.settings.option("pronoundb", t("SOURCE_PRONOUNDB"), t("SOURCE_PRONOUNDB_SUBTITLE")),
	astral.settings.option("discord", t("SOURCE_DISCORD"), t("SOURCE_DISCORD_SUBTITLE")),
}, "pronoundb")
settings:choice("style", t("STYLE"), {
	astral.settings.option("text", t("STYLE_TEXT")),
	astral.settings.option("pill", t("STYLE_PILL")),
	astral.settings.option("custom", t("STYLE_CUSTOM")),
}, "text")
settings:color("pillColor", t("PILL_COLOR"), "#5865F2")
settings:switch("showSelf", t("SHOW_FOR_YOURSELF"), true)

local fn capitalize(text)
	return (text:gsub("(%a)(%a*)", |first, rest| -> first:upper() .. rest))
end

local fn format_sets(sets)
	local english = type(sets) == "table" and sets.en
	if type(english) != "table" or #english == 0 then
		return false
	end
	if #english > 1 then
		local parts = {}
		for _, code in ipairs(english) do
			parts[#parts + 1] = capitalize(tostring(code))
		end
		return { text = table.concat(parts, "/") }
	end
	local code = english[1]
	local key = LABELS[code]
	return { text = key and t(key) or tostring(code), sentence = SENTENCES[code] == true }
end

local fn load_pronoundb(ids, done)
	astral.net.request({ url = LOOKUP .. table.concat(ids, ",") }, fn(response)
		local body = response?.ok and response.json
		if type(body) != "table" then
			done(nil, response)
			return
		end
		local found = {}
		for _, id in ipairs(ids) do
			found[id] = format_sets(type(body[id]) == "table" and body[id].sets)
		end
		done(found)
	end)
end

local fn load_profile(ids, done)
	local id = ids[1]
	astral.discord.request({ path = $"/users/{id}/profile" }, fn(response)
		if response?.status == HTTP_FORBIDDEN or response?.status == HTTP_NOT_FOUND then
			done({})
			return
		end
		if not response?.ok then
			done(nil, response)
			return
		end
		local profile = type(response.json) == "table" and response.json.user_profile
		local pronouns = type(profile) == "table" and profile.pronouns
		done({ [id] = type(pronouns) == "string" and pronouns != "" and pronouns or false })
	end)
end

local fn redraw(users)
	for _, id in ipairs(users) do
		astral.ui.refresh({ user = id })
	end
end

local from_pronoundb = astral.cache.lookup({ load = load_pronoundb, ready = redraw, batch = BATCH, capacity = REMEMBERED })
local from_discord =
	astral.cache.lookup({ load = load_profile, ready = redraw, spacing_ms = PROFILE_SPACING_MS, capacity = REMEMBERED })

local fn lookup(id)
	local preferred, fallback = from_pronoundb:get(id), from_discord:get(id)
	if astral.settings.get("priority", "pronoundb") == "discord" then
		preferred, fallback = fallback, preferred
	end
	return preferred or fallback or nil
end

local fn is_self(id)
	return astral.discord.me() == id
end

astral.ui.decorate(astral.Target.MessageAuthor, fn(node)
	local id = node.user_id
	if not id or (not astral.settings.get("showSelf", true) and is_self(id)) then
		return nil
	end
	local found = lookup(id)
	if not found then
		return nil
	end
	local capitalized = astral.settings.get("format", "lowercase") == "capitalized"
	local pronouns
	if type(found) == "table" then
		pronouns = (capitalized or found.sentence) and found.text or found.text:lower()
	else
		pronouns = capitalized and capitalize(found) or found
	end
	local style = astral.settings.get("style", "text")
	if style == "text" then
		return Pill($"• {pronouns}"):shaped(Shape.Text)
	end
	if style == "custom" then
		return Pill(pronouns):color(tostring(astral.settings.get("pillColor", "#5865F2")))
	end
	return Pill(pronouns)
end)
