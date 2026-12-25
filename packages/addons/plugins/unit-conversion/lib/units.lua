local M = {}

local UNITS = {
	mg = { kind = "mass", factor = 0.001, system = "metric" },
	g = { kind = "mass", factor = 1, system = "metric" },
	kg = { kind = "mass", factor = 1000, system = "metric" },
	oz = { kind = "mass", factor = 28.349523125, system = "us" },
	lb = { kind = "mass", factor = 453.59237, system = "us" },
	mm = { kind = "length", factor = 0.001, system = "metric" },
	cm = { kind = "length", factor = 0.01, system = "metric" },
	m = { kind = "length", factor = 1, system = "metric" },
	km = { kind = "length", factor = 1000, system = "metric" },
	["in"] = { kind = "length", factor = 0.0254, system = "us" },
	ft = { kind = "length", factor = 0.3048, system = "us" },
	yd = { kind = "length", factor = 0.9144, system = "us" },
	mi = { kind = "length", factor = 1609.344, system = "us" },
	ml = { kind = "volume", factor = 1, system = "metric" },
	cl = { kind = "volume", factor = 10, system = "metric" },
	dl = { kind = "volume", factor = 100, system = "metric" },
	l = { kind = "volume", factor = 1000, system = "metric" },
	tsp = { kind = "volume", factor = 4.92892159375, system = "us" },
	tbsp = { kind = "volume", factor = 14.78676478125, system = "us" },
	floz = { kind = "volume", factor = 29.5735295625, system = "us" },
	cup = { kind = "volume", factor = 236.5882365, system = "us" },
	pt = { kind = "volume", factor = 473.176473, system = "us" },
	qt = { kind = "volume", factor = 946.352946, system = "us" },
	gal = { kind = "volume", factor = 3785.411784, system = "us" },
	kmh = { kind = "speed", factor = 1, system = "metric" },
	mph = { kind = "speed", factor = 1.609344, system = "us" },
	c = { kind = "temperature", system = "metric" },
	f = { kind = "temperature", system = "us" },
}

local SPELLINGS = {
	{ "degrees fahrenheit", "f" }, { "degree fahrenheit", "f" }, { "degrees celsius", "c" },
	{ "degree celsius", "c" }, { "fahrenheit", "f" }, { "celsius", "c" }, { "degrees f", "f" },
	{ "degree f", "f" }, { "degrees c", "c" }, { "degree c", "c" }, { "fl.oz", "floz" }, { "floz", "floz" },
	{ "kilos", "kg" }, { "kilo", "kg" }, { "yds", "yd" }, { "℃", "c" }, { "℉", "f" }, { "fluid ounces", "floz" },
	{ "fluid ounce", "floz" }, { "tablespoons", "tbsp" }, { "tablespoon", "tbsp" }, { "millilitres", "ml" },
	{ "milliliters", "ml" }, { "millilitre", "ml" }, { "milliliter", "ml" }, { "millimetres", "mm" },
	{ "millimeters", "mm" }, { "centimetres", "cm" }, { "centimeters", "cm" }, { "kilometres", "km" },
	{ "kilometers", "km" }, { "milligrams", "mg" }, { "kilograms", "kg" }, { "teaspoons", "tsp" },
	{ "teaspoon", "tsp" }, { "kilogram", "kg" }, { "kilometre", "km" }, { "kilometer", "km" },
	{ "centimetre", "cm" }, { "centimeter", "cm" }, { "millimetre", "mm" }, { "millimeter", "mm" },
	{ "milligram", "mg" }, { "gallons", "gal" }, { "gallon", "gal" }, { "quarts", "qt" }, { "quart", "qt" },
	{ "pints", "pt" }, { "pint", "pt" }, { "litres", "l" }, { "liters", "l" }, { "litre", "l" },
	{ "liter", "l" }, { "metres", "m" }, { "meters", "m" }, { "metre", "m" }, { "meter", "m" },
	{ "pounds", "lb" }, { "pound", "lb" }, { "ounces", "oz" }, { "ounce", "oz" }, { "grams", "g" },
	{ "gram", "g" }, { "inches", "in" }, { "inch", "in" }, { "yards", "yd" }, { "yard", "yd" },
	{ "miles", "mi" }, { "mile", "mi" }, { "feet", "ft" }, { "foot", "ft" }, { "cups", "cup" },
	{ "cup", "cup" }, { "fl. oz", "floz" }, { "fl oz", "floz" }, { "km/h", "kmh" }, { "kph", "kmh" },
	{ "kmh", "kmh" }, { "mph", "mph" }, { "tbsp", "tbsp" }, { "tbs", "tbsp" }, { "tsp", "tsp" },
	{ "°c", "c" }, { "°f", "f" }, { "ºc", "c" }, { "ºf", "f" }, { "kgs", "kg" }, { "lbs", "lb" },
	{ "gal", "gal" }, { "kg", "kg" }, { "mg", "mg" }, { "lb", "lb" }, { "oz", "oz" }, { "ml", "ml" },
	{ "cl", "cl" }, { "dl", "dl" }, { "km", "km" }, { "cm", "cm" }, { "mm", "mm" }, { "mi", "mi" },
	{ "ft", "ft" }, { "yd", "yd" }, { "qt", "qt" }, { "g", "g" }, { "l", "l", "attached" },
	{ "in", "in", "attached" }, { "m", "m", "spaced" },
}

local LADDERS = {
	mass = {
		metric = { { 1, "mg" }, { 1000, "g" }, { math.huge, "kg" } },
		us = { { 453.59237, "oz" }, { math.huge, "lb" } },
	},
	length = {
		metric = { { 0.01, "mm" }, { 1, "cm" }, { 1000, "m" }, { math.huge, "km" } },
		us = { { 0.3048, "in" }, { 1609.344, "ft" }, { math.huge, "mi" } },
	},
	volume = {
		metric = { { 1000, "ml" }, { math.huge, "l" } },
		us = { { 14.78676478125, "tsp" }, { 59.1470591, "tbsp" }, { 946.352946, "cup" }, { math.huge, "gal" } },
	},
	speed = { metric = { { math.huge, "kmh" } }, us = { { math.huge, "mph" } } },
}

local SYMBOLS = {
	mg = "mg", g = "g", kg = "kg", oz = "oz", lb = "lb", mm = "mm", cm = "cm", m = "m", km = "km",
	["in"] = "in", ft = "ft", mi = "mi", ml = "ml", l = "L", tsp = "tsp", tbsp = "tbsp", cup = "cups",
	gal = "gal", kmh = "km/h", mph = "mph", c = "°C", f = "°F",
}

local US_REGIONS = { US = true, LR = true, MM = true }

local FRACTIONS = { ["½"] = 0.5, ["¼"] = 0.25, ["¾"] = 0.75, ["⅓"] = 1 / 3, ["⅔"] = 2 / 3, ["⅛"] = 0.125 }

local NBSP = "\u{A0}"

local LETTERS_END = 0x530
local SUPERSCRIPTS_START, SUPERSCRIPTS_END = 0x2070, 0x209F
local SPACE_OR_QUOTE = { [0xA0] = true, [0xAB] = true, [0xBB] = true }
local CHARACTER = "[\x01-\x7F\xC2-\xF4][\x80-\xBF]*"

local fn joins_words(character)
	local valid, code = pcall(utf8.codepoint, character or "")
	if not valid or not code then
		return false
	end
	if code < 0x80 then
		return character:match("[%w_]") != nil
	end
	if code < LETTERS_END then
		return not SPACE_OR_QUOTE[code]
	end
	return code >= SUPERSCRIPTS_START and code <= SUPERSCRIPTS_END
end

local fn word_before(text, position)
	return joins_words(text:sub(math.max(1, position - 4), position - 1):match(CHARACTER .. "$"))
end

local fn word_at(text, position)
	return joins_words(text:match("^" .. CHARACTER, position))
end

fn M.system_for(languages)
	for _, tag in ipairs(languages or {}) do
		for part in tostring(tag):gmatch("[^%-_]+") do
			if #part == 2 and part:match("^%u%u$") then
				return US_REGIONS[part] and "us" or "metric"
			end
		end
	end
	return "metric"
end

local fn unit_at(text, position, spaced)
	local rest = text:sub(position, position + 20):lower()
	for _, spelling in ipairs(SPELLINGS) do
		local written, key, spacing = spelling[1], spelling[2], spelling[3]
		local placed = spacing == nil or (spacing == "spaced") == spaced
		local shouted_gram = written == "g" and text:sub(position, position) == "G"
		if placed and rest:sub(1, #written) == written and not shouted_gram then
			local degree = not written:sub(1, 1):match("%a")
			if degree or not word_at(text, position + #written) then
				return key, position + #written - 1
			end
		end
	end
	return nil
end

local fn number_value(token)
	local whole, numerator, denominator = token:match("^(%d+) (%d+)/(%d+)$")
	if whole then
		return tonumber(whole) + tonumber(numerator) / tonumber(denominator)
	end
	numerator, denominator = token:match("^(%d+)/(%d+)$")
	if numerator then
		return tonumber(denominator) != 0 and tonumber(numerator) / tonumber(denominator) or nil
	end
	local digits = token:gsub(",(%d%d%d)", "%1"):gsub(",", ".")
	return tonumber(digits)
end

local fn quantities(text)
	local found = {}
	for first, token in text:gmatch("()(%-?%d[%d,.]*)") do
		found[#found + 1] = { start = first, token = (token:gsub("[.,]+$", "")) }
	end
	for glyph, value in pairs(FRACTIONS) do
		local search = 1
		while true do
			local first = text:find(glyph, search, true)
			if not first then
				break
			end
			found[#found + 1] = { start = first, token = glyph, value = value }
			search = first + #glyph
		end
	end
	table.sort(found, fn(left, right) return left.start < right.start end)
	return found
end

local fn extend_fraction(text, quantity)
	local finish = quantity.start + #quantity.token - 1
	local whole, fraction = text:sub(quantity.start):match("^(%d+) (%d+/%d+)")
	if whole and whole == quantity.token then
		return whole .. " " .. fraction
	end
	fraction = text:sub(quantity.start):match("^(%d+/%d+)")
	if fraction and #fraction > #quantity.token then
		return fraction
	end
	for glyph, value in pairs(FRACTIONS) do
		if text:sub(finish + 1, finish + #glyph) == glyph then
			return quantity.token .. glyph, (tonumber(quantity.token) or 0) + value
		end
	end
	return quantity.token
end

local COMPOUND_HEIGHTS = { "()(%d+)%s?'%s?(%d+)%s?\"()", "()(%d+)%s?ft%.?%s+(%d+)%s?in%f[^%w]()" }

local fn heights(text)
	local found = {}
	for _, pattern in ipairs(COMPOUND_HEIGHTS) do
		for start, feet, inches, after in text:gmatch(pattern) do
			if not word_before(text, start) and tonumber(inches) < 12 then
				found[#found + 1] = {
					start = start,
					finish = after - 1,
					value = tonumber(feet) * 12 + tonumber(inches),
					unit = "in",
				}
			end
		end
	end
	return found
end

local fn covered(ranges, position)
	for _, range in ipairs(ranges) do
		if position >= range.start and position <= range.finish then
			return true
		end
	end
	return false
end

local fn value_of(text, quantity)
	if quantity.value then
		return quantity.value, quantity.start + #quantity.token
	end
	local token, value = extend_fraction(text, quantity)
	return value or number_value(token), quantity.start + #token
end

local RANGE_WORDS = { "^ ?%- ?()", "^ ?– ?()", "^ ?— ?()", "^ ?~ ?()", "^ ?〜 ?()", "^ ?～ ?()", "^ to ()" }

local fn after_range_word(text, position)
	for _, word in ipairs(RANGE_WORDS) do
		local after = text:match(word, position)
		if after then
			return after
		end
	end
	return nil
end

local fn quantity_at(found, position)
	for _, quantity in ipairs(found) do
		if quantity.start == position then
			return quantity
		end
	end
	return nil
end

local fn range_end(text, found, low, position)
	local start = after_range_word(text, position)
	local quantity = start and quantity_at(found, start)
	if not quantity and start and text:sub(start - 1, start - 1) == "-" then
		local signed = quantity_at(found, start - 1)
		quantity = signed and { start = start, token = signed.token:sub(2) }
	end
	if not quantity then
		return nil
	end
	local high, after = value_of(text, quantity)
	if not high or high <= low then
		return nil
	end
	return high, after
end

local fn unit_after(text, position)
	local spaced = text:sub(position, position) == " " and 1 or text:sub(position, position + 1) == NBSP and 2 or 0
	return unit_at(text, position + spaced, spaced > 0)
end

local fn without_dash(quantity)
	return { start = quantity.start + 1, token = quantity.token:sub(2) }
end

local fn measure_at(text, found, quantity)
	local value, after = value_of(text, quantity)
	if not value then
		return nil
	end
	local unit, finish = unit_after(text, after)
	local high
	if not unit then
		high, after = range_end(text, found, value, after)
		if high then
			unit, finish = unit_after(text, after)
		end
	end
	if not unit or (value < 0 and UNITS[unit].kind != "temperature") then
		return nil
	end
	return { start = quantity.start, finish = finish, value = value, high = high, unit = unit }
end

fn M.find(text)
	local compound = heights(text)
	local measures, resume = {}, 1
	for _, height in ipairs(compound) do
		measures[#measures + 1] = height
	end
	local found = quantities(text)
	for _, quantity in ipairs(found) do
		local follows_measure = quantity.start == resume and resume > 1
		if follows_measure and quantity.token:sub(1, 1) == "-" then
			quantity = without_dash(quantity)
		end
		if
			quantity.start >= resume
			and not covered(compound, quantity.start)
			and (follows_measure or not word_before(text, quantity.start))
		then
			local measure = measure_at(text, found, quantity)
			if measure then
				measures[#measures + 1] = measure
				resume = measure.finish + 1
			end
		end
	end
	table.sort(measures, fn(left, right) return left.start < right.start end)
	return measures
end

local fn decimals_for(value)
	local size = math.abs(value)
	return size >= 100 and 0 or size >= 10 and 1 or 2
end

local fn rounded(value, comma, decimals)
	decimals = decimals or decimals_for(value)
	local text = string.format("%." .. decimals .. "f", value)
	if decimals > 0 then
		text = text:gsub("0+$", ""):gsub("%.$", "")
	end
	if text == "-0" then
		text = "0"
	end
	return comma and (text:gsub("%.", ",")) or text
end

local fn numbers(low, high, comma)
	if not high then
		return rounded(low, comma)
	end
	local decimals = decimals_for(high)
	local first, second = rounded(low, comma, decimals), rounded(high, comma, decimals)
	if first == "0" or first == second then
		first = rounded(low, comma)
	end
	return first == second and first or $"{first}–{second}"
end

local fn with_unit(low, high, unit, comma)
	local symbol = SYMBOLS[unit]
	if unit == "cup" and not high and math.abs(low - 1) < 0.005 then
		symbol = "cup"
	end
	local joiner = (unit == "c" or unit == "f") and "" or NBSP
	return numbers(low, high, comma) .. joiner .. symbol
end

local fn feet_and_inches(meters)
	local inches = math.floor(meters / 0.0254 + 0.5)
	local feet, rest = inches // 12, inches % 12
	return rest == 0 and $"{feet}{NBSP}ft" or $"{feet}{NBSP}ft {rest}{NBSP}in"
end

local fn temperature(value, from)
	return from == "c" and value * 9 / 5 + 32 or (value - 32) * 5 / 9
end

local fn converted_length(low, high)
	local shortest = feet_and_inches(low)
	local longest = high and feet_and_inches(high)
	return longest and longest != shortest and $"{shortest} – {longest}" or shortest
end

fn M.convert(measure, system, comma)
	local unit = UNITS[measure.unit]
	if unit.system == system then
		return nil
	end
	local low, high = measure.value, measure.high
	if unit.kind == "temperature" then
		local target = system == "us" and "f" or "c"
		return with_unit(temperature(low, measure.unit), high and temperature(high, measure.unit), target, comma)
	end
	low, high = low * unit.factor, high and high * unit.factor
	local largest = high or low
	if unit.kind == "length" and system == "us" and low >= 0.3048 and largest < 3.048 then
		return converted_length(low, high)
	end
	for _, step in ipairs(LADDERS[unit.kind][system]) do
		local limit, target = step[1], step[2]
		if largest < limit then
			local factor = UNITS[target].factor
			return with_unit(low / factor, high and high / factor, target, comma)
		end
	end
	return nil
end

return M
