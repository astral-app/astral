local PREFERENCES = "^/api/v%d+/users/@me/settings%-proto/1$"
local APPEARANCE, CLIENT_THEME, PRESET, WRAPPED = 13, 3, 2, 1
local LENGTH_DELIMITED = 2

local themes = {
	route = PREFERENCES,
	settings_path = "/users/@me/settings-proto/1",
	PREFERENCES = 1,
	preset_path = { APPEARANCE, CLIENT_THEME, PRESET, WRAPPED },
	base_path = { APPEARANCE, 1 },
	DARK = 3,
	NONE = -1,
	LIGHT = 2,
	presets = {
		{ id = 23, name = "Vice City" },
		{ id = 22, name = "Blurple Twilight" },
		{ id = 8, name = "Sunset" },
		{ id = 9, name = "Chroma Glow" },
		{ id = 10, name = "Forest" },
		{ id = 11, name = "Crimson Moon" },
		{ id = 12, name = "Midnight Blurple" },
		{ id = 13, name = "Mars" },
		{ id = 14, name = "Dusk" },
		{ id = 15, name = "Under the Sea" },
		{ id = 17, name = "Retro Storm" },
		{ id = 18, name = "Neon Nights" },
		{ id = 20, name = "Strawberry Lemonade" },
		{ id = 21, name = "Aurora" },
		{ id = 19, name = "Sepia" },
		{ id = 0, name = "Mint Apple", light = true },
		{ id = 1, name = "Citrus Sherbert", light = true },
		{ id = 2, name = "Retro Raincloud", light = true },
		{ id = 3, name = "Hanami", light = true },
		{ id = 4, name = "Sunrise", light = true },
		{ id = 5, name = "Cotton Candy", light = true },
		{ id = 6, name = "LoFi Vibes", light = true },
		{ id = 7, name = "Desert Khaki", light = true },
	},
}

local fn varint(bytes, position)
	local value, shift = 0, 0
	while true do
		local byte = bytes:byte(position)
		if not byte or shift > 63 then
			return nil
		end
		value |= (byte & 0x7F) << shift
		position += 1
		if byte < 0x80 then
			return value, position
		end
		shift += 7
	end
end

local fn each_field(bytes, visit)
	local position = 1
	while position <= #bytes do
		local tag, length, start
		local first = position
		tag, position = varint(bytes, position)
		if not tag then
			return false
		end
		local value
		switch tag & 7 do
			case 0:
				value, position = varint(bytes, position)
				break
			case 1:
				position += 8
				break
			case LENGTH_DELIMITED:
				length, start = varint(bytes, position)
				if not length or start + length - 1 > #bytes then
					return false
				end
				value, position = bytes:sub(start, start + length - 1), start + length
				break
			case 5:
				position += 4
				break
			default:
				return false
		end
		if not position then
			return false
		end
		visit(tag >> 3, value, bytes:sub(first, position - 1))
	end
	return true
end

local fn field(bytes, wanted)
	local found
	local whole = each_field(bytes, fn(number, value)
		if number == wanted then
			found = value
		end
	end)
	return whole and found or nil
end

fn themes.picked(settings)
	local value = field(settings, APPEARANCE)
	if type(value) != "string" then
		return nil
	end
	for _, number in ipairs({ CLIENT_THEME, PRESET }) do
		value = field(value, number)
		if type(value) != "string" then
			return themes.NONE
		end
	end
	return math.tointeger(field(value, WRAPPED) ?? 0) or themes.NONE
end

local fn length_of(bytes)
	local left, written = #bytes, ""
	while left > 0x7F do
		written ..= string.char(left & 0x7F | 0x80)
		left >>= 7
	end
	return written .. string.char(left)
end

local fn message(number, bytes)
	return string.char(number << 3 | LENGTH_DELIMITED) .. length_of(bytes) .. bytes
end

fn themes.without_preset(settings)
	local kept = {}
	each_field(settings, fn(number, value, whole)
		if number == APPEARANCE and type(value) == "string" then
			local appearance = {}
			each_field(value, fn(inner, _, part)
				if inner != CLIENT_THEME then
					appearance[#appearance + 1] = part
				end
			end)
			whole = message(APPEARANCE, table.concat(appearance))
		end
		kept[#kept + 1] = whole
	end)
	return table.concat(kept)
end

-- Protobuf merges what follows, so settings with this behind them read as the preset.
fn themes.shown_over(settings, preset)
	local base = string.char(1 << 3, preset.light and themes.LIGHT or themes.DARK)
	local id = message(PRESET, string.char(WRAPPED << 3, preset.id))
	return settings .. message(APPEARANCE, base .. message(CLIENT_THEME, id))
end

fn themes.find(id)
	for _, preset in ipairs(themes.presets) do
		if preset.id == id then
			return preset
		end
	end
	return nil
end

return themes
