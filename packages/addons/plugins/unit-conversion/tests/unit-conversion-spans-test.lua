package.path = arg[1]:gsub("main%.lua$", "?.lua") .. ";" .. package.path
local transform
local section = { choice = fn() end, switch = fn() end }
astral = {
	log = fn() end,
	i18n = { languages = { "en-GB" }, locale = "en-GB", t = |key| -> key },
	settings = {
		values = { prices = false },
		option = |value| -> value,
		section = || -> section,
		on_change = fn() end,
	},
	storage = { get = fn() end, set = fn() end },
	time = { now_ms = || -> 0 },
	net = { request = fn() end },
	events = { on = fn() end },
	ui = {
		text_transform = fn(func)
			transform = func
		end,
		message_action = fn() end,
		refresh = fn() end,
	},
}
dofile(arg[1])

local out = transform({
	{ text = "~ 5 miles today only", strike = true, underline = true, scale = 1.5, bold = true, advance = 120 },
	{ text = "untouched", advance = 40 },
}, { message_id = "1" })
assert(#out == 4 and out[2].text:find("km", 1, true) and out[2].bg)
for index = 1, 3 do
	local piece = out[index]
	assert(piece.strike and piece.underline and piece.scale == 1.5 and piece.bold, "every piece keeps its style")
	assert(piece.advance == nil, "a shorter piece does not keep the old width")
end
assert(out[4].advance == 40)
print("unit-conversion spans ok")
