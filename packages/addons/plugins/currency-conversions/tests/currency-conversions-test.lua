package.path = arg[1]:gsub("main%.lua$", "?.lua") .. ";" .. package.path
local prices = require("lib.prices")
local money = require("lib.money")

local NBSP = "\u{A0}"
local rates = { base = "EUR", rates = { EUR = 1, USD = 1.1, GBP = 0.85, JPY = 176, SAR = 4.125 } }

local fn found(text)
	local out = {}
	for _, price in ipairs(prices.find(text)) do
		out[#out + 1] = $"{price.amount} {price.currency} {text:sub(price.start, price.finish)}"
	end
	return table.concat(out, "|")
end

local fn same(actual, expected)
	assert(actual == expected, $"expected {expected}, got {actual}")
end

same(found("it was $25 and £3.50"), "25 USD $25|3.5 GBP £3.50")
same(found("costs 12,99 € here"), "12.99 EUR 12,99 €")
same(found("¥1500"), "1500 JPY ¥1500")
same(found("pay 40 usd or CHF 35"), "40 USD 40 usd|35 CHF CHF 35")
same(found("A$20, C$15 and R$100"), "20 AUD A$20|15 CAD C$15|100 BRL R$100")
same(found("SAR 100 and 50 sar"), "100 SAR SAR 100|50 SAR 50 sar")
same(found("$1,299.99"), "1299.99 USD $1,299.99")
same(found("€1.299,99"), "1299.99 EUR €1.299,99")
same(found("$2.5k"), "2500.0 USD $2.5k")
same(found("USB 3 and 5 eur0s and the $ sign and US$"), "")

same(prices.parse_amount("1,299.99"), 1299.99)
same(prices.parse_amount("12,50"), 12.5)
same(prices.parse_amount("1,000"), 1000)
same(prices.parse_amount("1.000.000"), 1000000)

same(money.convert_text("$11 or £8.50", "EUR", rates, "en-US"), "$11 (≈ €10.00) or £8.50 (≈ €10.00)")
same(money.convert_text("$11", "SAR", rates, "en-US"), "$11 (≈ SAR" .. NBSP .. "41.25)")
same(money.convert_text("SAR 41.25", "EUR", rates, "en-US"), "SAR 41.25 (≈ €10.00)")
same(money.convert_text("€5 and 3 XYZ", "EUR", rates, "en-US"), "€5 and 3 XYZ")
same(money.convert_text("$10", "JPY", rates, "en-US"), "$10 (≈ ¥1,600)")
same(money.convert_text("$11", "EUR", rates, "de-DE"), "$11 (≈ 10,00" .. NBSP .. "€)")
same(money.convert_text("see https://x.test/$11", "EUR", rates, "en-US"), "see https://x.test/$11")

same(money.target("auto", { "de-AT", "en-US" }), "EUR")
same(money.target("auto", { "en", "ja-JP" }), "JPY")
same(money.target("auto", { "en" }), "USD")
same(money.target("GBP", { "de-AT" }), "GBP")

print("currency-conversions tests passed")
