local intercept
astral = {
	log = fn() end,
	discord = { permission = {} },
	ui = {},
	i18n = {
		t = fn(key)
			return english[key] or key
		end,
	},
	settings = {
		switch = fn(_, _, default)
			return default
		end,
	},
	json = {
		decode = fn(text)
			local content = text:match('"content":"(.-)"')
			return content and { content = content }
		end,
		encode = |value| -> string.format('{"content":"%s","flags":%d}', value.content, value.flags),
	},
	net = {
		intercept = fn(spec)
			intercept = spec
		end,
	},
}
dofile(arg[2])
dofile(arg[1])

local request = { method = "POST", path = "/api/v9/channels/1/messages", body = '{"content":"hi"}' }
assert(request.path:match(intercept.path), "matches message sends")
assert(intercept.request(request).body == '{"content":"hi","flags":4096}', "adds the silent flag")
astral.on_setting("silent", false)
assert(intercept.request(request) == nil, "leaves sends alone when switched off")
print("SLUG ok")
