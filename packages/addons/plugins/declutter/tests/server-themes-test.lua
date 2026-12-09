package.path = arg[1]:match("^(.*)/[^/]+$") .. "/?.lua;" .. package.path
local receive, change, setting, dispatched, requested
local stored = {}
local timers = {}
local original = string.char(106, 4, 8, 2, 112, 2)
local transformed = string.char(106, 4, 8, 2, 112, 1)
astral = {
	protobuf = {
		set_bool_path = fn(value, path)
			if path[1] == 3 then
				return value, false, true
			end
			return value == original and transformed or value, value == original, true
		end,
	},
	i18n = {
		t = |key| -> key,
	},
	settings = {
		get = fn(key)
			if key == "serverThemes" then
				return setting
			end
			return stored[key]
		end,
		set = fn(key, value)
			stored[key] = value
		end,
		section = fn()
			return { switch = fn() end }
		end,
		on_change = fn(_, callback)
			change = callback
		end,
	},
	base64 = {
		encode = |text| -> text,
		decode = |text| -> text,
	},
	json = {
		decode = |value| -> value,
	},
	events = {
		on = fn(_, callback)
			receive = callback
		end,
	},
	time = {
		after = fn(_, callback)
			timers[#timers + 1] = callback
		end,
	},
	gateway = {
		dispatch = fn(_, data)
			dispatched = data
			return true
		end,
	},
	discord = {
		request = fn(options, callback)
			assert(options.path == "/users/@me/settings-proto/1" and options.method == nil)
			requested = callback
		end,
	},
}
require("lib.server-themes")
assert(receive({ type = astral.DispatchType.Ready, data = { user_settings_proto = original } }) == nil)
setting = true
change()
assert(dispatched.settings.proto == transformed)
assert(receive({ type = astral.DispatchType.UserSettingsProtoUpdate, data = dispatched }) == nil)
setting = false
change()
assert(dispatched.settings.proto == original)
assert(receive({ type = astral.DispatchType.UserSettingsProtoUpdate, data = dispatched }) == nil)
setting = true
local event = receive({
	type = astral.DispatchType.UserSettingsProtoUpdate,
	data = { partial = false, settings = { type = 1, proto = original } },
})
assert(event.settings.proto != original)
astral.on_stop()
assert(dispatched.settings.proto == original)
receive({ type = astral.DispatchType.UserSettingsProtoUpdate, data = { partial = true, settings = { type = 1, proto = original } } })
timers[#timers]()
assert(requested)
setting = false
requested({ status = 200, body = { settings = original } })
assert(dispatched.settings.proto == original)
assert(stored.serverThemesApplied == false)
stored.serverThemesApplied = true
requested = nil
package.loaded["lib.server-themes"] = nil
require("lib.server-themes")
timers[#timers]()
assert(requested)
requested({ status = 200, body = { settings = original } })
assert(dispatched.settings.proto == original and stored.serverThemesApplied == false)
print("server-themes ok")
