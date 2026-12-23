local patcher
astral = {
	log = fn() end,
	settings = {
		section = fn()
			return { number = fn() end }
		end,
	},
	ui = {
		patch = fn(selector, func)
			assert(selector.id == "message.content:")
			patcher = func
		end,
	},
	discord = { permission = {} },
	i18n = {
		t = |key| -> key,
	},
}
dofile(arg[1])
local scale = patcher.text_scale
assert(scale.setting == "scale" and scale.default == 115 and scale.times == 0.01)
print("message-text-size ok")
