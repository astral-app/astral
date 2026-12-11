local prices = require("lib.prices")

local M = {}

local EURO_REGIONS = {
	"AT", "BE", "CY", "DE", "EE", "ES", "FI", "FR", "GR", "HR", "IE", "IT", "LT", "LU", "LV", "MT", "NL",
	"PT", "SI", "SK",
}

local REGION_CURRENCIES = {
	AU = "AUD", BR = "BRL", CA = "CAD", CH = "CHF", LI = "CHF", CN = "CNY", CZ = "CZK", DK = "DKK",
	GB = "GBP", HK = "HKD", HU = "HUF", ID = "IDR", IL = "ILS", IN = "INR", IS = "ISK", JP = "JPY",
	KR = "KRW", MX = "MXN", MY = "MYR", NO = "NOK", NZ = "NZD", PH = "PHP", PL = "PLN", RO = "RON",
	SA = "SAR", SE = "SEK", SG = "SGD", TH = "THB", TR = "TRY", US = "USD", ZA = "ZAR",
}
for _, region in ipairs(EURO_REGIONS) do
	REGION_CURRENCIES[region] = "EUR"
end

local SYMBOLS = {
	AUD = "A$", BRL = "R$", CAD = "CA$", CNY = "CN¥", EUR = "€", GBP = "£", HKD = "HK$", ILS = "₪",
	INR = "₹", JPY = "¥", KRW = "₩", MXN = "MX$", NZD = "NZ$", PHP = "₱", TRY = "₺", USD = "$",
}

local NBSP = "\u{A0}"

local NO_DECIMALS = { HUF = true, IDR = true, ISK = true, JPY = true, KRW = true }

local COMMA_DECIMAL = {
	bg = ".", cs = " ", da = ".", de = ".", el = ".", es = ".", fi = " ", fr = " ", hr = ".", hu = " ",
	id = ".", it = ".", lt = " ", nb = " ", nl = ".", no = " ", pl = " ", pt = ".", ro = ".", ru = " ",
	sv = " ", tr = ".", uk = " ",
}

local SUPPORTED = {}
for _, code in ipairs(prices.CURRENCIES) do
	SUPPORTED[code] = true
end

function M.region(tag)
	for part in tostring(tag or ""):gmatch("[^%-_]+") do
		if #part == 2 and part:match("^%u%u$") then
			return part
		end
	end
	return nil
end

function M.currency_for(languages)
	for _, tag in ipairs(languages or {}) do
		local currency = REGION_CURRENCIES[M.region(tag) or ""]
		if currency then
			return currency
		end
	end
	return "USD"
end

function M.target(setting, languages)
	if setting != "auto" and SUPPORTED[setting] then
		return setting
	end
	return M.currency_for(languages)
end

local fn rate_of(rates, currency)
	return currency == rates.base and 1 or rates.rates[currency]
end

function M.convert(amount, from, to, rates)
	local from_rate = rate_of(rates, from)
	local to_rate = rate_of(rates, to)
	if not from_rate or not to_rate then
		return nil
	end
	return amount / from_rate * to_rate
end

local fn grouped(digits, separator)
	local out = digits:reverse():gsub("(%d%d%d)", "%1" .. separator):reverse()
	return out:sub(1, 1) == separator and out:sub(2) or out
end

function M.format(amount, currency, language)
	local decimals = NO_DECIMALS[currency] and 0 or 2
	local text = string.format("%." .. decimals .. "f", amount)
	local whole, fraction = text:match("^(%d+)%.?(%d*)$")
	local group = COMMA_DECIMAL[tostring(language or ""):match("^%a+") or ""]
	local symbol = SYMBOLS[currency]
	if group then
		local number = grouped(whole, group) .. (fraction != "" and "," .. fraction or "")
		return number .. NBSP .. (symbol or currency)
	end
	local number = grouped(whole, ",") .. (fraction != "" and "." .. fraction or "")
	return symbol and symbol .. number or currency .. NBSP .. number
end

local fn convert_part(part, target, rates, language)
	local out, last = {}, 1
	for _, price in ipairs(prices.find(part)) do
		local converted = price.currency != target and M.convert(price.amount, price.currency, target, rates)
		if converted then
			out[#out + 1] = part:sub(last, price.finish)
			out[#out + 1] = " (≈ " .. M.format(converted, target, language) .. ")"
			last = price.finish + 1
		end
	end
	out[#out + 1] = part:sub(last)
	return table.concat(out)
end

function M.convert_text(text, target, rates, language)
	local out, last = {}, 1
	while true do
		local start, finish = text:find("https?://%S+", last)
		if start == nil then
			break
		end
		out[#out + 1] = convert_part(text:sub(last, start - 1), target, rates, language)
		out[#out + 1] = text:sub(start, finish)
		last = finish + 1
	end
	out[#out + 1] = convert_part(text:sub(last), target, rates, language)
	return table.concat(out)
end

return M
