local M = {}

M.CURRENCIES = {
	"AUD", "BRL", "CAD", "CHF", "CNY", "CZK", "DKK", "EUR", "GBP", "HKD", "HUF",
	"IDR", "ILS", "INR", "ISK", "JPY", "KRW", "MXN", "MYR", "NOK", "NZD", "PHP",
	"PLN", "RON", "SAR", "SEK", "SGD", "THB", "TRY", "USD", "ZAR",
}

local SUPPORTED = {}
for _, code in ipairs(M.CURRENCIES) do
	SUPPORTED[code] = true
end

local SYMBOLS = {
	["us$"] = "USD",
	["a$"] = "AUD",
	["au$"] = "AUD",
	["c$"] = "CAD",
	["ca$"] = "CAD",
	["nz$"] = "NZD",
	["hk$"] = "HKD",
	["s$"] = "SGD",
	["r$"] = "BRL",
	["$"] = "USD",
	["€"] = "EUR",
	["£"] = "GBP",
	["¥"] = "JPY",
	["₹"] = "INR",
	["₩"] = "KRW",
	["₺"] = "TRY",
	["₱"] = "PHP",
	["₪"] = "ILS",
	["zł"] = "PLN",
	["kč"] = "CZK",
	["ft"] = "HUF",
}

local MULTIPLIERS = { k = 1000, m = 1000000 }

local PREFIX_SYMBOLS = { "us$", "au$", "ca$", "nz$", "hk$", "a$", "c$", "s$", "r$", "$", "€", "£", "¥", "₹", "₩", "₺", "₱", "₪" }
local SUFFIX_SYMBOLS = { "€", "zł", "kč", "ft" }
local BLOCKING_SYMBOLS = { "€", "£", "¥" }

local fn split(text, separator)
	local parts = {}
	for part in (text .. separator):gmatch("(.-)%" .. separator) do
		parts[#parts + 1] = part
	end
	return parts
end

function M.parse_amount(text)
	local last_comma = text:find(",[^,]*$")
	local last_dot = text:find("%.[^.]*$")
	if last_comma and last_dot then
		local decimal = last_comma > last_dot and "," or "."
		local thousands = decimal == "," and "." or ","
		return tonumber((table.concat(split(text, thousands)):gsub("%" .. decimal, ".")))
	end
	local separator = last_comma and "," or last_dot and "." or nil
	if separator == nil then
		return tonumber(text)
	end
	local groups = split(text, separator)
	local thousands = #groups > 2 or #groups[#groups] == 3
	return tonumber(table.concat(groups, thousands and "" or "."))
end

local fn grouped_number(text)
	local head, rest = text:match("^(%d%d?%d?)([.,].+)$")
	if head == nil then
		return false
	end
	local groups = 0
	while true do
		local after = rest:match("^[.,]%d%d%d(.*)$")
		if after == nil then
			break
		end
		rest, groups = after, groups + 1
	end
	return groups > 0 and (rest == "" or rest:match("^[.,]%d%d?$") != nil)
end

local fn valid_number(text)
	return text:match("^%d+$") != nil or text:match("^%d+[.,]%d%d?$") != nil or grouped_number(text)
end

local fn word_byte(byte)
	return byte != nil and (byte == 0x24 or byte == 0x5F or (byte < 0x80 and string.char(byte):match("%w") != nil))
end

local fn starts_with_any(text, position, list)
	for _, item in ipairs(list) do
		if text:sub(position, position + #item - 1):lower() == item then
			return item
		end
	end
	return nil
end

local fn ends_with_any(text, position, list)
	for _, item in ipairs(list) do
		if position - #item >= 1 and text:sub(position - #item, position - 1):lower() == item then
			return item
		end
	end
	return nil
end

local fn code_before(text, position)
	local spaced = text:sub(position - 1, position - 1) == " " and 1 or 0
	for _, gap in ipairs(spaced == 1 and { 1, 0 } or { 0 }) do
		local code = text:sub(position - gap - 3, position - gap - 1)
		if #code == 3 and SUPPORTED[code:upper()] then
			return position - gap - 3, code:upper()
		end
	end
	return nil
end

local fn prefix_price(text, first, last)
	local label_start, currency
	local symbol = ends_with_any(text, first, PREFIX_SYMBOLS)
	if symbol then
		label_start, currency = first - #symbol, SYMBOLS[symbol]
	else
		label_start, currency = code_before(text, first)
	end
	if currency == nil or word_byte(text:byte(label_start - 1)) then
		return nil
	end
	local multiplier_text = text:sub(last + 1, last + 1):lower()
	local multiplier = MULTIPLIERS[multiplier_text]
	local finish = multiplier and last + 1 or last
	if word_byte(text:byte(finish + 1)) or starts_with_any(text, finish + 1, BLOCKING_SYMBOLS) then
		return nil
	end
	return { start = label_start, finish = finish, currency = currency, multiplier = multiplier or 1 }
end

local fn suffix_price(text, first, last)
	if word_byte(text:byte(first - 1)) then
		return nil
	end
	local label_start = text:sub(last + 1, last + 1) == " " and last + 2 or last + 1
	local label = starts_with_any(text, label_start, SUFFIX_SYMBOLS)
	local currency = label and SYMBOLS[label]
	if currency == nil then
		local code = text:sub(label_start, label_start + 2)
		label = #code == 3 and SUPPORTED[code:upper()] and code or nil
		currency = label and code:upper()
	end
	if currency == nil then
		return nil
	end
	local finish = label_start + #label - 1
	if word_byte(text:byte(finish + 1)) then
		return nil
	end
	return { start = first, finish = finish, currency = currency, multiplier = 1 }
end

function M.find(text)
	local prices = {}
	local resume = 1
	for first, token in text:gmatch("()(%d[%d.,]*)") do
		local number = token:gsub("[.,]+$", "")
		local last = first + #number - 1
		if first >= resume and valid_number(number) then
			local price = prefix_price(text, first, last) or suffix_price(text, first, last)
			local amount = price and M.parse_amount(number)
			if amount then
				prices[#prices + 1] = {
					start = price.start,
					finish = price.finish,
					amount = amount * price.multiplier,
					currency = price.currency,
				}
				resume = price.finish + 1
			end
		end
	end
	return prices
end

return M
