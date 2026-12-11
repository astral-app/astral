local prices = require("lib.prices")
local money = require("lib.money")
local units = require("lib.units")

local M = {}

local fn url_ranges(text)
	local ranges, search = {}, 1
	while true do
		local start, finish = text:find("https?://%S+", search)
		if not start then
			return ranges
		end
		ranges[#ranges + 1] = { start, finish }
		search = finish + 1
	end
end

local fn inside_url(ranges, start, finish)
	for _, range in ipairs(ranges) do
		if start <= range[2] and finish >= range[1] then
			return true
		end
	end
	return false
end

local fn price_replacements(text, wanted, out)
	if not wanted.rates then
		return
	end
	for _, price in ipairs(prices.find(text)) do
		local converted = price.currency != wanted.currency
			and money.convert(price.amount, price.currency, wanted.currency, wanted.rates)
		if converted then
			out[#out + 1] = {
				start = price.start,
				finish = price.finish,
				text = "≈" .. money.format(converted, wanted.currency, wanted.language),
			}
		end
	end
end

local fn unit_replacements(text, wanted, out)
	if not wanted.system then
		return
	end
	local comma = money.decimal_comma(wanted.language)
	for _, measure in ipairs(units.find(text)) do
		local converted = units.convert(measure, wanted.system, comma)
		if converted then
			out[#out + 1] = { start = measure.start, finish = measure.finish, text = converted }
		end
	end
end

function M.find(text, wanted)
	local found = {}
	price_replacements(text, wanted, found)
	unit_replacements(text, wanted, found)
	table.sort(found, fn(left, right) return left.start < right.start end)
	local urls, kept, reached = url_ranges(text), {}, 0
	for _, replacement in ipairs(found) do
		if replacement.start > reached and not inside_url(urls, replacement.start, replacement.finish) then
			replacement.original = text:sub(replacement.start, replacement.finish)
			kept[#kept + 1] = replacement
			reached = replacement.finish
		end
	end
	return kept
end

return M
