local values, patcher, sources = {}, nil, {}
local section = {}
fn section.choice(_, key, _, choices, default)
	assert(#choices == 4 and choices[1].value == "50")
	values[key] = default
end

astral = {
	i18n = {
		t = |key| -> key,
	},
	settings = {
		values = values,
		section = || -> section,
		option = |value, title| -> { value = value, title = title },
	},
	ui = {
		patch = fn(selector, func)
			sources[#sources + 1] = selector.source
			patcher = func
		end,
	},
}
dofile(arg[1])

assert(#sources == 3 and sources[1] == "https://media.discordapp.net/stickers/")

local scale = patcher.size_scale
assert(scale.setting == "scale" and scale.default == 75 and scale.times == 0.01)
print("sticker-sizes ok")
