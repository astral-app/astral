local send
local patcher
local values = {}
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
			return { switch = fn() end, text = fn() end, entities = fn() end }
		end,
	},
	messages = {
		hook = fn(hooks)
			send = hooks.send
		end,
	},
	discord = {
		permission = {},
		message = |_, id| -> id == "5" and { author = { id = "42" } } or nil,
	},
	ui = {
		patch = fn(_, func)
			patcher = func
		end,
	},
	i18n = {
		t = |key| -> key,
	},
}
dofile(arg[1])
local fn reply()
	return send({ content = "hi", message_reference = { message_id = "5" } }, { channel_id = "1" })
end
local changed = reply()
assert(changed.allowed_mentions.replied_user == false)
assert(send({ content = "hi" }, { channel_id = "1" }) == nil)
values.shouldPingListed = true
values.userList = "42"
local listed = reply()
assert(listed.allowed_mentions.replied_user == true)
values.shouldPingListed = false

local shown = patcher({ node = 7, checked = true })
assert(shown.label.text == "OFF")
assert(patcher({ node = 7, checked = false }).label.text == "ON")
local flipped = reply()
assert(flipped.allowed_mentions.replied_user == true)
assert(patcher({ node = 8, checked = false }) == nil)
assert(patcher({ node = 8 }) == nil)
print("no-reply-mention ok")
