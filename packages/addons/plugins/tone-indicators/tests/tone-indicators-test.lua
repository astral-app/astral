local transform
local values = { explain = true, custom = "rp=Roleplay" }
astral = {
	log = fn() end,
	settings = {
		get = fn(key, fallback)
			if values[key] == nil then
				return fallback
			end
			return values[key]
		end,
		section = fn()
			return { switch = fn() end, text = fn() end }
		end,
	},
	ui = {
		text_transform = fn(func)
			transform = func
		end,
	},
	discord = { permission = {} },
	i18n = {
		t = |key| -> key == "TONE_J" and "Joking" or key,
	},
}
dofile(arg[1])
local out = transform({ { text = "that was funny /j and /rp. not /zzz or a/j", color = 1 } })
assert(out and out[1].text == "that was funny " and out[2].text == "/j joking" and out[2].bg)
assert(out[3].text == " and " and out[4].text == "/rp roleplay" and out[5].text == ". not /zzz or a/j")
assert(transform({ { text = "nothing here" } }) == nil)
values.explain = false
assert(transform({ { text = "hi /srs" } })[2].text == "/srs")
local styled = transform({ { text = "sure /j then", strike = true, underline = true, scale = 1.5, advance = 90 } })
for _, piece in ipairs(styled) do
	assert(piece.strike and piece.underline and piece.scale == 1.5 and piece.advance == nil, "every piece keeps its style")
end
print("tone-indicators ok")
