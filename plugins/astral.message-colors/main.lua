local OPAQUE = 0xFF000000
local PILL_ALPHA = 0x26000000
local PILL_RADIUS = 4
local PILL_WEIGHT = 600

local fn clamp(value, top)
	return math.floor(math.min(math.max(value, 0), top or 255) + 0.5)
end

local fn hsl_to_rgb(hue, saturation, lightness)
	local s, l = saturation / 100, lightness / 100
	local chroma = (1 - math.abs(2 * l - 1)) * s
	local h = ((hue % 360) + 360) % 360 / 60
	local x = chroma * (1 - math.abs(h % 2 - 1))
	local r, g, b
	if h < 1 then
		r, g, b = chroma, x, 0
	elseif h < 2 then
		r, g, b = x, chroma, 0
	elseif h < 3 then
		r, g, b = 0, chroma, x
	elseif h < 4 then
		r, g, b = 0, x, chroma
	elseif h < 5 then
		r, g, b = x, 0, chroma
	else
		r, g, b = chroma, 0, x
	end
	local m = l - chroma / 2
	return clamp((r + m) * 255), clamp((g + m) * 255), clamp((b + m) * 255)
end

local fn hex_color(digits)
	if #digits == 3 then
		digits = digits:gsub(".", "%0%0")
	end
	return tonumber(digits, 16)
end

local fn function_color(name, arguments)
	local values = {}
	for number in arguments:gmatch("[%d.]+") do
		values[#values + 1] = tonumber(number)
	end
	if #values < 3 or #values > 4 or not (values[1] and values[2] and values[3]) then
		return nil
	end
	local r, g, b
	if name:sub(1, 3) == "hsl" then
		r, g, b = hsl_to_rgb(values[1], values[2], values[3])
	else
		r, g, b = clamp(values[1]), clamp(values[2]), clamp(values[3])
	end
	return (r << 16) | (g << 8) | b
end

local fn word_character(character)
	return character != "" and character:match("[%w_#]") != nil
end

local fn hex_at(text, start)
	if word_character(text:sub(start - 1, start - 1)) then
		return nil
	end
	local digits = text:match("^#(%x+)", start)
	if not digits or (#digits != 3 and #digits != 6) then
		return nil
	end
	if #digits == 3 and not digits:find("%a") then
		return nil
	end
	return start + #digits, hex_color(digits)
end

local fn function_at(text, start)
	if word_character(text:sub(start - 1, start - 1)) then
		return nil
	end
	local lower = text:lower()
	local name = lower:match("^rgba?", start) or lower:match("^hsla?", start)
	if not name then
		return nil
	end
	local open = start + #name
	local finish = select(2, text:find("^%b()", open))
	if not finish then
		return nil
	end
	local arguments = text:sub(open, finish)
	if not arguments:match("^%([%d.%%,/%s]+%)$") then
		return nil
	end
	local color = function_color(name, arguments)
	return color and finish, color
end

local fn colors_in(text)
	local found, search = {}, 1
	while search <= #text do
		local start = text:find("[#rRhH]", search)
		if not start then
			break
		end
		local finish, color
		if text:sub(start, start) == "#" then
			finish, color = hex_at(text, start)
		else
			finish, color = function_at(text, start)
		end
		if finish and color then
			found[#found + 1] = { start = start, finish = finish, color = color }
			search = finish + 1
		else
			search = start + 1
		end
	end
	return found
end

local NOT_COPIED = { text = true, advance = true }

local fn piece(span, text)
	local copy = { text = text }
	for field, value in span do
		if not NOT_COPIED[field] then
			copy[field] = value
		end
	end
	return copy
end

local fn pill(span, text, color)
	local shaded = piece(span, text)
	shaded.color = OPAQUE | color
	shaded.bg = PILL_ALPHA | color
	shaded.bg_radius = PILL_RADIUS
	shaded.weight = PILL_WEIGHT
	return shaded
end

local fn split_span(span, out)
	local text = span.text
	if type(text) != "string" or span._raw or span.font == "monospace" then
		out[#out + 1] = span
		return false
	end
	local found = colors_in(text)
	if #found == 0 then
		out[#out + 1] = span
		return false
	end
	local emitted = 1
	for _, match in ipairs(found) do
		if match.start > emitted then
			out[#out + 1] = piece(span, text:sub(emitted, match.start - 1))
		end
		out[#out + 1] = pill(span, text:sub(match.start, match.finish), match.color)
		emitted = match.finish + 1
	end
	if emitted <= #text then
		out[#out + 1] = piece(span, text:sub(emitted))
	end
	return true
end

astral.ui.text_transform(fn(spans)
	local out, changed = {}, false
	for _, span in ipairs(spans) do
		changed = split_span(span, out) or changed
	end
	return changed and out or nil
end)
