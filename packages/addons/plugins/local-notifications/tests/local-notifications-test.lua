local handlers, gateway, notified, alive = {}, nil, {}, nil
local pushed, mode, posted, answered = true, "automatic", nil, nil
local span, timers, cancelled = nil, {}, {}
local noticed, dismissed
astral = {
	i18n = {
		t = fn(key)
			local strings = { ATTACHMENT = "Sent an attachment", NEW_MESSAGE = "Sent a message", SOMEONE = "Someone" }
			return strings[key] or key
		end,
	},
	log = fn() end,
	settings = {
		get = fn(key, fallback)
			if key == "mode" then
				return mode
			end
			if key == "keep_alive_for" then
				return span or fallback
			end
			return fallback
		end,
		option = |value| -> value,
		section = fn()
			return { switch = fn() end, choice = fn() end }
		end,
	},
	discord = {
		guild = || -> { name = "Cave" },
		request = fn(options, callback)
			posted, answered = options, callback
		end,
	},
	background = {
		keep_alive = fn(on)
			alive = on
			return true
		end,
		push_registered = || -> pushed,
	},
	time = {
		after = fn(delay, callback)
			timers[#timers + 1] = { delay = delay, callback = callback }
			return #timers
		end,
		cancel = fn(timer)
			cancelled[timer] = true
		end,
	},
	ui = {
		notify = fn(title, body, options)
			notified[#notified + 1] = $"{title}: {body}"
			noticed = options
		end,
		dismiss_notifications = fn(options)
			dismissed = options
		end,
	},
	events = {
		on = fn(event, func)
			if event == "gateway" then
				gateway = func
			else
				handlers[event] = func
			end
		end,
	},
}
dofile(arg[1])
gateway({ type = astral.DispatchType.Ready, data = { user = { id = "me" } } })
handlers["app.background"]()
gateway({ type = astral.DispatchType.MessageCreate, data = { id = "0", author = { id = "a", username = "ann" }, content = "pushed" } })
assert(#notified == 0 and alive == nil)
handlers["app.foreground"]()
pushed = false
gateway({ type = astral.DispatchType.MessageCreate, data = { id = "1", author = { id = "a", username = "ann" }, content = "hi" } })
assert(#notified == 0)
handlers["app.background"]()
assert(alive == true and timers[1].delay == 30 * 60000)
gateway({ type = astral.DispatchType.MessageCreate, data = { id = "2", author = { id = "a", username = "ann" }, content = "dm" } })
gateway({
	type = astral.DispatchType.MessageCreate,
	data = {
		id = "3",
		guild_id = "g",
		author = { id = "b", global_name = "Bo" },
		content = "hey",
		mentions = { { id = "me" } },
	},
})
gateway({
	type = astral.DispatchType.MessageCreate,
	data = { id = "4", guild_id = "g", author = { id = "b" }, content = "noise", mentions = {} },
})
gateway({ type = astral.DispatchType.MessageCreate, data = { id = "5", author = { id = "me" }, content = "mine" } })
assert(#notified == 2 and notified[1] == "ann: dm" and notified[2] == "Bo in Cave: hey")
assert(noticed.id == "3" and noticed.image == nil)
gateway({
	type = astral.DispatchType.MessageCreate,
	data = { id = "6", channel_id = "dm", author = { id = "a", username = "ann", avatar = "face" }, content = "look" },
})
assert(noticed.id == "6" and noticed.group == "dm")
assert(noticed.image == "https://cdn.discordapp.com/avatars/a/face.png?size=128")
gateway({ type = astral.DispatchType.MessageAck, data = { channel_id = "dm", message_id = "5", manual = true } })
assert(dismissed == nil)
gateway({ type = astral.DispatchType.MessageAck, data = { channel_id = "dm", message_id = "6" } })
assert(dismissed.group == "dm")
gateway({ type = astral.DispatchType.MessageDelete, data = { id = "2", channel_id = "dm" } })
assert(dismissed.id == "2")
handlers["app.foreground"]()
assert(alive == false and cancelled[1])
handlers["app.background"]()
timers[2].callback()
assert(alive == false)
handlers["app.foreground"]()
span = "off"
alive = nil
handlers["app.background"]()
assert(alive == nil)
handlers["app.foreground"]()
span = "always"
handlers["app.background"]()
assert(alive == true and #timers == 2)
handlers["app.foreground"]()
mode = "always"
pushed = true
handlers["app.background"]()
assert(alive == true)
handlers["notification.reply"]({ channel_id = "c", message_id = "2", text = "thanks" })
assert(posted.method == "POST" and posted.path == "/channels/c/messages" and posted.body.content == "thanks")
assert(posted.body.message_reference.message_id == "2")
local before = #notified
answered({ ok = true, status = 200 })
assert(#notified == before)
answered({ ok = false, status = 0 })
assert(#notified == before + 1 and notified[#notified] == "REPLY_FAILED: thanks")
print("local-notifications ok")
