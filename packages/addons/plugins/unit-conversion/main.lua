local prices = require("lib.prices")
local money = require("lib.money")
local units = require("lib.units")
local conversions = require("lib.conversions")
local t = astral.i18n.t
local settings = astral.settings.values

local RATES_URL = "https://api.frankfurter.dev/v2/rates?base=EUR&quotes=" .. table.concat(prices.CURRENCIES, ",")
local RATES_KEY = "rates"
local MAX_AGE_MS = 12 * 60 * 60 * 1000

local options = { astral.settings.option("auto", t("AUTO"), t("AUTO_SUBTITLE")) }
for _, code in ipairs(prices.CURRENCIES) do
	options[#options + 1] = astral.settings.option(code, t("CURRENCY_" .. code))
end
local SHADE = 0x33949BA4

local section = astral.settings.section(t("CONVERSIONS"))
section:choice("units", t("UNITS"), {
	astral.settings.option("auto", t("AUTO"), t("UNITS_AUTO_SUBTITLE")),
	astral.settings.option("metric", t("METRIC"), t("METRIC_SUBTITLE")),
	astral.settings.option("us", t("US_CUSTOMARY"), t("US_CUSTOMARY_SUBTITLE")),
	astral.settings.option("off", t("OFF")),
}, "auto", { subtitle = t("UNITS_SUBTITLE") })
section:choice("currency", t("CONVERT_TO"), options, "auto", { subtitle = t("CONVERT_TO_SUBTITLE") })
section:switch("prices", t("CONVERT_PRICES"), true)

local loading = false

local fn saved_rates()
	local saved = astral.storage.get(RATES_KEY)
	if type(saved) != "table" or type(saved.rates) != "table" or type(saved.fetched_at) != "number" then
		return nil
	end
	return saved
end

local fn complete(rates)
	for _, code in ipairs(prices.CURRENCIES) do
		if code != rates.base and type(rates.rates[code]) != "number" then
			return false
		end
	end
	return true
end

local fn parse_rates(rows)
	if type(rows) != "table" or #rows == 0 then
		return nil
	end
	local rates = {}
	for _, row in ipairs(rows) do
		if type(row) != "table" or row.base != "EUR" or type(row.quote) != "string" then
			return nil
		end
		if type(row.rate) != "number" or row.rate <= 0 or rates[row.quote] then
			return nil
		end
		rates[row.quote] = row.rate
	end
	local parsed = { base = "EUR", rates = rates }
	return rates.EUR == 1 and complete(parsed) and parsed or nil
end

local fn refresh_rates()
	local saved = saved_rates()
	if loading or (saved and complete(saved) and astral.time.now_ms() - saved.fetched_at < MAX_AGE_MS) then
		return
	end
	loading = true
	astral.net.request({ url = RATES_URL, headers = { accept = "application/json" } }, fn(response)
		loading = false
		local fresh = response and response.status == 200 and parse_rates(response.json)
		if not fresh then
			astral.log($"Failed to load exchange rates from {RATES_URL}: HTTP {tostring(response and response.status)}")
			return
		end
		fresh.fetched_at = astral.time.now_ms()
		astral.storage.set(RATES_KEY, fresh)
		astral.ui.refresh()
	end)
end

local fn convertible(span)
	return type(span.text) == "string" and not span.link and not span.font and not span._raw
end

local fn wanted()
	local languages = astral.i18n.languages or { astral.i18n.locale }
	local system = settings.units or "auto"
	return {
		language = languages[1] or astral.i18n.locale,
		system = system == "auto" and units.system_for(languages) or system != "off" and system or nil,
		currency = money.target(settings.currency or "auto", languages),
		rates = settings.prices != false and saved_rates() or nil,
	}
end

local fn plain(span, text)
	return { text = text, color = span.color, weight = span.weight, bold = span.bold }
end

local originals = {}
local remembered = {}
local MAX_REMEMBERED = 200

local fn remember(message_id, found)
	if not message_id or #found == 0 then
		return
	end
	if not originals[message_id] then
		remembered[#remembered + 1] = message_id
		if #remembered > MAX_REMEMBERED then
			originals[table.remove(remembered, 1)] = nil
		end
		originals[message_id] = {}
	end
	for _, replacement in ipairs(found) do
		local list = originals[message_id]
		list[#list + 1] = $"{replacement.text} ← {replacement.original}"
	end
end

local fn split_span(span, preferences, out, message_id)
	local found = convertible(span) and conversions.find(span.text, preferences) or {}
	if #found == 0 then
		out[#out + 1] = span
		return false
	end
	remember(message_id, found)
	local emitted = 1
	for _, replacement in ipairs(found) do
		if replacement.start > emitted then
			out[#out + 1] = plain(span, span.text:sub(emitted, replacement.start - 1))
		end
		local shaded = plain(span, replacement.text)
		shaded.bg, shaded.bg_radius = SHADE, 4
		out[#out + 1] = shaded
		emitted = replacement.finish + 1
	end
	if emitted <= #span.text then
		out[#out + 1] = plain(span, span.text:sub(emitted))
	end
	return true
end

astral.ui.text_transform(fn(spans, context)
	local message_id = context and context.message_id
	if message_id then
		originals[message_id] = nil
	end
	local preferences = wanted()
	if not preferences.system and not preferences.rates then
		return nil
	end
	local out, changed = {}, false
	for _, span in ipairs(spans) do
		changed = split_span(span, preferences, out, message_id) or changed
	end
	return changed and out or nil
end)

astral.ui.message_action(t("SHOW_ORIGINALS"), fn(node)
	local list = originals[node.message_id]
	if list then
		astral.ui.tooltip(table.concat(list, "\n"))
	end
end, {
	icon = "res://ic_mana_eye",
	when = |node| -> originals[node.message_id] != nil,
})

astral.settings.on_change("currency", astral.ui.refresh)
astral.settings.on_change("units", astral.ui.refresh)
astral.settings.on_change("prices", astral.ui.refresh)
astral.events.on(astral.Event.AppForeground, refresh_rates)
refresh_rates()
