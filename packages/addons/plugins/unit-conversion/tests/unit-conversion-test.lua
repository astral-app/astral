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

local units = require("lib.units")
local conversions = require("lib.conversions")

local fn replaced(text, wanted)
	local out = {}
	for _, replacement in ipairs(conversions.find(text, wanted)) do
		out[#out + 1] = $"{replacement.original}>{replacement.text}"
	end
	return table.concat(out, "|")
end

local metric = { system = "metric", language = "en-GB" }
local us = { system = "us", language = "en-US" }
local euro = { currency = "EUR", rates = rates, language = "en-US" }

same(replaced("$11 or £8.50", euro), "$11>≈€10.00|£8.50>≈€10.00")
same(replaced("$11", { currency = "EUR", rates = rates, language = "de-DE" }), "$11>≈10,00" .. NBSP .. "€")
same(replaced("€5 and 3 XYZ", euro), "")
same(replaced("see https://x.test/$11", euro), "")

same(replaced("add 2 tbsp sugar and 1/2 cup milk", metric), "2 tbsp>29.6" .. NBSP .. "ml|1/2 cup>118" .. NBSP .. "ml")
same(replaced("1½ cups flour", metric), "1½ cups>355" .. NBSP .. "ml")
same(replaced("it weighs 5 lbs, about 12oz more", metric), "5 lbs>2.27" .. NBSP .. "kg|12oz>340" .. NBSP .. "g")
same(replaced("72°F outside, 6 feet tall", metric), "72°F>22.2°C|6 feet>1.83" .. NBSP .. "m")
same(replaced("doing 60 mph for 3 miles", metric), "60 mph>96.6" .. NBSP .. "km/h|3 miles>4.83" .. NBSP .. "km")
same(replaced("500 g pasta, 1.5L water, 180 cm", us), "500 g>1.1" .. NBSP .. "lb|1.5L>0.4" .. NBSP .. "gal|180 cm>5" .. NBSP .. "ft 11" .. NBSP .. "in")
same(replaced("-5 °C and 10 ml", us), "-5 °C>23°F|10 ml>2.03" .. NBSP .. "tsp")
same(replaced("1,5 kg", { system = "us", language = "de-DE" }), "1,5 kg>3,31" .. NBSP .. "lb")
same(replaced("5G phones, 4kg2, v2 lbsx, 3 in a row, 2m users, 1st", metric), "")
same(replaced("5 kg", metric), "")
same(replaced("$20 for 2 lb", { system = "metric", currency = "EUR", rates = rates, language = "en-GB" }), "$20>≈€18.18|2 lb>907" .. NBSP .. "g")

same(replaced("it is 5 ft tall, ran 3 miles, a 12in board", metric), "5 ft>1.52" .. NBSP .. "m|3 miles>4.83" .. NBSP .. "km|12in>30.5" .. NBSP .. "cm")
same(replaced("I'm 5'11\" or 5 ft 11 in", metric), "5'11\">1.8" .. NBSP .. "m|5 ft 11 in>1.8" .. NBSP .. "m")
same(replaced("150 kilos, 20℃", us), "150 kilos>331" .. NBSP .. "lb|20℃>68°F")
same(replaced("3 yds", metric), "3 yds>2.74" .. NBSP .. "m")
same(replaced("5 m long, 2 l bottle, 5 minutes, 3 into, 2 left, 4 gifts, 9 min", us), "5 m>16.4" .. NBSP .. "ft")
same(replaced("<@5> <:ft:12345>", metric), "")

same(replaced("a 10-20 km run, 5–10 miles", us), "10-20 km>6.2–12.4" .. NBSP .. "mi")
same(replaced("a 10-20 km run, 5–10 miles", metric), "5–10 miles>8–16.1" .. NBSP .. "km")
same(replaced("15-20°C, -10 to -5 °C or -10–5°C", us), "15-20°C>59–68°F|-10 to -5 °C>14–23°F|-10–5°C>14–41°F")
same(replaced("170-180 cm", us), "170-180 cm>5" .. NBSP .. "ft 7" .. NBSP .. "in – 5" .. NBSP .. "ft 11" .. NBSP .. "in")
same(replaced("1/2-3/4 cup, 1½–2 cups", metric), "1/2-3/4 cup>118–177" .. NBSP .. "ml|1½–2 cups>355–473" .. NBSP .. "ml")
same(replaced("10km-20km and 5 km - 10 km", us), "10km>6.21" .. NBSP .. "mi|20km>12.4" .. NBSP .. "mi|5 km>3.11" .. NBSP .. "mi|10 km>6.21" .. NBSP .. "mi")
same(replaced("won 10-20, on 2026-10-20, call 555-12 g, room 20-10 km", us), "")
same(replaced("気温は30°Cです。距離は10〜20kmで、5kmも", us), "30°C>86°F|10〜20km>6.2–12.4" .. NBSP .. "mi|5km>3.11" .. NBSP .. "mi")
same(replaced("전체 5km로, 约20公斤 (20kg)，«7 km»", us), "5km>3.11" .. NBSP .. "mi|20kg>44.1" .. NBSP .. "lb|7 km>4.35" .. NBSP .. "mi")
same(replaced("5 m² of floor, é5 km, 5 kmé, 10⁵ km", us), "")

same(units.system_for({ "en-US" }), "us")
same(units.system_for({ "en-GB" }), "metric")
same(units.system_for({ "en" }), "metric")


same(money.target("auto", { "de-AT", "en-US" }), "EUR")
same(money.target("auto", { "en", "ja-JP" }), "JPY")
same(money.target("auto", { "en" }), "USD")
same(money.target("GBP", { "de-AT" }), "GBP")

print("unit-conversion tests passed")
