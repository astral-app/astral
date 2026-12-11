local prices = require("lib.prices")
local money = require("lib.money")
local t = astral.i18n.t
local settings = astral.settings.values

local RATES_URL = "https://api.frankfurter.dev/v2/rates?base=EUR&quotes=" .. table.concat(prices.CURRENCIES, ",")
local RATES_KEY = "rates"
local MAX_AGE_MS = 12 * 60 * 60 * 1000

local options = { astral.settings.option("auto", t("AUTO"), t("AUTO_SUBTITLE")) }
for _, code in ipairs(prices.CURRENCIES) do
	options[#options + 1] = astral.settings.option(code, t("CURRENCY_" .. code))
end
local conversions = astral.settings.section(t("CONVERSIONS"))
conversions:choice("currency", t("CONVERT_TO"), options, "auto", { subtitle = t("CONVERT_TO_SUBTITLE") })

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
	return type(span.text) == "string" and not span.link and not span.font
end

astral.ui.text_transform(fn(spans)
	local rates = saved_rates()
	if rates == nil then
		return nil
	end
	local languages = astral.i18n.languages or { astral.i18n.locale }
	local target = money.target(settings.currency or "auto", languages)
	local language = languages[1] or astral.i18n.locale
	local out, changed = {}, false
	for index, span in ipairs(spans) do
		local converted = convertible(span) and money.convert_text(span.text, target, rates, language) or span.text
		if converted != span.text then
			local copy = {}
			for key, value in pairs(span) do
				copy[key] = value
			end
			copy.text = converted
			out[index], changed = copy, true
		else
			out[index] = span
		end
	end
	return changed and out or nil
end)

astral.settings.on_change("currency", astral.ui.refresh)
astral.events.on(astral.Event.AppForeground, refresh_rates)
refresh_rates()
